use super::{db, Item, StudyError};
use chrono::NaiveDate;
use db::{Knowledge, Origin, Phase};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Mixed,
    New,
    Review,
}

pub(super) fn origin(
    conn: &Connection,
    question: &str,
    day: NaiveDate,
) -> Result<Origin, StudyError> {
    Ok(source(db::Memory::get(conn, question)?.knowledge, day))
}

fn source(state: Knowledge, day: NaiveDate) -> Origin {
    match state.phase {
        Phase::New => Origin::New,
        _ if state.due.is_some_and(|due| due <= day) => Origin::Due,
        // 猜对、概念不熟或主动重入也会进入重学阶段，不能标成历史错题。
        Phase::Relearning if state.incorrect => Origin::Relearn,
        _ => Origin::Practice,
    }
}

#[derive(Default)]
struct Candidate {
    knowledge: Knowledge,
    last: i64,
    today: bool,
}

pub(super) fn select(
    conn: &Connection,
    bank: &[Item],
    mode: Mode,
    category: Option<&str>,
    day: NaiveDate,
) -> Result<(usize, Origin), StudyError> {
    let mut stmt = conn.prepare_cached(
        "SELECT c.*, a.rowid AS seq,
                EXISTS(SELECT 1 FROM attempts p WHERE p.study_day=?1 AND p.question_id=c.question_id) AS today
         FROM study_cards c JOIN attempts a ON a.rowid=(
             SELECT rowid FROM attempts WHERE question_id=c.question_id ORDER BY rowid DESC LIMIT 1
         )",
    )?;
    let mut states = stmt
        .query_map([day.to_string()], |row| {
            let k = db::Memory::read(row)?.knowledge;
            Ok((
                row.get::<_, String>("question_id")?,
                Candidate {
                    knowledge: k,
                    last: row.get("seq")?,
                    today: row.get("today")?,
                },
            ))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;

    // 复习积压时，每连续三次复习穿插一题新题。只做新题或复习的模式不混入其他题。
    let insert_new = mode == Mode::Mixed && conn.query_row(
        "SELECT count(*)=3 AND count(*) FILTER(WHERE origin='new')=0
         FROM (SELECT origin, study_day FROM attempts ORDER BY rowid DESC LIMIT 3) WHERE study_day=?1",
        [day.to_string()], |r| r.get::<_, bool>(0),
    )?;
    let latest = states.values().map(|s| s.last).max();
    let mut choices = Vec::with_capacity(bank.len());
    for (index, item) in bank.iter().enumerate() {
        let q = &item.question;
        if category.is_some_and(|name| q.category != name) {
            continue;
        }
        let state = states.remove(&q.id).unwrap_or_default();
        let new = state.knowledge.phase == Phase::New;
        let mastered = state.knowledge.phase == Phase::Mastered;
        if (mode == Mode::New && !new) || (mode == Mode::Review && (new || mastered)) {
            continue;
        }
        let source = source(state.knowledge, day);
        let due = source == Origin::Due;
        let rank = match state.knowledge.phase {
            Phase::New if insert_new => 0,
            Phase::New => 4,
            Phase::Mastered => 5,
            _ if due => 1,
            Phase::Relearning => 2,
            _ => 3,
        };
        // 已在今天练过的题先让出位置。全部练过后按最近最少使用顺序轮转。
        let key = (
            mastered,
            state.today && !due,
            state.today && latest == Some(state.last),
            if state.today && !due { 0 } else { rank },
            if due { state.knowledge.due } else { None },
            state.last,
            index,
        );
        choices.push((key, index, source));
    }
    choices
        .into_iter()
        .min_by_key(|(key, _, _)| *key)
        .map(|(_, index, source)| (index, source))
        .ok_or(StudyError::EmptyQueue)
}
