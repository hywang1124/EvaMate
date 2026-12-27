use super::*;
use crate::study::Action;
use chrono::TimeDelta;
use std::path::Path;
use tempfile::tempdir;

fn at(t: &str) -> Sample {
    DateTime::parse_from_rfc3339(t).unwrap()
}

fn enabled() -> Reminder {
    Reminder {
        enabled: true,
        interval: 5,
        limit: 10,
        start: "00:00".into(),
        end: "00:00".into(),
        quiet_start: "00:00".into(),
        quiet_end: "00:00".into(),
        ..Reminder::default()
    }
}

struct Fixture {
    time: Sample,
    config: Reminder,
    clock: Scheduler,
    study: Study,
    ctx: Context,
}

impl Fixture {
    fn new() -> Self {
        Self {
            time: at("2026-12-27T14:30:00+09:00"),
            config: enabled(),
            clock: Scheduler::default(),
            study: Study::open(Path::new(":memory:")).unwrap(),
            ctx: Context {
                visible: true,
                sleeping: false,
                panel_open: false,
                hub_open: false,
                goal: 5,
                mode: Mode::Mixed,
            },
        }
    }

    fn poll(&mut self) -> bool {
        self.clock
            .tick(&mut self.study, &self.config, self.ctx, self.time)
            .unwrap();
        self.clock.is_pending()
    }

    fn advance(&mut self, seconds: i64) -> bool {
        let mut left = seconds;
        while left > 0 {
            let n = left.min(15);
            self.time += TimeDelta::seconds(n);
            self.poll();
            left -= n;
        }
        self.clock.is_pending()
    }

    fn respond(&mut self, response: Response) {
        self.clock
            .respond_at(&mut self.study, &self.config, response, self.time)
            .unwrap();
        assert!(!self.clock.is_pending());
    }

    fn budget(&self) -> Budget {
        Ledger::read(&self.study)
            .unwrap()
            .get(self.time.date_naive())
    }
}

#[test]
fn failed_ignore_keeps_the_current_invitation_retryable() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("retry.sqlite3");
    let mut f = Fixture::new();
    f.study = Study::open(&path).unwrap();
    assert!(!f.poll());
    assert!(f.advance(300));
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER refuse BEFORE UPDATE ON local_values
         BEGIN SELECT RAISE(ABORT, 'test'); END;",
    )
    .unwrap();
    assert!(f
        .clock
        .respond_at(&mut f.study, &f.config, Response::Ignore, f.time)
        .is_err());
    assert!(f.clock.accepts_at(&f.config, f.time));
    assert_eq!(f.budget().ignored, 0);
    db.execute_batch("DROP TRIGGER refuse").unwrap();
    f.respond(Response::Ignore);
    assert_eq!(
        f.budget(),
        Budget {
            shown: 1,
            ignored: 1
        }
    );
}

#[test]
fn disabled_is_silent_and_an_invalid_ledger_never_overwrites_saved_data() {
    let mut f = Fixture::new();
    f.config = Reminder::default();
    f.study.set_kv(PROGRESS, "invalid").unwrap();
    assert!(!f.poll());
    assert!(!f.advance(600));
    assert!(f.clock.ledger.is_none());
    f.config = enabled();
    assert!(f
        .clock
        .tick(&mut f.study, &f.config, f.ctx, f.time)
        .is_err());
    assert!(!f.clock.is_pending());
    assert_eq!(f.study.kv(PROGRESS).unwrap().as_deref(), Some("invalid"));
}

