use super::{db, Item, StudyError};
use chrono::NaiveDate;
use db::{Origin, Phase};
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
    let state = db::Memory::get(conn, question)?.knowledge;
    Ok(match state.phase {
        Phase::New => Origin::New,
        _ if state.due.is_some_and(|due| due <= day) => Origin::Due,
        Phase::Relearning => Origin::Relearn,
        _ => Origin::Practice,
    })
}

#[derive(Default)]
struct Candidate {
    phase: Phase,
    due: Option<NaiveDate>,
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
                    phase: k.phase,
                    due: k.due,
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
        let new = state.phase == Phase::New;
        let mastered = state.phase == Phase::Mastered;
        if (mode == Mode::New && !new) || (mode == Mode::Review && (new || mastered)) {
            continue;
        }
        let due = state.due.is_some_and(|d| d <= day);
        let (rank, source) = match state.phase {
            Phase::New if insert_new => (0, Origin::New),
            Phase::New => (4, Origin::New),
            Phase::Mastered => (5, Origin::Practice),
            _ if due => (1, Origin::Due),
            Phase::Relearning => (2, Origin::Relearn),
            _ => (3, Origin::Practice),
        };
        // 已在今天练过的题先让出位置。全部练过后按最近最少使用顺序轮转。
        let key = (
            mastered,
            state.today && !due,
            state.today && latest == Some(state.last),
            if state.today && !due { 0 } else { rank },
            if due { state.due } else { None },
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
