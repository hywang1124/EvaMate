use crate::db;
pub use db::Settings;
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

mod bank;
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
    #[error("系统时间异常，无法记录作答时间。")]
    Clock,
    #[error("请选择小型、标准或大型。")]
    InvalidSize,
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
    fn read(conn: &Connection, item: &Item, active: Option<&str>) -> rusqlite::Result<Self> {
        let session = match active {
            Some(id) => Some(Session {
                session_id: id.to_owned(),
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
        Ok(Self {
            bank,
            current,
            conn,
            active: None,
        })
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
        let mut snapshot = Snapshot::read(&tx, &self.bank[self.current], self.active.as_deref())?;
        if with_history {
            snapshot.include_history(&tx, &self.bank)?;
        }
        tx.commit()?;
        Ok(snapshot)
    }

    pub fn act(&mut self, action: Action) -> Result<Snapshot, StudyError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut current = self.current;
        let item = &self.bank[current];
        let q = &item.question;
        let mut active = self.active.clone();
        let needs_history = matches!(
            action,
            Action::Master { .. } | Action::FlagExpression { .. }
        );
        let reviewed = |id: &str| {
            let index = self
                .bank
                .iter()
                .position(|item| item.question.id == id)
                .ok_or(StudyError::InvalidQuestion)?;
            let session = db::latest_session(&tx, id)?.ok_or(StudyError::Unanswered)?;
            Ok::<_, StudyError>((index, session))
        };
        match action {
            Action::Begin => {
                let reuse = match &active {
                    Some(id) => db::attempt(&tx, id)?.is_none(),
                    None => false,
                };
                if !reuse {
                    // 只按题包顺序轮换。未交卷的会话仍可继续，重启后接在最近一题之后。
                    if active.is_some()
                        || db::recent_question(&tx)?.as_deref() == Some(q.id.as_str())
                    {
                        current = (current + 1) % self.bank.len();
                    }
                    active = Some(Uuid::new_v4().to_string());
                }
            }
            Action::Challenge { question_id } => {
                current = reviewed(&question_id)?.0;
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
                db::record(
                    &tx,
                    &session_id,
                    &q.id,
                    item.revision,
                    &option_id,
                    option_id == item.correct_option_ids[0],
                    now_ms()?,
                )?;
            }
            Action::Retry { session_id } => {
                check_answered(&tx, active.as_deref(), &session_id)?;
                active = Some(Uuid::new_v4().to_string());
            }
            Action::MarkExpression { session_id } => {
                check_answered(&tx, active.as_deref(), &session_id)?;
                db::mark_expression(&tx, &session_id, &q.id)?;
            }
            Action::Master { question_id } => {
                reviewed(&question_id)?;
                db::master(&tx, &question_id, now_ms()?)?;
            }
            Action::FlagExpression { question_id } => {
                let (_, session) = reviewed(&question_id)?;
                db::flag_expression(&tx, &session, &question_id)?;
            }
        }
        let mut snapshot = Snapshot::read(&tx, &self.bank[current], active.as_deref())?;
        if needs_history {
            snapshot.include_history(&tx, &self.bank)?;
        }
        tx.commit()?;
        self.current = current;
        self.active = active;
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

fn now_ms() -> Result<i64, StudyError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StudyError::Clock)?
        .as_millis()
        .try_into()
        .map_err(|_| StudyError::Clock)
}

#[cfg(test)]
mod tests {
    use super::bank::BANK;
    use super::*;
    use serde_json::{json, to_value};
    use std::collections::BTreeSet;
    use tempfile::tempdir;

    fn study() -> Study {
        Study::open(Path::new(":memory:")).unwrap()
    }

    fn begin(study: &mut Study) -> String {
        study
            .act(Action::Begin)
            .unwrap()
            .session
            .unwrap()
            .session_id
    }

    fn submit(id: &str, option: &str) -> Action {
        Action::Submit {
            session_id: id.into(),
            option_id: option.into(),
        }
    }

    fn mark(id: &str) -> Action {
        Action::MarkExpression {
            session_id: id.into(),
        }
    }

    fn master(study: &mut Study) -> Snapshot {
        study
            .act(Action::Master {
                question_id: study.bank[study.current].question.id.clone(),
            })
            .unwrap()
    }

    #[test]
    fn example_sql_matches_exactly_one_choice_and_requirement_includes_boundary() {
        let item = Item::parse(BANK).unwrap();
        let q = item.question;
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE products (id TEXT PRIMARY KEY, stock INTEGER);")
            .unwrap();
        for row in q.rows {
            conn.execute("INSERT INTO products VALUES (?1, ?2)", (&row.id, row.stock))
                .unwrap();
        }
        // The question asks about membership, not the order of rows without ORDER BY.
        let result = |sql: &str| {
            conn.prepare(sql)
                .unwrap()
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<rusqlite::Result<BTreeSet<_>>>()
                .unwrap()
        };
        let actual = result(&q.sql);
        let requirement = result("SELECT id FROM products WHERE stock >= 20");
        assert_eq!(
            actual,
            BTreeSet::from(["103".to_string(), "104".to_string()])
        );
        assert_eq!(
            requirement.difference(&actual).collect::<Vec<_>>(),
            vec!["102"]
        );
        let matches: Vec<_> = q
            .options
            .iter()
            .filter(|o| {
                o.text
                    .split('、')
                    .map(str::to_owned)
                    .collect::<BTreeSet<_>>()
                    == actual
            })
            .map(|o| &o.id)
            .collect();
        assert_eq!(q.options.len(), 4);
        assert_eq!(matches, vec![&item.correct_option_ids[0]]);
    }

    #[test]
    fn duplicate_and_missing_answer_references_are_rejected() {
        for malformed in [
            BANK.replace("\"id\": \"gte\"", "\"id\": \"gt\""),
            BANK.replace("[\"gt\"]", "[\"unknown\"]"),
            BANK.replace("[\"gt\"]", "[\"gt\", \"eq\"]"),
        ] {
            assert!(matches!(
                Item::parse(&malformed),
                Err(StudyError::InvalidQuestion)
            ));
        }
    }

    #[test]
    fn webview_contract_hides_solution_and_rejects_client_grading() {
        let mut app = study();
        let id = begin(&mut app);
        assert_eq!(id, begin(&mut app));
        let first = to_value(app.snapshot().unwrap()).unwrap();
        assert_eq!(first["session"]["sessionId"], id);
        assert_eq!(first["stats"]["attempts"], 0);
        assert!(first["session"]["answer"].is_null());
        assert!(!first.to_string().contains("correctOption"));
        assert!(!first.to_string().contains("explanationJa"));
        let mut action = json!({"type":"submit", "sessionId":id, "optionId":"gt", "correct":false});
        assert!(serde_json::from_value::<Action>(action.clone()).is_err());
        action.as_object_mut().unwrap().remove("correct");
        let action = serde_json::from_value(action).unwrap();
        let result = to_value(app.act(action).unwrap()).unwrap();
        let answer = &result["session"]["answer"];
        assert_eq!(answer["correct"], true);
        assert_eq!(answer["correctOptionId"], "gt");
        assert!(answer["explanationJa"].is_string());
        assert_eq!(answer["terms"][0]["sql"], ">= 20");
        assert_eq!(answer["answeredAt"], result["stats"]["lastAnsweredAt"]);
        assert!(answer["answeredAt"].as_i64().unwrap() > 0);
        assert_eq!(result["review"]["pending"], false);
    }

    #[test]
    fn correct_answer_can_require_expression_review_across_restarts() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("study.sqlite3");
        let mut app = Study::open(&path).unwrap();
        let id = begin(&mut app);
        let correct = app.act(submit(&id, "gt")).unwrap();
        assert_eq!(correct.stats.correct, 1);
        assert!(!correct.review.pending);
        assert!(app.act(mark(&id)).unwrap().review.expression);
        drop(app);

        let mut reopened = Study::open(&path).unwrap();
        let saved = reopened.snapshot().unwrap();
        assert!(saved.session.is_none());
        assert!(saved.review.pending && saved.review.expression && !saved.review.incorrect);
        assert_eq!(saved.stats.last_answered_at, correct.stats.last_answered_at);
        let next = reopened
            .act(Action::Challenge {
                question_id: saved.question.id,
            })
            .unwrap()
            .session
            .unwrap()
            .session_id;
        assert_ne!(id, next);
        assert!(reopened.act(submit(&next, "gt")).unwrap().review.expression);
        let cleared = master(&mut reopened);
        assert!(cleared.review.mastered_at.is_some());
        assert!(!cleared.review.pending && !cleared.review.expression);
        drop(reopened);

        let final_app = Study::open(&path).unwrap();
        let history = final_app.snapshot().unwrap();
        assert_eq!(history.review.mastered_at, cleared.review.mastered_at);
        assert_eq!(history.stats.attempts, 2);
        assert_eq!(history.stats.correct, 2);
        assert!(
            db::attempt(&final_app.conn, &id)
                .unwrap()
                .unwrap()
                .expression_marked
        );
    }

    #[test]
    fn wrong_answer_replays_do_not_change_history_or_undo_mastery() {
        let mut app = study();
        let id = begin(&mut app);
        let wrong = app.act(submit(&id, "gte")).unwrap();
        assert!(wrong.review.pending && wrong.review.incorrect);
        let replay = app.act(submit(&id, "gt")).unwrap();
        assert_eq!(to_value(replay).unwrap(), to_value(wrong).unwrap());
        let marked = app.act(mark(&id)).unwrap();
        assert!(marked.review.incorrect && marked.review.expression);
        let cleared = master(&mut app);
        assert!(!cleared.review.pending);
        assert!(!app.act(submit(&id, "gte")).unwrap().review.pending);
        assert!(!app.act(mark(&id)).unwrap().review.pending);
        let again = master(&mut app);
        assert_eq!(cleared.review.mastered_at, again.review.mastered_at);
        assert!(again.session.unwrap().answer.unwrap().expression_marked);
        assert_eq!(again.stats.attempts, 1);
        assert_eq!(again.stats.correct, 0);
    }

    #[test]
    fn retry_requires_an_answer_and_rejects_stale_events() {
        let mut app = study();
        let first = begin(&mut app);
        let retry = Action::Retry {
            session_id: first.clone(),
        };
        assert!(matches!(app.act(mark(&first)), Err(StudyError::Unanswered)));
        assert!(matches!(
            app.act(retry.clone()),
            Err(StudyError::Unanswered)
        ));
        assert!(matches!(
            app.act(submit(&first, "?!")),
            Err(StudyError::InvalidOption)
        ));
        assert_eq!(app.snapshot().unwrap().stats.attempts, 0);
        app.act(submit(&first, "eq")).unwrap();
        let second = app.act(retry.clone()).unwrap().session.unwrap();
        assert_ne!(first, second.session_id);
        assert!(second.answer.is_none());
        for stale in [retry, mark(&first), submit(&first, "gte")] {
            assert!(matches!(app.act(stale), Err(StudyError::StaleSession)));
        }
        let answer = app.act(submit(&second.session_id, "gt")).unwrap();
        assert_eq!(answer.stats.attempts, 2);
        assert_eq!(answer.stats.correct, 1);
        assert!(answer.review.incorrect);
        assert_ne!(begin(&mut app), second.session_id);
    }

    #[test]
    fn failed_review_write_rolls_back_submission_and_allows_retry() {
        let mut app = study();
        let id = begin(&mut app);
        app.conn.execute_batch(
            "CREATE TRIGGER fail BEFORE INSERT ON reviews BEGIN SELECT RAISE(ABORT, 'fault'); END;",
        ).unwrap();
        assert!(matches!(
            app.act(submit(&id, "eq")),
            Err(StudyError::Sql(_))
        ));
        let before = app.snapshot().unwrap();
        assert_eq!(before.stats.attempts, 0);
        assert!(!before.review.pending);
        assert!(before.session.unwrap().answer.is_none());
        app.conn.execute_batch("DROP TRIGGER fail;").unwrap();
        assert!(app.act(submit(&id, "eq")).unwrap().review.incorrect);
    }
}
