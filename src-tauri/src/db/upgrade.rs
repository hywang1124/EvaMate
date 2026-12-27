use super::OpenError;
use rusqlite::{backup::Backup, backup::StepResult, Connection, OpenFlags};
use std::{fs, io, path::Path};
use uuid::Uuid;

/// 在迁移事务取得写锁之后，通过第二个只读连接复制同一份已提交快照。
/// SQLite 在线备份会包含尚未检查点的 WAL 帧，不能直接复制主文件。
pub(super) fn backup(path: &Path, version: i64) -> Result<(), OpenError> {
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let target = path.with_extension(format!("v{version}-{}.sqlite3", Uuid::new_v4()));
    snapshot(&source, &target, version)
}

fn snapshot(source: &Connection, target: &Path, version: i64) -> Result<(), OpenError> {
    // UUID 用于区分多次失败后的重试，create_new 确保绝不覆盖已有副本。
    fs::File::create_new(target)?;
    let result = copy_and_check(source, target, version);
    if result.is_err() {
        // 只清理本次独占新建且未通过校验的副本。
        let _ = fs::remove_file(target);
    }
    result
}

fn copy_and_check(source: &Connection, target: &Path, version: i64) -> Result<(), OpenError> {
    let mut dest = Connection::open_with_flags(target, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let step = Backup::new(source, &mut dest)?.step(-1)?;
    if step != StepResult::Done {
        return Err(io::Error::other("学习库正在使用，请稍后重试。").into());
    }
    let copied: i64 = dest.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let integrity: String = dest.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if copied != version || integrity != "ok" {
        return Err(io::Error::other("副本版本或完整性校验失败。").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{open, MIGRATIONS};
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn upgrade_preserves_old_schema_and_committed_wal_frames_in_a_unique_backup() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("学习.sqlite3");
        let old = Connection::open(&path).unwrap();
        old.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
            .unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.execute_batch(
            "PRAGMA user_version=1;
             INSERT INTO attempts VALUES('test', 'old', 7, 'choice', 1, 91234);",
        )
        .unwrap();
        assert!(
            dir.path()
                .join("学习.sqlite3-wal")
                .metadata()
                .unwrap()
                .len()
                > 32
        );
        drop(open(&path).unwrap());
        drop(open(&path).unwrap());
        let copies = fs::read_dir(dir.path())
            .unwrap()
            .map(|item| item.unwrap().path())
            .filter(|p| p != &path && p.extension().is_some_and(|ext| ext == "sqlite3"))
            .collect::<Vec<_>>();
        assert_eq!(copies.len(), 1);
        let saved =
            Connection::open_with_flags(&copies[0], OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert_eq!(
            saved
                .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            1
        );
        assert!(!saved.table_exists(None, "reviews").unwrap());
        assert_eq!(
            saved
                .query_row(
                    "SELECT revision FROM attempts WHERE session_id='test' AND answered_at=91234",
                    [],
                    |r| r.get::<_, u32>(0),
                )
                .unwrap(),
            7
        );
    }

    #[test]
    fn reserved_file_is_never_overwritten_or_removed_on_backup_failure() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("occupied.sqlite3");
        fs::write(&target, b"sentinel").unwrap();
        let source = Connection::open_in_memory().unwrap();
        assert!(snapshot(&source, &target, 1).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"sentinel");
        let incomplete = dir.path().join("incomplete.sqlite3");
        assert!(snapshot(&source, &incomplete, 1).is_err());
        assert!(!incomplete.exists());
    }
}
