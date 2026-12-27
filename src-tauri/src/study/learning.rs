use super::{db, Answer, Item, Question, Reason, Study, StudyError};
use chrono::{Days, NaiveDate};
use db::{Origin, Phase};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub question: Question,
    pub phase: Phase,
    pub stage: u8,
    pub due: Option<NaiveDate>,
    pub mastered_at: Option<i64>,
    pub attempts: u32,
    pub correct: u32,
    pub streak: u32,
    pub first_at: Option<i64>,
    pub last_at: Option<i64>,
    pub last_correct: Option<bool>,
    pub incorrect: bool,
    pub reasons: Vec<Reason>,
    pub expression_due: Option<NaiveDate>,
    pub expression_mastered_at: Option<i64>,
}

impl Card {
    fn build(item: &Item, memory: db::Memory) -> Self {
        let k = memory.knowledge;
        Self {
            question: item.question.clone(),
            phase: k.phase,
            stage: k.stage,
            due: k.due,
            mastered_at: k.mastered_at,
            incorrect: k.incorrect,
            attempts: 0,
            correct: 0,
            streak: 0,
            first_at: None,
            last_at: None,
            last_correct: None,
            reasons: Vec::new(),
            expression_due: memory.expression.due,
            expression_mastered_at: memory.expression.mastered_at,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub question_id: String,
    pub revision: u32,
    pub origin: Origin,
    pub answer: Answer,
}

#[derive(Debug, Serialize)]
pub struct Day {
    pub date: NaiveDate,
    pub count: u32,
}

#[derive(Debug, Serialize)]
pub struct Category {
    pub category: String,
    pub total: u32,
    pub learned: u32,
    pub mastered: u32,
}

#[derive(Debug, Serialize)]
pub struct Weak {
    pub knowledge: String,
    pub errors: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub today: NaiveDate,
    pub completed: u32,
    pub new_today: u32,
    pub streak: u32,
    pub attempts: u32,
    pub learned: u32,
    pub first_correct: u32,
    pub due_correct: u32,
    pub due_attempts: u32,
    pub trend: Vec<Day>,
    pub reasons: BTreeMap<Reason, u32>,
    pub weak: Vec<Weak>,
    pub categories: Vec<Category>,
}

#[derive(Debug, Serialize)]
pub struct Learning {
    pub cards: Vec<Card>,
    pub history: Vec<Entry>,
    pub metrics: Metrics,
    pub unavailable: u32,
}

fn cards(conn: &Connection, bank: &[Item]) -> rusqlite::Result<Vec<Card>> {
    let mut stmt = conn.prepare_cached("SELECT * FROM study_cards")?;
    let mut states = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>("question_id")?, db::Memory::read(row)?))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(bank
        .iter()
        .map(|item| Card::build(item, states.remove(&item.question.id).unwrap_or_default()))
        .collect())
}

fn history(
    conn: &Connection,
    bank: &[Item],
    ids: &str,
    offset: u32,
    limit: u32,
) -> Result<Vec<Entry>, StudyError> {
    // 解析只随真正请求的历史页加载。未知旧题保留在库中，由 unavailable 明示条数。
    let mut stmt = conn.prepare_cached(
        "SELECT * FROM attempts WHERE question_id IN (SELECT value FROM json_each(?1))
         ORDER BY rowid DESC LIMIT ?2 OFFSET ?3",
    )?;
    let rows = stmt.query_map((ids, limit.min(100), offset), db::Attempt::read)?;
    rows.map(|row| {
        let a = row?;
        let item = bank
            .iter()
            .find(|item| item.question.id == a.question_id)
            .ok_or(StudyError::InvalidQuestion)?;
        Ok(Entry {
            question_id: a.question_id.clone(),
            revision: a.revision,
            origin: a.origin,
            answer: item.answer(a),
        })
    })
    .collect()
}

fn streak(days: &HashSet<NaiveDate>, today: NaiveDate) -> u32 {
    // 当天未答时仍保留昨天结束的连续天数，未来的记录不提前计入。
    let mut cursor = if days.contains(&today) {
        Some(today)
    } else {
        today.pred_opt()
    };
    let mut count = 0;
    while let Some(day) = cursor.filter(|day| days.contains(day)) {
        count += 1;
        cursor = day.pred_opt();
    }
    count
}

