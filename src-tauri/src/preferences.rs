use crate::study::{Mode, Study};
use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

const PREFS: &str = "learning-preferences";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reminder {
    pub enabled: bool,
    pub start: String,
    pub end: String,
    pub quiet_start: String,
    pub quiet_end: String,
    pub interval: u16,
    pub limit: u8,
    pub paused: bool,
    pub skip_date: Option<NaiveDate>,
}

impl Default for Reminder {
    fn default() -> Self {
        Self {
            enabled: false,
            start: "09:00".into(),
            end: "21:00".into(),
            quiet_start: "12:00".into(),
            quiet_end: "13:00".into(),
            interval: 10,
            limit: 2,
            paused: false,
            skip_date: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub goal: u8,
    pub mode: Mode,
    pub furigana: bool,
    pub exam_name: String,
    pub exam_date: Option<NaiveDate>,
    pub show_countdown: bool,
    pub voice_enabled: bool,
    pub voice: String,
    pub rate: i8,
    pub reminder: Reminder,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            goal: 5,
            mode: Mode::Mixed,
            furigana: false,
            exam_name: "基本情報技術者試験（FE）".into(),
            exam_date: None,
            show_countdown: true,
            voice_enabled: false,
            voice: String::new(),
            rate: 0,
            reminder: Reminder::default(),
        }
    }
}

impl Preferences {
    pub fn load(study: &Study) -> Result<Self, String> {
        match study.kv(PREFS).map_err(|e| e.to_string())? {
            None => Ok(Self::default()),
            Some(json) => {
                let prefs: Self =
                    serde_json::from_str(&json).map_err(|_| "学习偏好格式有误，原记录已保留。")?;
                prefs.validate()?;
                Ok(prefs)
            }
        }
    }

    fn validate(&self) -> Result<(), String> {
        let r = &self.reminder;
        if !(1..=50).contains(&self.goal) {
            return Err("每日目标应为 1 至 50 道。".into());
        }
        if self.exam_name.trim().is_empty()
            || self.exam_name.chars().count() > 60
            || self.exam_name.chars().any(char::is_control)
            || self
                .exam_date
                .is_some_and(|date| !(1..=9999).contains(&date.year()))
        {
            return Err("请检查考试名称与日期。".into());
        }
        if !(-5..=5).contains(&self.rate) || self.voice.chars().count() > 160 {
            return Err("请检查本地语音与语速。".into());
        }
        if !(5..=360).contains(&r.interval)
            || !(1..=10).contains(&r.limit)
            || [&r.start, &r.end, &r.quiet_start, &r.quiet_end]
                .iter()
                .any(|v| v.len() != 5 || NaiveTime::parse_from_str(v, "%H:%M").is_err())
        {
            return Err("请检查提醒时段、间隔与每日上限。".into());
        }
        Ok(())
    }

    pub fn save(&self, study: &mut Study) -> Result<(), String> {
        self.validate()?;
        let encoded = serde_json::to_string(self).map_err(|e| e.to_string())?;
        study.set_kv(PREFS, &encoded).map_err(|e| e.to_string())
    }

    pub fn days(&self, today: NaiveDate) -> Option<i64> {
        self.exam_date
            .map(|date| date.signed_duration_since(today).num_days())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn calendar_days_are_independent_of_time_of_day() {
        let mut prefs = Preferences::default();
        let feb = NaiveDate::from_ymd_opt(2028, 2, 28).unwrap();
        assert_eq!(prefs.days(feb), None);
        prefs.exam_date = Some("2028-03-01".parse().unwrap());
        assert_eq!(prefs.days(feb), Some(2));
        assert_eq!(prefs.days(feb.succ_opt().unwrap()), Some(1));
        assert_eq!(prefs.days("2028-03-01".parse().unwrap()), Some(0));
        assert_eq!(prefs.days("2028-03-02".parse().unwrap()), Some(-1));
        prefs.exam_date = Some("2029-01-01".parse().unwrap());
        assert_eq!(prefs.days("2028-12-31".parse().unwrap()), Some(1));
        prefs.exam_date = None;
        assert_eq!(prefs.days(feb), None);
    }

    #[test]
    fn rejects_invalid_edits_without_losing_saved_settings_or_history() {
        let mut study = Study::open(Path::new(":memory:")).unwrap();
        let mut p = Preferences::load(&study).unwrap();
        assert_eq!(p.goal, 5);
        assert!(!p.voice_enabled && !p.reminder.enabled);
        p.goal = 12;
        p.reminder.enabled = true;
        p.exam_name = "模擬試験".into();
        p.mode = Mode::Review;
        p.save(&mut study).unwrap();
        let valid = p.clone();
        p.goal = 0;
        assert!(p.save(&mut study).is_err());
        p = valid.clone();
        p.reminder.quiet_end = "24:00".into();
        assert!(p.save(&mut study).is_err());
        p = valid.clone();
        p.rate = 9;
        assert!(p.save(&mut study).is_err());
        p = valid.clone();
        p.exam_name = " ".into();
        assert!(p.save(&mut study).is_err());
        assert_eq!(Preferences::load(&study).unwrap(), valid);
        assert!(study.snapshot().unwrap().records.is_empty());
    }
}
