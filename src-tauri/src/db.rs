use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

mod upgrade;

// Each entry upgrades user_version by one. Facts survive review and mastery.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE attempts (
        session_id TEXT PRIMARY KEY NOT NULL,
        question_id TEXT NOT NULL,
        revision INTEGER NOT NULL CHECK (revision > 0),
        option_id TEXT NOT NULL,
        correct INTEGER NOT NULL CHECK (correct IN (0, 1)),
        answered_at INTEGER NOT NULL
    );
    CREATE INDEX attempts_by_question ON attempts (question_id);",
    "ALTER TABLE attempts ADD COLUMN expression_marked INTEGER NOT NULL
        DEFAULT 0 CHECK (expression_marked IN (0, 1));
    CREATE TABLE reviews (
        question_id TEXT PRIMARY KEY NOT NULL,
        incorrect INTEGER NOT NULL DEFAULT 0 CHECK (incorrect IN (0, 1)),
        expression INTEGER NOT NULL DEFAULT 0 CHECK (expression IN (0, 1)),
        mastered_at INTEGER,
        CHECK ((incorrect OR expression) = (mastered_at IS NULL))
    );
    INSERT INTO reviews (question_id, incorrect)
        SELECT DISTINCT question_id, 1 FROM attempts WHERE correct = 0;",
    "CREATE TABLE preferences (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        size INTEGER NOT NULL CHECK (size IN (160, 220, 280)),
        theme TEXT NOT NULL CHECK (theme IN ('terminal', 'night')),
        idle_animation INTEGER NOT NULL CHECK (idle_animation IN (0, 1)),
        reduced_motion INTEGER NOT NULL CHECK (reduced_motion IN (0, 1)),
        auto_sleep INTEGER NOT NULL CHECK (auto_sleep IN (0, 1)),
        companion_lines INTEGER NOT NULL CHECK (companion_lines IN (0, 1)),
        x INTEGER, y INTEGER,
        CHECK ((x IS NULL) = (y IS NULL))
    );
    INSERT INTO preferences (id, size, theme, idle_animation, reduced_motion, auto_sleep, companion_lines)
        VALUES (1, 220, 'terminal', 1, 0, 1, 1);
    CREATE INDEX attempts_by_time ON attempts (answered_at);",
];

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("无法打开或升级本地学习库：{0}")]
    Sql(#[from] rusqlite::Error),
    #[error("当前版本不支持学习库版本 {0}，数据未更改。")]
    UnsupportedVersion(i64),
    #[error("旧版学习库备份未完成，已取消升级：{0}")]
    Backup(#[from] std::io::Error),
}

pub fn open(path: &Path) -> Result<Connection, OpenError> {
    let mut conn = Connection::open(path)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if !(0..=MIGRATIONS.len() as i64).contains(&version) {
        return Err(OpenError::UnsupportedVersion(version));
    }
    if version > 0 && version < MIGRATIONS.len() as i64 {
        upgrade::backup(path, version)?;
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index + 1)?;
    }
    if version < MIGRATIONS.len() as i64 {
        // 旧库版本号可能与真实表结构不一致。提交升级前检查必需列，不读取历史内容。
        tx.prepare(
            "SELECT session_id, question_id, revision, option_id, correct, answered_at,
                    expression_marked FROM attempts LIMIT 0",
        )?;
        tx.prepare("SELECT question_id, incorrect, expression, mastered_at FROM reviews LIMIT 0")?;
        // 版本号不代表旧库完整。偏好缺行或列的情况下也要整体回滚。
        settings(&tx)?;
        position(&tx)?;
    }
    tx.commit()?;
    Ok(conn)
}

#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Terminal,
    Night,
}

#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub size: u16,
    pub theme: Theme,
    pub idle_animation: bool,
    pub reduced_motion: bool,
    pub auto_sleep: bool,
    pub companion_lines: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            size: 220,
            theme: Theme::Terminal,
            idle_animation: true,
            reduced_motion: false,
            auto_sleep: true,
            companion_lines: true,
        }
    }
}

pub fn settings(conn: &Connection) -> rusqlite::Result<Settings> {
    conn.query_row(
        "SELECT size, theme, idle_animation, reduced_motion, auto_sleep, companion_lines
         FROM preferences WHERE id = 1",
        [],
        |row| {
            Ok(Settings {
                size: row.get(0)?,
                theme: match row.get::<_, String>(1)?.as_str() {
                    "terminal" => Theme::Terminal,
                    "night" => Theme::Night,
                    _ => return Err(rusqlite::Error::InvalidQuery),
                },
                idle_animation: row.get(2)?,
                reduced_motion: row.get(3)?,
                auto_sleep: row.get(4)?,
                companion_lines: row.get(5)?,
            })
        },
    )
}

