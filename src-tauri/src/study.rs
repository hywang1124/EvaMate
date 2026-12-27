use crate::db;
pub use db::Settings;
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

mod bank;
mod learning;
mod queue;
mod schedule;
use db::Origin;
pub use learning::{Entry, Learning};
pub use queue::Mode;
pub use schedule::Reason;
use schedule::{Decision, Moment};
#[cfg(test)]
mod intervals;
#[cfg(test)]
mod scenarios;

#[derive(Debug, thiserror::Error)]
pub enum StudyError {
    #[error(transparent)]
    Open(#[from] db::OpenError),
    #[error("无法读写本地学习记录：{0}")]
    Sql(#[from] rusqlite::Error),
    #[error("内置题目格式或选项引用错误。")]
    InvalidQuestion,
    #[error("题目已切换，请重新打开当前题目。")]
    StaleSession,
    #[error("请先选择一个答案。")]
    Unanswered,
    #[error("选项不存在，请重新打开当前题目。")]
    InvalidOption,
    #[error("只有答对时才可标记「猜对了」。")]
    InvalidGuess,
    #[error("系统时间异常，无法记录作答时间。")]
    Clock,
    #[error("请选择小型、标准或大型。")]
    InvalidSize,
    #[error("当前范围没有可练习的题目，请调整分类或学习模式。")]
    EmptyQueue,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Action {
    Begin,
    StudyNext {
        mode: Mode,
        category: Option<String>,
    },
    Pick {
        question_id: String,
    },
    Diagnose {
        session_id: String,
        reasons: Vec<Reason>,
    },
    SetKnowledge {
        question_id: String,
        mastered: bool,
    },
    SetExpression {
        question_id: String,
        mastered: bool,
    },
    Submit {
        session_id: String,
        option_id: String,
    },
    Retry {
        session_id: String,
    },
    Challenge {
        question_id: String,
    },
    MarkExpression {
        session_id: String,
    },
    Master {
        question_id: String,
    },
    FlagExpression {
        question_id: String,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Row {
    id: String,
    stock: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Choice {
    id: String,
    text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub difficulty: u8,
    #[serde(default)]
    pub term_ids: Vec<String>,
    title: String,
    prompt: String,
    rows: Vec<Row>,
    sql: String,
    options: Vec<Choice>,
    hint_zh: String,
    #[serde(skip_deserializing)]
    knowledge: String,
    #[serde(skip_deserializing)]
    source: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Term {
    ja: String,
    sql: String,
    zh: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Explanation {
    explanation_ja: String,
    explanation_zh: String,
    terms: Vec<Term>,
    misconception_zh: String,
    review_prompt_ja: String,
    reference_ja: String,
    #[serde(default)]
    reference_zh: String,
}

#[derive(Deserialize)]
struct Source {
    kind: String,
    author: String,
    year: u16,
    number: String,
    adapted: bool,
    permission: String,
}

// Deliberately not serializable. Only Answer exposes the solution to the webview.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(flatten)]
    question: Question,
    revision: u32,
    exam_code: String,
    exam_version: String,
    section: String,
    knowledge_points: Vec<String>,
    source: Source,
    question_type: String,
    correct_option_ids: [String; 1],
    #[serde(flatten)]
    explanation: Explanation,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub session_id: String,
    pub reasons: Vec<Reason>,
    option_id: String,
    pub correct: bool,
    correct_option_id: String,
    answered_at: i64,
    expression_marked: bool,
    #[serde(flatten)]
    explanation: Explanation,
}

impl Item {
    fn answer(&self, attempt: db::Attempt) -> Answer {
        Answer {
            session_id: attempt.session_id,
            reasons: Reason::list(attempt.reasons),
            option_id: attempt.option_id,
            correct: attempt.correct,
            correct_option_id: self.correct_option_ids[0].clone(),
            answered_at: attempt.answered_at,
            expression_marked: attempt.expression_marked,
            explanation: self.explanation.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub session_id: String,
    pub origin: Origin,
    pub answer: Option<Answer>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub question: Question,
    pub session: Option<Session>,
    pub review: db::Review,
    pub stats: db::Stats,
    pub records: Vec<ReviewRecord>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReviewRecord {
    question: Question,
    answer: Answer,
    review: db::Review,
    stats: db::Stats,
}

impl Snapshot {
    fn read(
        conn: &Connection,
        item: &Item,
        active: Option<&str>,
        origin: Origin,
    ) -> rusqlite::Result<Self> {
        let session = match active {
            Some(id) => Some(Session {
                session_id: id.to_owned(),
                origin,
                answer: db::attempt(conn, id)?.map(|attempt| item.answer(attempt)),
            }),
            None => None,
        };
        Ok(Self {
            question: item.question.clone(),
            session,
            review: db::review(conn, &item.question.id)?,
            stats: db::stats(conn, &item.question.id)?,
            records: Vec::new(),
        })
    }

    fn include_history(&mut self, conn: &Connection, bank: &[Item]) -> rusqlite::Result<()> {
        self.records = db::history(conn)?
            .into_iter()
            .filter_map(|row| {
                let item = bank
                    .iter()
                    .find(|item| item.question.id == row.question_id)?;
                Some(ReviewRecord {
                    question: item.question.clone(),
                    answer: item.answer(row.latest),
                    review: row.review,
                    stats: row.stats,
                })
            })
            .collect();
        Ok(())
    }
}

pub struct Study {
    conn: Connection,
    bank: Vec<Item>,
    current: usize,
    active: Option<String>,
    origin: Origin,
    ids: String,
    clock: Box<dyn Fn() -> Moment + Send>,
}

impl Study {
    pub fn open(path: &Path) -> Result<Self, StudyError> {
        let bank = bank::load()?;
        let conn = db::open(path)?;
        let recent = db::recent_question(&conn)?;
        let current = bank
            .iter()
            .position(|item| Some(&item.question.id) == recent.as_ref())
            .unwrap_or(0);
        let ids = serde_json::to_string(&bank.iter().map(|i| &i.question.id).collect::<Vec<_>>())
            .map_err(|_| StudyError::InvalidQuestion)?;
        Ok(Self {
            ids,
            origin: Origin::New,
            clock: Box::new(Moment::now),
            bank,
            current,
            conn,
            active: None,
        })
    }

    pub fn kv(&self, key: &str) -> Result<Option<String>, StudyError> {
        Ok(db::kv(&self.conn, key)?)
    }

    pub fn set_kv(&mut self, key: &str, value: &str) -> Result<(), StudyError> {
        Ok(db::set_kv(&self.conn, key, value)?)
    }

    pub fn today(&self) -> Result<String, StudyError> {
        Ok((self.clock)().day.to_string())
    }

    pub fn today_completed(&self) -> Result<u32, StudyError> {
        self.completed_on((self.clock)().day)
    }

    pub(crate) fn completed_on(&self, day: chrono::NaiveDate) -> Result<u32, StudyError> {
        Ok(self.conn.query_row(
            "SELECT count(DISTINCT question_id) FROM attempts WHERE study_day=?1
              AND question_id IN (SELECT value FROM json_each(?2))",
            (day.to_string(), &self.ids),
            |row| row.get(0),
        )?)
    }

    /// 邀请发出前只探测能否开题，不创建会话，也不改变当前学习模式。
    pub fn has_candidate(&self, mode: Mode) -> Result<bool, StudyError> {
        if mode == Mode::Mixed {
            return Ok(!self.bank.is_empty());
        }
        match queue::select(&self.conn, &self.bank, mode, None, (self.clock)().day) {
            Ok(_) => Ok(true),
            Err(StudyError::EmptyQueue) => Ok(false),
            Err(error) => Err(error),
        }
    }

    #[cfg(test)]
    pub(crate) fn freeze_at(&mut self, local: chrono::DateTime<chrono::FixedOffset>) {
        let now = Moment {
            at: local.timestamp_millis(),
            day: local.date_naive(),
        };
        self.clock = Box::new(move || now);
    }

    pub fn has_unanswered(&self) -> Result<bool, StudyError> {
        match &self.active {
            Some(id) => Ok(db::attempt(&self.conn, id)?.is_none()),
            None => Ok(false),
        }
    }

    pub fn settings(&self) -> Result<Settings, StudyError> {
        Ok(db::settings(&self.conn)?)
    }

    pub fn save_settings(&mut self, settings: Settings) -> Result<(), StudyError> {
        if !matches!(settings.size, 160 | 220 | 280) {
            return Err(StudyError::InvalidSize);
        }
        Ok(db::save_settings(&self.conn, settings)?)
    }

    pub fn position(&self) -> Result<Option<(i32, i32)>, StudyError> {
        Ok(db::position(&self.conn)?)
    }

    pub fn save_position(&mut self, x: i32, y: i32) -> Result<(), StudyError> {
        Ok(db::save_position(&self.conn, x, y)?)
    }

    pub fn snapshot(&self) -> Result<Snapshot, StudyError> {
        self.read_snapshot(true)
    }

    pub fn quiz_snapshot(&self) -> Result<Snapshot, StudyError> {
        self.read_snapshot(false)
    }

    fn read_snapshot(&self, with_history: bool) -> Result<Snapshot, StudyError> {
        // 作答、统计和复习列表必须读取同一次提交。答题页不加载含解析的历史。
        let tx = self.conn.unchecked_transaction()?;
        let mut snapshot = Snapshot::read(
            &tx,
            &self.bank[self.current],
            self.active.as_deref(),
            self.origin,
        )?;
        if with_history {
            snapshot.include_history(&tx, &self.bank)?;
        }
        tx.commit()?;
        Ok(snapshot)
    }

    pub fn act(&mut self, action: Action) -> Result<Snapshot, StudyError> {
        let now = (self.clock)();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut current = self.current;
        let item = &self.bank[current];
        let q = &item.question;
        let mut active = self.active.clone();
        let mut origin = self.origin;
        let needs_history = matches!(
            action,
            Action::Master { .. }
                | Action::FlagExpression { .. }
                | Action::SetExpression { .. }
                | Action::SetKnowledge { .. }
        );
        let lookup = |id: &str| {
            self.bank
                .iter()
                .position(|item| item.question.id == id)
                .ok_or(StudyError::InvalidQuestion)
        };
        let reviewed = |id: &str| {
            let index = lookup(id)?;
            let session = db::latest_session(&tx, id)?.ok_or(StudyError::Unanswered)?;
            Ok::<_, StudyError>((index, session))
        };
        match action {
            Action::Begin | Action::StudyNext { .. } => {
                let reuse = match &active {
                    Some(id) => db::attempt(&tx, id)?.is_none(),
                    None => false,
                };
                if !reuse {
                    let (mode, category) = match action {
                        Action::StudyNext { mode, category } => (mode, category),
                        _ => (Mode::Mixed, None),
                    };
                    (current, origin) =
                        queue::select(&tx, &self.bank, mode, category.as_deref(), now.day)?;
                    active = Some(Uuid::new_v4().to_string());
                }
            }
            Action::Pick { question_id } => {
                current = lookup(&question_id)?;
                origin = queue::origin(&tx, &question_id, now.day)?;
                active = Some(Uuid::new_v4().to_string());
            }
            Action::Challenge { question_id } => {
                current = reviewed(&question_id)?.0;
                origin = Origin::Practice;
                active = Some(Uuid::new_v4().to_string());
            }
            Action::Submit {
                session_id,
                option_id,
            } => {
                check_session(active.as_deref(), &session_id)?;
                if !q.options.iter().any(|choice| choice.id == option_id) {
                    return Err(StudyError::InvalidOption);
                }
                origin = schedule::submit(
                    &tx,
                    db::Attempt {
                        session_id,
                        question_id: q.id.clone(),
                        revision: item.revision,
                        correct: option_id == item.correct_option_ids[0],
                        option_id,
                        answered_at: now.at,
                        expression_marked: false,
                        reasons: 0,
                        day: now.day,
                        origin,
                    },
                )?;
            }
            Action::Retry { session_id } => {
                check_answered(&tx, active.as_deref(), &session_id)?;
                origin = Origin::Practice;
                active = Some(Uuid::new_v4().to_string());
            }
            Action::Diagnose {
                session_id,
                reasons,
            } => {
                schedule::diagnose(&tx, &session_id, Reason::mask(&reasons), now)?;
            }
            Action::MarkExpression { session_id } => {
                check_session(active.as_deref(), &session_id)?;
                let a = db::attempt(&tx, &session_id)?.ok_or(StudyError::Unanswered)?;
                schedule::diagnose(&tx, &session_id, a.reasons | Reason::Expression as u8, now)?;
            }
            Action::Master { question_id } => {
                let (_, session) = reviewed(&question_id)?;
                schedule::decide(&tx, &question_id, &session, Decision::Both, now)?;
            }
            Action::FlagExpression { question_id } => {
                let (_, session) = reviewed(&question_id)?;
                let a = db::attempt(&tx, &session)?.ok_or(StudyError::Unanswered)?;
                db::save_reasons(&tx, &session, a.reasons | Reason::Expression as u8, true)?;
                schedule::decide(
                    &tx,
                    &question_id,
                    &session,
                    Decision::Expression(false),
                    now,
                )?;
            }
            Action::SetExpression {
                question_id,
                mastered,
            } => {
                let (_, session) = reviewed(&question_id)?;
                schedule::decide(
                    &tx,
                    &question_id,
                    &session,
                    Decision::Expression(mastered),
                    now,
                )?;
            }
            Action::SetKnowledge {
                question_id,
                mastered,
            } => {
                let (_, session) = reviewed(&question_id)?;
                schedule::decide(
                    &tx,
                    &question_id,
                    &session,
                    Decision::Knowledge(mastered),
                    now,
                )?;
            }
        }
        let mut snapshot = Snapshot::read(&tx, &self.bank[current], active.as_deref(), origin)?;
        if needs_history {
            snapshot.include_history(&tx, &self.bank)?;
        }
        tx.commit()?;
        self.current = current;
        self.active = active;
        self.origin = origin;
        Ok(snapshot)
    }
}

fn check_session(active: Option<&str>, id: &str) -> Result<(), StudyError> {
    if active != Some(id) {
        return Err(StudyError::StaleSession);
    }
    Ok(())
}

fn check_answered(conn: &Connection, active: Option<&str>, id: &str) -> Result<(), StudyError> {
    check_session(active, id)?;
    if db::attempt(conn, id)?.is_none() {
        return Err(StudyError::Unanswered);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
