//! 本地弱提醒。调度只依赖本机时钟、EvaMate 状态和本地学习记录。
use crate::{
    preferences::Reminder,
    study::{Mode, Study},
};
use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod driver;
pub use driver::start;
#[cfg(test)]
mod tests;

const PROGRESS: &str = "reminder-progress";
const TICK_SECONDS: u64 = 15;
const LIFETIME: i64 = 45;
type Sample = DateTime<FixedOffset>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Response {
    Start,
    Later,
    Ignore,
    Cancel,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
struct Budget {
    shown: u8,
    ignored: u8,
}

// 最近访问的本地日期分别计数。系统时间回拨或切换时区后不能重新领取当天的次数。
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Ledger(VecDeque<(NaiveDate, Budget)>);

impl Ledger {
    fn read(study: &Study) -> Result<Self, String> {
        match study.kv(PROGRESS).map_err(|e| e.to_string())? {
            None => Ok(Self::default()),
            Some(value) => serde_json::from_str(&value)
                .map_err(|_| "提醒次数记录异常，已暂停发送并保留原记录。".into()),
        }
    }

    fn get(&self, date: NaiveDate) -> Budget {
        self.0
            .iter()
            .find(|(d, _)| *d == date)
            .map(|(_, b)| b.clone())
            .unwrap_or_default()
    }

    fn save(&mut self, study: &mut Study, date: NaiveDate, budget: Budget) -> Result<(), String> {
        let mut next = self.clone();
        next.0.retain(|(d, _)| *d != date);
        next.0.push_front((date, budget));
        next.0.truncate(32);
        let value = serde_json::to_string(&next).map_err(|e| e.to_string())?;
        study.set_kv(PROGRESS, &value).map_err(|e| e.to_string())?;
        *self = next;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct Context {
    visible: bool,
    sleeping: bool,
    panel_open: bool,
    hub_open: bool,
    goal: u8,
    mode: Mode,
}

#[derive(Clone, Default)]
pub struct Scheduler {
    config: Option<Reminder>,
    ledger: Option<Ledger>,
    last: Option<Sample>,
    next: i64,
    expires: Option<i64>,
}

fn now() -> Sample {
    Local::now().fixed_offset()
}

fn within(time: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start < end {
        start <= time && time < end
    } else {
        start <= time || time < end
    }
}

fn allowed(r: &Reminder, t: Sample) -> bool {
    if !r.enabled || r.paused || r.skip_date == Some(t.date_naive()) {
        return false;
    }
    let parse = |v: &str| NaiveTime::parse_from_str(v, "%H:%M");
    let (Ok(start), Ok(end), Ok(quiet), Ok(resume)) = (
        parse(&r.start),
        parse(&r.end),
        parse(&r.quiet_start),
        parse(&r.quiet_end),
    ) else {
        return false;
    };
    // 活动起止同值为全天，免打扰起止同值为关闭该时段。
    within(t.time(), start, end) && (quiet == resume || !within(t.time(), quiet, resume))
}

fn delay(r: &Reminder, ignored: u8) -> i64 {
    let factor = match ignored {
        0 | 1 => 1,
        2 => 2,
        _ => 4,
    };
    i64::from(r.interval) * 60 * factor
}

impl Scheduler {
    pub fn is_pending(&self) -> bool {
        self.expires.is_some()
    }

    /// 展示前与用户点击时即时校验，避免在休眠恢复后的首次轮询前接受旧邀请。
    pub fn accepts(&self, r: &Reminder) -> bool {
        self.accepts_at(r, now())
    }

    fn accepts_at(&self, r: &Reminder, t: Sample) -> bool {
        self.config.as_ref() == Some(r)
            && self.expires.is_some_and(|expiry| t.timestamp() < expiry)
            && self.last.is_some_and(|last| {
                last.offset() == t.offset() && last.date_naive() == t.date_naive() && last <= t
            })
            && allowed(r, t)
    }

    pub fn configure(&mut self, study: &Study, r: &Reminder) -> Result<(), String> {
        self.configure_at(study, r, now())
    }

    fn configure_at(&mut self, study: &Study, r: &Reminder, t: Sample) -> Result<(), String> {
        if self.config.as_ref() == Some(r) {
            return Ok(());
        }
        self.expires = None;
        if r.enabled && self.ledger.is_none() {
            self.ledger = Some(Ledger::read(study)?);
        }
        self.config = Some(r.clone());
        self.postpone(r, t);
        Ok(())
    }

    fn postpone(&mut self, r: &Reminder, t: Sample) {
        self.expires = None;
        let ignored = self
            .ledger
            .as_ref()
            .map_or(0, |l| l.get(t.date_naive()).ignored);
        self.next = t.timestamp() + delay(r, ignored);
    }

    pub fn respond(
        &mut self,
        study: &mut Study,
        r: &Reminder,
        action: Response,
    ) -> Result<(), String> {
        self.respond_at(study, r, action, now())
    }

    fn respond_at(
        &mut self,
        study: &mut Study,
        r: &Reminder,
        action: Response,
        t: Sample,
    ) -> Result<(), String> {
        if !self.is_pending() {
            return Ok(());
        }
        if action == Response::Cancel
            || self
                .last
                .is_some_and(|last| last.date_naive() != t.date_naive())
        {
            self.postpone(r, t);
            return Ok(());
        }
        let Some(ledger) = self.ledger.as_mut() else {
            self.postpone(r, t);
            return Ok(());
        };
        let mut budget = ledger.get(t.date_naive());
        let previous = budget.ignored;
        budget.ignored = match action {
            Response::Ignore => budget.ignored.saturating_add(1).min(3),
            _ => 0,
        };
        // 持久化失败时保留原邀请和到期时间，用户可以在有效期内重试。
        if budget.ignored != previous {
            ledger.save(study, t.date_naive(), budget.clone())?;
        }
        self.expires = None;
        self.next = t.timestamp()
            + if action == Response::Later {
                i64::from(r.interval.min(15)) * 60
            } else {
                delay(r, budget.ignored)
            };
        Ok(())
    }

    fn tick(
        &mut self,
        study: &mut Study,
        r: &Reminder,
        ctx: Context,
        t: Sample,
    ) -> Result<(), String> {
        let jumped = self.last.replace(t).is_some_and(|last| {
            let elapsed = t.timestamp() - last.timestamp();
            !(0..=60).contains(&elapsed)
                || t.offset() != last.offset()
                || t.date_naive() != last.date_naive()
        });
        self.configure_at(study, r, t)?;
        // 休眠恢复、跨日或时钟跳变都从现在重新计时，不补发之前的邀请。
        if jumped {
            self.postpone(r, t);
            return Ok(());
        }
        if !r.enabled || (!self.is_pending() && t.timestamp() < self.next) {
            return Ok(());
        }
        if !allowed(r, t) {
            if self.is_pending() {
                self.postpone(r, t);
            }
            return Ok(());
        }
        let budget = self
            .ledger
            .as_ref()
            .map(|l| l.get(t.date_naive()))
            .unwrap_or_default();
        if !self.is_pending() && budget.shown >= r.limit {
            return Ok(());
        }
        // 只有真正到达可发时段、尚有次数且本应用空闲时才查询学习库。
        if !ctx.visible
            || ctx.sleeping
            || ctx.panel_open
            || ctx.hub_open
            || study.has_unanswered().map_err(|e| e.to_string())?
            || study
                .completed_on(t.date_naive())
                .map_err(|e| e.to_string())?
                >= u32::from(ctx.goal)
            || !study.has_candidate(ctx.mode).map_err(|e| e.to_string())?
        {
            self.postpone(r, t);
            return Ok(());
        }
        if let Some(expiry) = self.expires {
            if t.timestamp() >= expiry {
                self.respond_at(study, r, Response::Ignore, t)?;
            }
            return Ok(());
        }
        let Some(ledger) = self.ledger.as_mut() else {
            return Ok(());
        };
        // 先持久化再展示，异常退出和快速重启都不能使当日上限失效。
        ledger.save(
            study,
            t.date_naive(),
            Budget {
                shown: budget.shown.saturating_add(1),
                ..budget
            },
        )?;
        self.expires = Some(t.timestamp() + LIFETIME);
        Ok(())
    }
}