fn summarize(cards: &[Card]) -> (Vec<Weak>, Vec<Category>) {
    let mut errors = BTreeMap::new();
    let mut categories = Vec::<Category>::new();
    for c in cards {
        let name = &c.question.category;
        let learned = u32::from(c.attempts > 0);
        let mastered = u32::from(c.phase == Phase::Mastered);
        if let Some(group) = categories.iter_mut().find(|group| &group.category == name) {
            group.total += 1;
            group.learned += learned;
            group.mastered += mastered;
        } else {
            categories.push(Category {
                category: name.clone(),
                total: 1,
                learned,
                mastered,
            });
        }
        if c.correct < c.attempts {
            *errors.entry(c.question.knowledge.clone()).or_insert(0) += c.attempts - c.correct;
        }
    }
    let mut weak = errors
        .into_iter()
        .map(|(knowledge, errors)| Weak { knowledge, errors })
        .collect::<Vec<_>>();
    weak.sort_by_key(|point| std::cmp::Reverse(point.errors));
    (weak, categories)
}

fn metrics(
    conn: &Connection,
    cards: &mut [Card],
    today: NaiveDate,
) -> Result<(Metrics, u32), StudyError> {
    let indices = cards
        .iter()
        .enumerate()
        .map(|(i, c)| (c.question.id.clone(), i))
        .collect::<HashMap<_, _>>();
    let mut days = HashSet::new();
    let mut recent = HashSet::new();
    let mut reasons: BTreeMap<_, u32> = Reason::ALL.into_iter().map(|r| (r, 0)).collect();
    let mut trend = (0..30)
        .rev()
        .map(|n| {
            let date = today
                .checked_sub_days(Days::new(n))
                .ok_or(StudyError::Clock)?;
            Ok(Day { date, count: 0 })
        })
        .collect::<Result<Vec<_>, StudyError>>()?;
    let (mut attempts, mut learned, mut first_correct, mut new_today) = (0, 0, 0, 0);
    let (mut due_attempts, mut due_correct, mut unavailable) = (0, 0, 0);

    // 一次顺序读取最小事实列，按实际提交顺序统计首次、最近和连续正确。
    // 不为每张题卡重复查询全量历史，也不为长历史加载解析或交卷前快照。
    let mut stmt = conn.prepare_cached(
        "SELECT question_id, study_day, answered_at, correct, origin, reasons FROM attempts ORDER BY rowid",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let Some(&index) = indices.get(&id) else {
            unavailable += 1;
            continue;
        };
        let c = &mut cards[index];
        let day: NaiveDate = row
            .get::<_, String>(1)?
            .parse()
            .map_err(|_| StudyError::Clock)?;
        let at: i64 = row.get(2)?;
        let correct = row.get::<_, bool>(3)?;
        let hit = u32::from(correct);
        let origin: Origin = row.get(4)?;
        let mask: u8 = row.get(5)?;
        if c.attempts == 0 {
            c.first_at = Some(at);
            learned += 1;
            first_correct += hit;
            new_today += u32::from(day == today);
        }
        if origin == Origin::Due {
            due_attempts += 1;
            due_correct += hit;
        }
        attempts += 1;
        c.attempts += 1;
        c.correct += hit;
        c.streak = if correct { c.streak + 1 } else { 0 };
        c.last_at = Some(at);
        c.last_correct = Some(correct);
        c.reasons = Reason::list(mask);
        for reason in &c.reasons {
            *reasons.entry(*reason).or_default() += 1;
        }
        days.insert(day);
        let age = today.signed_duration_since(day).num_days();
        if (0..30).contains(&age) && recent.insert((day, index)) {
            trend[29 - age as usize].count += 1;
        }
    }
    let (weak, categories) = summarize(cards);
    Ok((
        Metrics {
            today,
            completed: trend.last().map_or(0, |d| d.count),
            new_today,
            streak: streak(&days, today),
            attempts,
            learned,
            first_correct,
            due_correct,
            due_attempts,
            trend,
            reasons,
            weak,
            categories,
        },
        unavailable,
    ))
}

impl Study {
    pub fn learning(&self) -> Result<Learning, StudyError> {
        let today = (self.clock)().day;
        let tx = self.conn.unchecked_transaction()?;
        let mut cards = cards(&tx, &self.bank)?;
        let (metrics, unavailable) = metrics(&tx, &mut cards, today)?;
        let history = history(&tx, &self.bank, &self.ids, 0, 100)?;
        tx.commit()?;
        Ok(Learning {
            cards,
            history,
            metrics,
            unavailable,
        })
    }

    pub fn history(&self, offset: u32, limit: u32) -> Result<Vec<Entry>, StudyError> {
        history(&self.conn, &self.bank, &self.ids, offset, limit)
    }
}