// 位置与外观独立更新。拖动结束的延迟写入不会覆盖刚切换的主题，反之亦然。
pub fn save_settings(conn: &Connection, settings: Settings) -> rusqlite::Result<()> {
    let theme = match settings.theme {
        Theme::Terminal => "terminal",
        Theme::Night => "night",
    };
    let count = conn.execute(
        "UPDATE preferences SET size = ?1, theme = ?2, idle_animation = ?3,
             reduced_motion = ?4, auto_sleep = ?5, companion_lines = ?6 WHERE id = 1",
        params![
            settings.size,
            theme,
            settings.idle_animation,
            settings.reduced_motion,
            settings.auto_sleep,
            settings.companion_lines
        ],
    )?;
    if count == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

pub fn position(conn: &Connection) -> rusqlite::Result<Option<(i32, i32)>> {
    conn.query_row("SELECT x, y FROM preferences WHERE id = 1", [], |row| {
        let x: Option<i32> = row.get(0)?;
        Ok(x.zip(row.get(1)?))
    })
}

pub fn save_position(conn: &Connection, x: i32, y: i32) -> rusqlite::Result<()> {
    if conn.execute("UPDATE preferences SET x = ?1, y = ?2 WHERE id = 1", [x, y])? == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

pub struct Attempt {
    pub option_id: String,
    pub correct: bool,
    pub answered_at: i64,
    pub expression_marked: bool,
}

pub fn attempt(conn: &Connection, session_id: &str) -> rusqlite::Result<Option<Attempt>> {
    conn.query_row(
        "SELECT option_id, correct, answered_at, expression_marked
         FROM attempts WHERE session_id = ?1",
        [session_id],
        |row| {
            Ok(Attempt {
                option_id: row.get(0)?,
                correct: row.get(1)?,
                answered_at: row.get(2)?,
                expression_marked: row.get(3)?,
            })
        },
    )
    .optional()
}

pub fn record(
    tx: &Transaction<'_>,
    session_id: &str,
    question_id: &str,
    revision: u32,
    option_id: &str,
    correct: bool,
    answered_at: i64,
) -> rusqlite::Result<()> {
    let inserted = tx.execute(
        "INSERT INTO attempts (session_id, question_id, revision, option_id, correct, answered_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(session_id) DO NOTHING",
        params![
            session_id,
            question_id,
            revision,
            option_id,
            correct,
            answered_at
        ],
    )?;
    if inserted == 1 && !correct {
        queue(tx, question_id, true)?;
    }
    Ok(())
}

pub fn mark_expression(
    tx: &Transaction<'_>,
    session_id: &str,
    question_id: &str,
) -> rusqlite::Result<()> {
    let changed = tx.execute(
        "UPDATE attempts SET expression_marked = 1
         WHERE session_id = ?1 AND question_id = ?2 AND expression_marked = 0",
        params![session_id, question_id],
    )?;
    if changed == 1 {
        queue(tx, question_id, false)?;
    }
    Ok(())
}

pub fn recent_question(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT question_id FROM attempts ORDER BY answered_at DESC, rowid DESC LIMIT 1",
        [],
        |row| row.get(0),
    )
    .optional()
}

pub fn latest_session(conn: &Connection, question_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT session_id FROM attempts WHERE question_id = ?1
         ORDER BY answered_at DESC, rowid DESC LIMIT 1",
        [question_id],
        |row| row.get(0),
    )
    .optional()
}

// 复习页的主动标记可以让已掌握的题重新待练。重放作答页事件仍走 mark_expression。
pub fn flag_expression(
    tx: &Transaction<'_>,
    session_id: &str,
    question_id: &str,
) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE attempts SET expression_marked = 1 WHERE session_id = ?1 AND question_id = ?2",
        params![session_id, question_id],
    )?;
    queue(tx, question_id, false)
}

fn queue(tx: &Transaction<'_>, question_id: &str, incorrect: bool) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO reviews (question_id, incorrect, expression) VALUES (?1, ?2, ?3)
         ON CONFLICT(question_id) DO UPDATE SET
             incorrect = reviews.incorrect OR excluded.incorrect,
             expression = reviews.expression OR excluded.expression,
             mastered_at = NULL",
        params![question_id, incorrect, !incorrect],
    )?;
    Ok(())
}

