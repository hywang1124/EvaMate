use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

mod memory;
mod upgrade;
use chrono::NaiveDate;
pub use memory::{Expression, Knowledge, Memory, Origin, Phase};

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
    include_str!("db/v4.sql"),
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
    conn.pragma_update(None, "foreign_keys", true)?;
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
        let invalid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM attempts WHERE study_day IS NULL OR revision <= 0)
                 OR EXISTS(SELECT 1 FROM reviews r WHERE NOT EXISTS (
                     SELECT 1 FROM attempts a WHERE a.question_id = r.question_id))",
            [],
            |row| row.get(0),
        )?;
        if invalid {
            return Err(OpenError::Sql(rusqlite::Error::InvalidQuery));
        }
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

pub fn kv(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM local_values WHERE key = ?1",
        [key],
        |row| row.get(0),
    )
    .optional()
}

pub fn set_kv(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO local_values(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [key, value],
    )?;
    Ok(())
}

pub struct Attempt {
    pub session_id: String,
    pub question_id: String,
    pub revision: u32,
    pub option_id: String,
    pub correct: bool,
    pub answered_at: i64,
    pub expression_marked: bool,
    pub reasons: u8,
    pub origin: Origin,
    pub day: NaiveDate,
}

impl Attempt {
    pub fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            session_id: row.get("session_id")?,
            question_id: row.get("question_id")?,
            revision: row.get("revision")?,
            option_id: row.get("option_id")?,
            correct: row.get("correct")?,
            answered_at: row.get("answered_at")?,
            expression_marked: row.get("expression_marked")?,
            reasons: row.get("reasons")?,
            origin: row.get("origin")?,
            day: row
                .get::<_, String>("study_day")?
                .parse()
                .map_err(|_| rusqlite::Error::InvalidQuery)?,
        })
    }
}

pub fn attempt(conn: &Connection, session_id: &str) -> rusqlite::Result<Option<Attempt>> {
    conn.query_row(
        "SELECT * FROM attempts WHERE session_id = ?1",
        [session_id],
        Attempt::read,
    )
    .optional()
}

pub fn record(
    tx: &Transaction<'_>,
    a: &Attempt,
    prior: Memory,
    next: Memory,
) -> rusqlite::Result<()> {
    let before = serde_json::to_string(&prior).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let inserted = tx.execute(
        "INSERT INTO attempts (session_id, question_id, revision, option_id, correct, answered_at,
              study_day, origin, prior_state)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT(session_id) DO NOTHING",
        params![
            a.session_id,
            a.question_id,
            a.revision,
            a.option_id,
            a.correct,
            a.answered_at,
            a.day.to_string(),
            a.origin.key(),
            before
        ],
    )?;
    if inserted == 1 {
        next.save(tx, &a.question_id, &a.session_id, a.answered_at, "answer")?;
    }
    Ok(())
}

pub fn previous(conn: &Connection, session: &str) -> rusqlite::Result<Option<Memory>> {
    let prior: Option<String> = conn.query_row(
        "SELECT prior_state FROM attempts WHERE session_id = ?1",
        [session],
        |r| r.get(0),
    )?;
    prior
        .map(|json| serde_json::from_str(&json).map_err(|_| rusqlite::Error::InvalidQuery))
        .transpose()
}

pub fn save_reasons(
    tx: &Transaction<'_>,
    session: &str,
    reasons: u8,
    expression: bool,
) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE attempts SET reasons=?1, expression_marked=?2 WHERE session_id=?3",
        params![reasons, expression, session],
    )?;
    Ok(())
}

// 以提交顺序为准。切换时区、系统时间回拨或同毫秒作答都不能让最新记录倒退。
pub fn recent_question(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT question_id FROM attempts ORDER BY rowid DESC LIMIT 1",
        [],
        |row| row.get(0),
    )
    .optional()
}

pub fn latest_session(conn: &Connection, question_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT session_id FROM attempts WHERE question_id = ?1 ORDER BY rowid DESC LIMIT 1",
        [question_id],
        |row| row.get(0),
    )
    .optional()
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub pending: bool,
    pub incorrect: bool,
    pub expression: bool,
    pub mastered_at: Option<i64>,
    pub knowledge_mastered_at: Option<i64>,
    pub expression_mastered_at: Option<i64>,
}

impl Review {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        let incorrect = row.get("incorrect")?;
        let expression = row.get("expression")?;
        Ok(Self {
            pending: incorrect || expression,
            incorrect,
            expression,
            // 旧版只有一个「掌握」标志。保留其含义，单独返回两个维度的实际时间。
            mastered_at: row.get("mastered_at")?,
            knowledge_mastered_at: row.get("knowledge_mastered_at")?,
            expression_mastered_at: row.get("expression_mastered_at")?,
        })
    }
}

pub fn review(conn: &Connection, question_id: &str) -> rusqlite::Result<Review> {
    let review = conn
        .query_row(
            "SELECT c.incorrect, c.expression_due IS NOT NULL AS expression, r.mastered_at,
                    c.mastered_at AS knowledge_mastered_at, c.expression_mastered_at
             FROM study_cards c LEFT JOIN reviews r ON r.question_id = c.question_id
             WHERE c.question_id = ?1",
            [question_id],
            Review::read,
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
        "SELECT count(*), coalesce(sum(correct), 0),
            (SELECT answered_at FROM attempts WHERE question_id=?1 ORDER BY rowid DESC LIMIT 1)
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
    let mut statement = conn.prepare(
        "WITH totals AS (
            SELECT max(rowid) AS latest, count(*) AS total, sum(correct) AS hits
            FROM attempts GROUP BY question_id
         )
         SELECT a.*, c.incorrect, c.expression_due IS NOT NULL AS expression, r.mastered_at,
                c.mastered_at AS knowledge_mastered_at, c.expression_mastered_at, t.total, t.hits
         FROM totals t JOIN attempts a ON a.rowid = t.latest
         JOIN study_cards c ON c.question_id = a.question_id
         LEFT JOIN reviews r ON r.question_id = a.question_id
         ORDER BY a.rowid DESC",
    )?;
    let rows = statement.query_map([], |row| {
        let latest = Attempt::read(row)?;
        Ok(History {
            question_id: latest.question_id.clone(),
            review: Review::read(row)?,
            stats: Stats {
                attempts: row.get("total")?,
                correct: row.get("hits")?,
                last_answered_at: Some(latest.answered_at),
            },
            latest,
        })
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests;
