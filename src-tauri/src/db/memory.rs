use chrono::NaiveDate;
use rusqlite::{
    params, types::FromSql, types::FromSqlError, types::FromSqlResult, types::ValueRef, Connection,
    OptionalExtension, Row, Transaction,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    New,
    Learning,
    Reviewing,
    Relearning,
    Mastered,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    New,
    Due,
    Relearn,
    Practice,
}

// 只接受已知枚举，损坏的历史不能默默退回默认状态。
impl FromSql for Origin {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "new" => Ok(Self::New),
            "due" => Ok(Self::Due),
            "relearn" => Ok(Self::Relearn),
            "practice" => Ok(Self::Practice),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

impl Origin {
    pub fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Due => "due",
            Self::Relearn => "relearn",
            Self::Practice => "practice",
        }
    }
}

impl FromSql for Phase {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "learning" => Ok(Self::Learning),
            "reviewing" => Ok(Self::Reviewing),
            "relearning" => Ok(Self::Relearning),
            "mastered" => Ok(Self::Mastered),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

impl Phase {
    fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Learning => "learning",
            Self::Reviewing => "reviewing",
            Self::Relearning => "relearning",
            Self::Mastered => "mastered",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Knowledge {
    pub phase: Phase,
    pub stage: u8,
    pub due: Option<NaiveDate>,
    pub mastered_at: Option<i64>,
    pub reviewed_at: Option<i64>,
    pub incorrect: bool,
    // 之后的手动决定优于当次自评，下一次作答才开启新的自评窗口。
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Expression {
    pub due: Option<NaiveDate>,
    pub mastered_at: Option<i64>,
    pub pinned: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Memory {
    pub knowledge: Knowledge,
    pub expression: Expression,
}

fn date(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<NaiveDate>> {
    row.get::<_, Option<String>>(column)?
        .map(|s| s.parse().map_err(|_| rusqlite::Error::InvalidQuery))
        .transpose()
}

impl Memory {
    pub fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            knowledge: Knowledge {
                phase: row.get("phase")?,
                stage: row.get("stage")?,
                due: date(row, "due")?,
                mastered_at: row.get("mastered_at")?,
                reviewed_at: row.get("reviewed_at")?,
                incorrect: row.get("incorrect")?,
                pinned: row.get("knowledge_pinned")?,
            },
            expression: Expression {
                due: date(row, "expression_due")?,
                mastered_at: row.get("expression_mastered_at")?,
                pinned: row.get("expression_pinned")?,
            },
        })
    }

    pub fn get(conn: &Connection, question: &str) -> rusqlite::Result<Self> {
        Ok(conn
            .query_row(
                "SELECT * FROM study_cards WHERE question_id = ?1",
                [question],
                Self::read,
            )
            .optional()?
            .unwrap_or_default())
    }

    /// 卡片、阶段履历与旧面板的待复习投影始终处于同一事务。
    pub fn save(
        self,
        tx: &Transaction<'_>,
        question: &str,
        session: &str,
        now: i64,
        kind: &str,
    ) -> rusqlite::Result<()> {
        let k = self.knowledge;
        let e = self.expression;
        let due = k.due.map(|day| day.to_string());
        let expression_due = e.due.map(|day| day.to_string());
        tx.execute(
            "INSERT INTO study_cards (question_id, phase, stage, due, mastered_at, reviewed_at,
                incorrect, expression_due, expression_mastered_at, knowledge_pinned, expression_pinned)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(question_id) DO UPDATE SET
                phase=excluded.phase, stage=excluded.stage, due=excluded.due,
                mastered_at=excluded.mastered_at, reviewed_at=excluded.reviewed_at,
                incorrect=excluded.incorrect, expression_due=excluded.expression_due,
                expression_mastered_at=excluded.expression_mastered_at,
                knowledge_pinned=excluded.knowledge_pinned, expression_pinned=excluded.expression_pinned",
            params![question, k.phase.key(), k.stage, due, k.mastered_at, k.reviewed_at, k.incorrect,
                    expression_due, e.mastered_at, k.pinned, e.pinned],
        )?;
        tx.execute(
            "INSERT INTO study_events(question_id, session_id, occurred_at, kind, phase, stage, due,
                 mastered_at, expression_due, expression_mastered_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![question, session, now, kind, k.phase.key(), k.stage, due, k.mastered_at,
                    expression_due, e.mastered_at],
        )?;
        if k.incorrect || e.due.is_some() || k.mastered_at.is_some() {
            let mastered = k.mastered_at.filter(|_| !k.incorrect && e.due.is_none());
            tx.execute(
                "INSERT INTO reviews(question_id, incorrect, expression, mastered_at)
                 VALUES (?1,?2,?3,?4)
                 ON CONFLICT(question_id) DO UPDATE SET incorrect=excluded.incorrect,
                 expression=excluded.expression, mastered_at=excluded.mastered_at",
                params![question, k.incorrect, e.due.is_some(), mastered],
            )?;
        } else {
            // 旧表没有「仅按计划复习」这一状态。移除其待办投影，完整履历仍在。
            tx.execute("DELETE FROM reviews WHERE question_id=?1", [question])?;
        }
        Ok(())
    }
}