pub fn master(tx: &Transaction<'_>, question_id: &str, now: i64) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO reviews (question_id, mastered_at) VALUES (?2, ?1)
         ON CONFLICT(question_id) DO UPDATE SET
            incorrect = 0, expression = 0, mastered_at = excluded.mastered_at
         WHERE reviews.mastered_at IS NULL",
        params![now, question_id],
    )?;
    Ok(())
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub pending: bool,
    pub incorrect: bool,
    pub expression: bool,
    pub mastered_at: Option<i64>,
}

pub fn review(conn: &Connection, question_id: &str) -> rusqlite::Result<Review> {
    let review = conn
        .query_row(
            "SELECT incorrect, expression, mastered_at FROM reviews WHERE question_id = ?1",
            [question_id],
            |row| {
                let incorrect = row.get(0)?;
                let expression = row.get(1)?;
                Ok(Review {
                    pending: incorrect || expression,
                    incorrect,
                    expression,
                    mastered_at: row.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(review.unwrap_or_default())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub attempts: i64,
    pub correct: i64,
    pub last_answered_at: Option<i64>,
}

pub fn stats(conn: &Connection, question_id: &str) -> rusqlite::Result<Stats> {
    conn.query_row(
        "SELECT count(*), coalesce(sum(correct), 0), max(answered_at)
         FROM attempts WHERE question_id = ?1",
        [question_id],
        |row| {
            Ok(Stats {
                attempts: row.get(0)?,
                correct: row.get(1)?,
                last_answered_at: row.get(2)?,
            })
        },
    )
}

pub struct History {
    pub question_id: String,
    pub latest: Attempt,
    pub review: Review,
    pub stats: Stats,
}

pub fn history(conn: &Connection) -> rusqlite::Result<Vec<History>> {
    // 同毫秒内多次作答，以插入顺序消歧，保证列表和手动标记选中同一次作答。
    let mut statement = conn.prepare(
        "WITH totals AS (
            SELECT question_id, count(*) AS total, sum(correct) AS hits
            FROM attempts GROUP BY question_id
         )
         SELECT a.question_id, a.option_id, a.correct, a.answered_at, a.expression_marked,
             coalesce(r.incorrect, 0), coalesce(r.expression, 0), r.mastered_at, t.total, t.hits
         FROM totals t JOIN attempts a ON a.rowid = (
             SELECT rowid FROM attempts WHERE question_id = t.question_id
             ORDER BY answered_at DESC, rowid DESC LIMIT 1
         )
         LEFT JOIN reviews r ON r.question_id = t.question_id
         ORDER BY a.answered_at DESC, a.rowid DESC",
    )?;
    let rows = statement.query_map([], |row| {
        let answered_at = row.get(3)?;
        let incorrect = row.get(5)?;
        let expression = row.get(6)?;
        Ok(History {
            question_id: row.get(0)?,
            latest: Attempt {
                option_id: row.get(1)?,
                correct: row.get(2)?,
                answered_at,
                expression_marked: row.get(4)?,
            },
            review: Review {
                pending: incorrect || expression,
                incorrect,
                expression,
                mastered_at: row.get(7)?,
            },
            stats: Stats {
                attempts: row.get(8)?,
                correct: row.get(9)?,
                last_answered_at: Some(answered_at),
            },
        })
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Barrier};
    use std::thread;
    use tempfile::tempdir;

    #[test]
    fn migration_backfills_only_wrong_questions_and_keeps_records() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("upgrade.sqlite3");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO attempts VALUES
             ('a', 'q1', 1, 'x', 0, 1), ('b', 'q1', 1, 'y', 0, 2), ('c', 'q2', 1, 'z', 1, 3);",
        )
        .unwrap();
        drop(old);
        let conn = open(&path).unwrap();
        assert_eq!(stats(&conn, "q1").unwrap().attempts, 2);
        assert!(review(&conn, "q1").unwrap().incorrect);
        assert!(!review(&conn, "q2").unwrap().pending);
        assert!(!attempt(&conn, "c").unwrap().unwrap().expression_marked);
        drop(conn);
        assert_eq!(stats(&open(&path).unwrap(), "q1").unwrap().attempts, 2);
    }

    #[test]
    fn failed_migration_rolls_back_and_future_version_is_preserved() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("version.sqlite3");
        let old = Connection::open(&path).unwrap();
        old.execute_batch("CREATE TABLE reviews (legacy TEXT);")
            .unwrap();
        assert!(matches!(open(&path), Err(OpenError::Sql(_))));
        assert!(!old.table_exists(None, "attempts").unwrap());
        let version = || old.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0));
        assert_eq!(version().unwrap(), 0);
        old.pragma_update(None, "user_version", 999).unwrap();
        assert!(matches!(
            open(&path),
            Err(OpenError::UnsupportedVersion(999))
        ));
        assert_eq!(version().unwrap(), 999);
        assert!(old.table_exists(None, "reviews").unwrap());
    }

    fn p11_database(path: &Path) -> Connection {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.execute_batch(MIGRATIONS[1]).unwrap();
        conn.execute_batch(
            "PRAGMA user_version = 2;
             INSERT INTO attempts VALUES
              ('old-1', 'sql.stock.boundary', 1, 'gte', 0, 100, 0),
              ('old-2', 'sql.stock.boundary', 1, 'gt', 1, 100, 1);
             INSERT INTO reviews VALUES ('sql.stock.boundary', 0, 1, NULL);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn p11_upgrade_keeps_attempts_expression_and_stable_question_identity() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("p11.sqlite3");
        drop(p11_database(&path));
        for _ in 0..2 {
            let conn = open(&path).unwrap();
            let version: i64 = conn
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, 3);
            assert_eq!(settings(&conn).unwrap(), Settings::default());
            assert_eq!(position(&conn).unwrap(), None);
            let records = history(&conn).unwrap();
            assert_eq!(records.len(), 1);
            let record = &records[0];
            assert_eq!(record.question_id, "sql.stock.boundary");
            assert_eq!(record.stats.attempts, 2);
            assert_eq!(record.stats.correct, 1);
            assert_eq!(record.latest.option_id, "gt");
            assert!(record.latest.correct && record.latest.expression_marked);
            assert!(record.review.expression && !record.review.incorrect);
            assert_eq!(
                latest_session(&conn, &record.question_id)
                    .unwrap()
                    .as_deref(),
                Some("old-2")
            );
        }
    }

    #[test]
    fn incomplete_p11_schema_does_not_advance_version_or_overwrite_old_rows() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("incomplete.sqlite3");
        let old = p11_database(&path);
        old.execute_batch("ALTER TABLE reviews RENAME COLUMN expression TO legacy_expression")
            .unwrap();
        assert!(matches!(open(&path), Err(OpenError::Sql(_))));
        let version: i64 = old
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
        assert!(!old.table_exists(None, "preferences").unwrap());
        let flag: bool = old
            .query_row("SELECT legacy_expression FROM reviews", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(flag);
        assert_eq!(stats(&old, "sql.stock.boundary").unwrap().attempts, 2);
    }

    #[test]
    fn failed_p11_upgrade_preserves_schema_version_and_original_data() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("conflict.sqlite3");
        let old = p11_database(&path);
        old.execute_batch("CREATE INDEX attempts_by_time ON attempts(session_id)")
            .unwrap();
        assert!(matches!(open(&path), Err(OpenError::Sql(_))));
        assert!(!old.table_exists(None, "preferences").unwrap());
        let version: i64 = old
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
        assert_eq!(stats(&old, "sql.stock.boundary").unwrap().attempts, 2);
        assert_eq!(attempt(&old, "old-1").unwrap().unwrap().option_id, "gte");
        assert!(review(&old, "sql.stock.boundary").unwrap().expression);
        let integrity: String = old
            .pragma_query_value(None, "integrity_check", |row| row.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn concurrent_submissions_share_one_settlement_and_review_reason() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("parallel.sqlite3");
        let barrier = Arc::new(Barrier::new(2));
        let workers = [true, false].map(|correct| {
            let mut conn = open(&path).unwrap();
            let start = Arc::clone(&barrier);
            thread::spawn(move || {
                start.wait();
                let tx = conn
                    .transaction_with_behavior(TransactionBehavior::Immediate)
                    .unwrap();
                let choice = if correct { "right" } else { "wrong" };
                record(&tx, "same", "q", 1, choice, correct, 100).unwrap();
                tx.commit().unwrap();
            })
        });
        for worker in workers {
            worker.join().unwrap();
        }
        let conn = open(&path).unwrap();
        let result = attempt(&conn, "same").unwrap().unwrap();
        assert_eq!(stats(&conn, "q").unwrap().attempts, 1);
        assert_eq!(result.correct, result.option_id == "right");
        assert_eq!(review(&conn, "q").unwrap().incorrect, !result.correct);
    }
}
