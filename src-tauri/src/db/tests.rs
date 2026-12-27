use super::*;
use std::sync::{Arc, Barrier};
use std::thread;
use tempfile::tempdir;

fn p12_database(path: &Path) -> Connection {
    let old = p11_database(path);
    old.execute_batch(MIGRATIONS[2]).unwrap();
    old.execute_batch(
        "PRAGMA user_version = 3;
         UPDATE preferences SET size=280, theme='night', x=-250, y=170 WHERE id=1;
         INSERT INTO attempts VALUES
             ('old-3','sql.null.predicate',9,'is-null',1,1234567890,1),
             ('old-4','unavailable',13,'reserved',0,1234567891,0);
         INSERT INTO reviews VALUES ('sql.null.predicate',0,0,1234567899),('unavailable',1,0,NULL);",
    ).unwrap();
    old
}

#[test]
fn p12_preserves_revision_unknown_questions_appearance_and_both_review_dimensions() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old.sqlite3");
    drop(p12_database(&path));
    let conn = open(&path).unwrap();
    assert_eq!(settings(&conn).unwrap().size, 280);
    assert_eq!(settings(&conn).unwrap().theme, Theme::Night);
    assert_eq!(position(&conn).unwrap(), Some((-250, 170)));
    let legacy = attempt(&conn, "old-2").unwrap().unwrap();
    assert_eq!(legacy.origin, Origin::Practice);
    assert_eq!(legacy.answered_at, 100);
    let m = Memory::get(&conn, "sql.stock.boundary").unwrap();
    assert_eq!(m.knowledge.phase, Phase::Learning);
    assert_eq!(m.knowledge.due, legacy.day.succ_opt());
    assert_eq!(m.knowledge.reviewed_at, None);
    assert_eq!(m.expression.due, legacy.day.succ_opt());
    assert_eq!(
        Memory::get(&conn, "unavailable").unwrap().knowledge.phase,
        Phase::Relearning
    );
    let saved = Memory::get(&conn, "sql.null.predicate").unwrap();
    assert_eq!(saved.knowledge.mastered_at, Some(1234567899));
    assert_eq!(saved.expression.mastered_at, Some(1234567899));
    assert_eq!(saved.knowledge.due, None);
    assert_eq!(attempt(&conn, "old-4").unwrap().unwrap().revision, 13);
    drop(conn);
    let app = crate::study::Study::open(&path).unwrap();
    let report = app.learning().unwrap();
    assert_eq!(report.unavailable, 1);
    assert_eq!(report.metrics.attempts, 3);
    assert_eq!(report.metrics.due_attempts, 0);
    assert_eq!(report.history[0].revision, 9);
    assert_eq!(report.history[0].answer.session_id, "old-3");
    assert!(report.history.iter().all(|e| e.origin != Origin::Due));
    assert_eq!(app.history(1, 2).unwrap().len(), 2);
    let file_count = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("old.v3-"))
        .count();
    assert_eq!(file_count, 1);
}

#[test]
fn malformed_preferences_and_orphaned_reviews_abort_v4_including_all_added_columns() {
    for corrupt in [
        "ALTER TABLE preferences RENAME COLUMN size TO other",
        "INSERT INTO reviews VALUES ('missing',1,0,NULL)",
        "UPDATE attempts SET answered_at=9223372036854775807 WHERE session_id='old-1'",
        "CREATE TABLE study_events(incompatible TEXT)",
    ] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("broken.sqlite3");
        let old = p12_database(&path);
        old.execute_batch(corrupt).unwrap();
        assert!(open(&path).is_err(), "{corrupt}");
        assert_eq!(
            old.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
                .unwrap(),
            3
        );
        assert!(old.prepare("SELECT reasons FROM attempts").is_err());
        assert!(!old.table_exists(None, "study_cards").unwrap());
        assert_eq!(
            old.query_row("SELECT count(*) FROM attempts", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            4
        );
    }
}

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
        assert_eq!(version, 4);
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
    // 回滚后的连接仍是 v2，直接检查原字段，不能用只适用于 v4 的读取器。
    let option: String = old
        .query_row(
            "SELECT option_id FROM attempts WHERE session_id='old-1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(option, "gte");
    assert!(old
        .query_row(
            "SELECT expression FROM reviews WHERE question_id='sql.stock.boundary'",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap());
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
            let day = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
            let attempt = Attempt {
                session_id: "same".into(),
                question_id: "q".into(),
                revision: 1,
                option_id: choice.into(),
                correct,
                answered_at: 100,
                day,
                expression_marked: false,
                origin: Origin::New,
                reasons: 0,
            };
            let knowledge = Knowledge {
                phase: if correct {
                    Phase::Learning
                } else {
                    Phase::Relearning
                },
                due: day.succ_opt(),
                incorrect: !correct,
                ..Knowledge::default()
            };
            record(
                &tx,
                &attempt,
                Memory::default(),
                Memory {
                    knowledge,
                    ..Memory::default()
                },
            )
            .unwrap();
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
    assert_eq!(
        Memory::get(&conn, "q").unwrap().knowledge.incorrect,
        !result.correct
    );
    assert_eq!(
        conn.query_row("SELECT count(*) FROM study_events", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        1
    );
}
