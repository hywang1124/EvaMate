use super::{db, StudyError};
use chrono::{Days, Local, NaiveDate};
use db::{Expression, Knowledge, Memory, Origin, Phase};
use rusqlite::Transaction;
use serde::{Deserialize, Serialize};

const INTERVALS: [u64; 5] = [1, 3, 7, 14, 30];

#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    pub at: i64,
    pub day: NaiveDate,
}

impl Moment {
    pub fn now() -> Self {
        // 一次取时，避免在午夜分别读取时间戳和本地日期。
        let now = Local::now();
        Self {
            at: now.timestamp_millis(),
            day: now.date_naive(),
        }
    }

    fn after(self, days: u64) -> Result<NaiveDate, StudyError> {
        self.day
            .checked_add_days(Days::new(days))
            .ok_or(StudyError::Clock)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Reason {
    Concept = 1,
    Misread = 2,
    Term = 4,
    Guess = 8,
    Expression = 16,
}

impl Reason {
    pub const ALL: [Self; 5] = [
        Self::Concept,
        Self::Misread,
        Self::Term,
        Self::Guess,
        Self::Expression,
    ];

    pub fn list(mask: u8) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|reason| reason.in_mask(mask))
            .collect()
    }

    pub fn mask(values: &[Self]) -> u8 {
        values.iter().fold(0, |result, value| result | *value as u8)
    }

    pub fn in_mask(self, mask: u8) -> bool {
        self as u8 & mask != 0
    }
}

fn technical(prior: Knowledge, a: &db::Attempt) -> Result<Knowledge, StudyError> {
    let today = Moment {
        at: a.answered_at,
        day: a.day,
    };
    let mut next = Knowledge {
        pinned: false,
        ..prior
    };
    let due = a.origin == Origin::Due;
    if due {
        next.reviewed_at = Some(a.answered_at);
    }
    if !a.correct || Reason::Concept.in_mask(a.reasons) || Reason::Guess.in_mask(a.reasons) {
        next.incorrect |= !a.correct;
        next.phase = Phase::Relearning;
        next.stage = 0;
        next.mastered_at = None;
        next.due = Some(today.after(1)?);
    } else if Reason::Misread.in_mask(a.reasons) || Reason::Term.in_mask(a.reasons) {
        // 理解不稳，技术阶段不升级，次日再看。已手动掌握的题重新进入学习。
        if matches!(next.phase, Phase::New | Phase::Mastered) {
            next.phase = Phase::Learning;
            next.stage = 0;
        }
        next.due = Some(today.after(1)?);
        next.mastered_at = None;
    } else if next.phase == Phase::New {
        next.phase = Phase::Learning;
        next.due = Some(today.after(1)?);
    } else if due {
        next.incorrect = false;
        next.stage = next.stage.saturating_add(1);
        if let Some(days) = INTERVALS.get(next.stage as usize) {
            next.phase = Phase::Reviewing;
            next.due = Some(today.after(*days)?);
        } else {
            next.phase = Phase::Mastered;
            next.due = None;
            next.mastered_at = Some(today.at);
        }
    }
    Ok(next)
}

pub(super) fn submit(tx: &Transaction<'_>, mut a: db::Attempt) -> Result<Origin, StudyError> {
    if let Some(saved) = db::attempt(tx, &a.session_id)? {
        if saved.question_id != a.question_id || saved.revision != a.revision {
            return Err(StudyError::StaleSession);
        }
        return Ok(saved.origin);
    }
    let prior = Memory::get(tx, &a.question_id)?;
    if a.origin == Origin::Due {
        // 会话可能跨日，或在另一窗口已手动掌握。同一题同一本地日最多结算一次到期样本。
        let counted: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM attempts
                WHERE origin='due' AND question_id=?1 AND study_day=?2)",
            (&a.question_id, a.day.to_string()),
            |r| r.get(0),
        )?;
        if counted || prior.knowledge.due.is_none_or(|due| due > a.day) {
            a.origin = Origin::Practice;
        }
    }
    let next = Memory {
        knowledge: technical(prior.knowledge, &a)?,
        expression: Expression {
            pinned: false,
            ..prior.expression
        },
    };
    db::record(tx, &a, prior, next)?;
    Ok(a.origin)
}