#[test]
fn intervals_are_half_open_and_both_activity_and_quiet_ranges_can_wrap_midnight() {
    let mut r = Reminder {
        enabled: true,
        start: "21:00".into(),
        end: "06:00".into(),
        quiet_start: "23:30".into(),
        quiet_end: "01:15".into(),
        ..Reminder::default()
    };
    let time = |hour: &str| at(&format!("2026-12-27T{hour}:00+09:00"));
    for (hour, expected) in [
        ("20:59", false),
        ("21:00", true),
        ("23:29", true),
        ("23:30", false),
        ("00:12", false),
        ("01:15", true),
        ("05:59", true),
        ("06:00", false),
    ] {
        assert_eq!(allowed(&r, time(hour)), expected, "{hour}");
    }
    r.start = "00:00".into();
    r.end = "00:00".into();
    r.quiet_start = r.quiet_end.clone();
    assert!(allowed(&r, time("00:01")));
    r.quiet_end = "invalid".into();
    assert!(!allowed(&r, time("00:01")));
}

#[test]
fn new_configuration_waits_one_full_interval_and_cancels_existing_invitations() {
    let mut f = Fixture::new();
    assert!(!f.poll());
    assert!(!f.advance(299));
    assert!(f.advance(1));
    assert_eq!(f.budget().shown, 1);
    f.config.enabled = false;
    assert!(!f.poll());
    assert!(!f.advance(1200));
    f.config.enabled = true;
    f.config.paused = true;
    assert!(!f.poll());
    assert!(!f.advance(600));
    f.config.paused = false;
    assert!(!f.poll());
    assert!(!f.advance(285));
    assert!(f.advance(15));
    f.config.skip_date = Some(f.time.date_naive());
    assert!(!f.poll());
    assert!(!f.advance(600));
    assert_eq!(
        f.budget(),
        Budget {
            shown: 2,
            ignored: 0
        }
    );
    f.time = at("2026-12-28T07:30:00+09:00");
    assert!(!f.poll());
    assert!(f.advance(300));
    assert_eq!(
        f.budget(),
        Budget {
            shown: 1,
            ignored: 0
        }
    );
}

#[test]
fn sleeping_hidden_and_learning_windows_suppress_and_withdraw_without_an_ignore() {
    let mut f = Fixture::new();
    let idle = f.ctx;
    for state in [
        Context {
            visible: false,
            ..idle
        },
        Context {
            sleeping: true,
            ..idle
        },
        Context {
            panel_open: true,
            ..idle
        },
        Context {
            hub_open: true,
            ..idle
        },
    ] {
        assert!(!f.poll());
        assert!(f.advance(300));
        let shown = f.budget().shown;
        f.ctx = state;
        assert!(!f.poll());
        assert!(!f.advance(600));
        assert_eq!(f.budget(), Budget { shown, ignored: 0 });
        f.ctx = idle;
    }
}

#[test]
fn incomplete_session_and_completed_goal_do_not_trigger_even_after_panel_close() {
    let mut f = Fixture::new();
    f.study.freeze_at(f.time);
    let session = f.study.act(Action::Begin).unwrap().session.unwrap();
    assert!(!f.poll());
    assert!(!f.advance(300));
    f.study
        .act(Action::Submit {
            session_id: session.session_id,
            option_id: "gt".into(),
        })
        .unwrap();
    f.ctx.goal = 1;
    assert!(!f.advance(300));
    assert_eq!(f.budget().shown, 0);
    f.ctx.goal = 2;
    assert!(f.advance(300));
    f.respond(Response::Start);
    assert_eq!(
        f.budget(),
        Budget {
            shown: 1,
            ignored: 0
        }
    );
}

#[test]
fn empty_review_mode_and_stale_invites_cannot_offer_an_unavailable_session() {
    let mut f = Fixture::new();
    f.ctx.mode = Mode::Review;
    assert!(!f.poll());
    assert!(!f.advance(300));
    assert_eq!(f.budget().shown, 0);
    assert!(f.study.quiz_snapshot().unwrap().session.is_none());
    f.ctx.mode = Mode::New;
    assert!(f.advance(300));
    assert!(f.clock.accepts_at(&f.config, f.time));
    assert!(!f
        .clock
        .accepts_at(&f.config, f.time + TimeDelta::seconds(LIFETIME)));
    assert!(!f
        .clock
        .accepts_at(&f.config, f.time - TimeDelta::seconds(1)));
    assert!(!f.clock.accepts_at(
        &f.config,
        f.time.with_timezone(&FixedOffset::west_opt(3600).unwrap())
    ));
    f.config.paused = true;
    assert!(!f.clock.accepts_at(&f.config, f.time));
    assert!(!f.poll());
}

#[test]
fn ignored_and_expired_invitations_back_off_and_replayed_responses_are_harmless() {
    let mut f = Fixture::new();
    assert!(!f.poll());
    assert!(f.advance(300));
    f.respond(Response::Ignore);
    f.respond(Response::Ignore);
    assert_eq!(f.budget().ignored, 1);
    assert!(f.advance(300));
    assert!(f.advance(30));
    assert!(!f.advance(15));
    assert_eq!(
        f.budget(),
        Budget {
            shown: 2,
            ignored: 2
        }
    );
    assert!(!f.advance(585));
    assert!(f.advance(15));
    f.respond(Response::Ignore);
    assert!(!f.advance(1185));
    assert!(f.advance(15));
    f.respond(Response::Later);
    assert_eq!(f.budget().ignored, 0);
    assert!(f.advance(300));
    f.respond(Response::Cancel);
    assert_eq!(
        f.budget(),
        Budget {
            shown: 5,
            ignored: 0
        }
    );
    assert!(f.advance(300));
    f.respond(Response::Ignore);
    assert!(f.advance(300));
    f.respond(Response::Start);
    assert_eq!(f.budget().ignored, 0);
}

#[test]
fn later_is_limited_to_fifteen_minutes_and_quiet_hours_interrupt_a_visible_prompt() {
    let mut f = Fixture::new();
    f.config.interval = 30;
    f.config.quiet_start = "15:15".into();
    f.config.quiet_end = "15:30".into();
    f.time = at("2026-12-27T14:29:45+09:00");
    assert!(!f.poll());
    assert!(f.advance(1800));
    f.respond(Response::Later);
    assert!(!f.advance(885));
    assert!(f.advance(15));
    assert!(!f.advance(15));
    assert_eq!(f.budget().ignored, 0);
    assert_eq!(f.budget().shown, 2);
}

#[test]
fn restarting_preserves_daily_caps_and_backoff_even_after_local_date_rolls_back() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("reminders.sqlite3");
    let mut f = Fixture::new();
    f.study = Study::open(&path).unwrap();
    f.config.limit = 3;
    assert!(!f.poll());
    for _ in 0..2 {
        assert!(f.advance(300));
        f.respond(Response::Ignore);
    }
    drop(f.study);
    f.study = Study::open(&path).unwrap();
    f.clock = Scheduler::default();
    assert!(!f.poll());
    assert!(!f.advance(585));
    assert!(f.advance(15));
    f.respond(Response::Start);
    assert!(!f.advance(900));
    assert_eq!(f.budget().shown, 3);
    f.time = at("2026-12-28T12:00:00+09:00");
    assert!(!f.poll());
    assert!(f.advance(300));
    f.respond(Response::Cancel);
    f.time = at("2026-12-27T18:00:00+09:00");
    assert!(!f.poll());
    assert!(!f.advance(600));
    assert_eq!(f.budget().shown, 3);
}

#[test]
fn suspend_clock_skew_and_zone_changes_reset_deadlines_without_bursts() {
    let mut f = Fixture::new();
    assert!(!f.poll());
    assert!(!f.advance(285));
    f.time += TimeDelta::hours(3);
    assert!(!f.poll());
    assert!(!f.advance(285));
    assert!(f.advance(15));
    f.time += TimeDelta::hours(1);
    assert!(!f.poll());
    assert_eq!(f.budget().ignored, 0);
    assert!(!f.advance(285));
    f.time = f
        .time
        .with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap());
    assert!(!f.poll());
    assert!(!f.advance(285));
    f.time -= TimeDelta::minutes(45);
    assert!(!f.poll());
    assert!(!f.advance(285));
    assert!(f.advance(15));
    assert_eq!(f.budget().shown, 2);
}