fn expression(previous: Expression, mastered: bool, now: Moment) -> Result<Expression, StudyError> {
    let (due, mastered_at) = if mastered {
        (None, Some(previous.mastered_at.unwrap_or(now.at)))
    } else {
        (Some(previous.due.unwrap_or(now.after(1)?)), None)
    };
    Ok(Expression {
        due,
        mastered_at,
        pinned: true,
    })
}

pub(super) fn diagnose(
    tx: &Transaction<'_>,
    session: &str,
    mask: u8,
    now: Moment,
) -> Result<(), StudyError> {
    let mut a = db::attempt(tx, session)?.ok_or(StudyError::StaleSession)?;
    if !a.correct && Reason::Guess.in_mask(mask) {
        return Err(StudyError::InvalidGuess);
    }
    if a.reasons == mask {
        return Ok(());
    }
    let change = a.reasons ^ mask;
    let flagged = Reason::Expression.in_mask(mask);
    db::save_reasons(tx, session, mask, flagged)?;
    // 历史更正会改变统计，但不重算其后的学习决策。
    if db::latest_session(tx, &a.question_id)?.as_deref() != Some(session) {
        return Ok(());
    }
    let current = Memory::get(tx, &a.question_id)?;
    let mut next = current;
    let prior = db::previous(tx, session)?;
    if !current.knowledge.pinned && change & !(Reason::Expression as u8) != 0 {
        // 从交卷前状态重新计算。v3 及以前没有交卷前快照，只保留历史修改。
        if let Some(before) = prior {
            a.reasons = mask;
            next.knowledge = technical(before.knowledge, &a)?;
        }
    }
    if !current.expression.pinned && Reason::Expression.in_mask(change) {
        next.expression = if flagged {
            expression(current.expression, false, now)?
        } else {
            prior.map(|m| m.expression).unwrap_or_default()
        };
        next.expression.pinned = false;
    }
    if next != current {
        next.save(tx, &a.question_id, session, now.at, "diagnose")?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) enum Decision {
    Knowledge(bool),
    Expression(bool),
    Both,
}

pub(super) fn decide(
    tx: &Transaction<'_>,
    question: &str,
    session: &str,
    decision: Decision,
    now: Moment,
) -> Result<(), StudyError> {
    let current = Memory::get(tx, question)?;
    let mut next = current;
    let kind = match decision {
        Decision::Knowledge(_) => "knowledge",
        Decision::Expression(_) => "expression",
        Decision::Both => "master",
    };
    match decision {
        Decision::Knowledge(true) | Decision::Both => {
            let k = &mut next.knowledge;
            k.phase = Phase::Mastered;
            k.due = None;
            k.incorrect = false;
            k.mastered_at.get_or_insert(now.at);
            k.pinned = true;
            // 旧面板的「掌握」同时解除已有表达待练，不为从未标记的题虚构表达掌握。
            if matches!(decision, Decision::Both) && next.expression.due.is_some() {
                next.expression = expression(next.expression, true, now)?;
            }
        }
        Decision::Knowledge(false) => {
            let k = &mut next.knowledge;
            if !(k.pinned && k.phase == Phase::Relearning) {
                k.phase = Phase::Relearning;
                k.stage = 0;
                k.due = Some(now.after(1)?);
                k.mastered_at = None;
                k.pinned = true;
            }
        }
        Decision::Expression(mastered) => {
            next.expression = expression(current.expression, mastered, now)?;
        }
    }
    if next != current {
        next.save(tx, question, session, now.at, kind)?;
    }
    Ok(())
}
