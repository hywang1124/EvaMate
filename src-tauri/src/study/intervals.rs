use super::*;
use chrono::{DateTime, NaiveDate};
use db::Phase;
use serde_json::{json, to_value};
use tempfile::tempdir;

fn date(day: &str) -> NaiveDate {
    day.parse().unwrap()
}

fn freeze(app: &mut Study, time: &str) {
    app.freeze_at(DateTime::parse_from_rfc3339(time).unwrap());
}

fn day(app: &mut Study, date: &str) {
    freeze(app, &format!("{date}T12:00:00+09:00"));
}

fn start() -> Study {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    day(&mut app, "2024-02-28");
    app
}

fn id(app: &Study, index: usize) -> String {
    app.bank[index].question.id.clone()
}

fn pick(app: &mut Study, index: usize) -> Session {
    app.act(Action::Pick {
        question_id: id(app, index),
    })
    .unwrap()
    .session
    .unwrap()
}

fn answer(app: &mut Study, correct: bool) -> Session {
    let s = app.quiz_snapshot().unwrap().session.unwrap();
    let item = &app.bank[app.current];
    let option = item
        .question
        .options
        .iter()
        .find(|choice| (choice.id == item.correct_option_ids[0]) == correct)
        .unwrap();
    let result = app
        .act(Action::Submit {
            session_id: s.session_id,
            option_id: option.id.clone(),
        })
        .unwrap();
    assert_eq!(
        result
            .session
            .as_ref()
            .unwrap()
            .answer
            .as_ref()
            .unwrap()
            .correct,
        correct
    );
    result.session.unwrap()
}

fn attempt(app: &mut Study, index: usize, correct: bool) -> Session {
    pick(app, index);
    answer(app, correct)
}

fn assess(app: &mut Study, s: &Session, reasons: &[Reason]) {
    app.act(Action::Diagnose {
        session_id: s.session_id.clone(),
        reasons: reasons.to_vec(),
    })
    .unwrap();
}

fn memory(app: &Study) -> db::Memory {
    db::Memory::get(&app.conn, &id(app, 0)).unwrap()
}

fn plan(app: &Study, phase: Phase, stage: u8, due: Option<&str>) {
    let k = memory(app).knowledge;
    assert_eq!((k.phase, k.stage, k.due), (phase, stage, due.map(date)));
}

fn manual(app: &mut Study, mastered: bool) {
    app.act(Action::SetKnowledge {
        question_id: id(app, 0),
        mastered,
    })
    .unwrap();
}

fn expression(app: &mut Study, mastered: bool) {
    app.act(Action::SetExpression {
        question_id: id(app, 0),
        mastered,
    })
    .unwrap();
}

#[test]
fn legacy_panel_and_record_list_keep_independent_mastery_timestamps_in_both_directions() {
    let mut app = start();
    attempt(&mut app, 0, true);
    manual(&mut app, true);
    expression(&mut app, false);
    let check = |expected_knowledge: bool, expected_expression: bool, app: &Study| {
        let current = app.snapshot().unwrap();
        for review in [&current.review, &current.records[0].review] {
            let shown = to_value(review).unwrap();
            assert_eq!(shown["knowledgeMasteredAt"].is_number(), expected_knowledge);
            assert_eq!(
                shown["expressionMasteredAt"].is_number(),
                expected_expression
            );
            assert_eq!(review.expression, !expected_expression);
            assert_eq!(
                review.mastered_at.is_some(),
                expected_knowledge && expected_expression
            );
        }
    };
    check(true, false, &app);
    day(&mut app, "2024-03-01");
    expression(&mut app, true);
    check(true, true, &app);
    let review = app.quiz_snapshot().unwrap().review;
    assert_ne!(review.knowledge_mastered_at, review.expression_mastered_at);
    manual(&mut app, false);
    check(false, true, &app);
}

#[test]
fn all_five_intervals_require_separate_due_dates_and_never_advance_on_retries() {
    let mut app = start();
    let first = attempt(&mut app, 0, true);
    assert_eq!(first.origin, Origin::New);
    plan(&app, Phase::Learning, 0, Some("2024-02-29"));
    for (date, stage, due) in [
        ("2024-02-29", 1, Some("2024-03-03")),
        ("2024-03-03", 2, Some("2024-03-10")),
        ("2024-03-10", 3, Some("2024-03-24")),
        ("2024-03-24", 4, Some("2024-04-23")),
        ("2024-04-23", 5, None),
    ] {
        day(&mut app, date);
        let next = attempt(&mut app, 0, true);
        assert_eq!(next.origin, Origin::Due);
        let phase = if due.is_some() {
            Phase::Reviewing
        } else {
            Phase::Mastered
        };
        plan(&app, phase, stage, due);
        let before = memory(&app);
        let replay = app
            .act(Action::Submit {
                session_id: next.session_id.clone(),
                option_id: "gte".into(),
            })
            .unwrap();
        assert!(replay.session.unwrap().answer.unwrap().correct);
        app.act(Action::Retry {
            session_id: next.session_id,
        })
        .unwrap();
        assert_eq!(answer(&mut app, true).origin, Origin::Practice);
        assert_eq!(before, memory(&app));
        assert_eq!(app.today_completed().unwrap(), 1);
    }
    assert!(memory(&app).knowledge.mastered_at.is_some());
    let m = app.learning().unwrap().metrics;
    assert_eq!((m.due_correct, m.due_attempts, m.attempts), (5, 5, 11));
    assert_eq!((m.completed, m.new_today, m.learned), (1, 0, 1));
}

#[test]
fn wrong_then_relearn_and_manual_mastery_are_independent_of_expression() {
    let mut app = start();
    let s = attempt(&mut app, 0, false);
    assess(&mut app, &s, &[Reason::Expression]);
    plan(&app, Phase::Relearning, 0, Some("2024-02-29"));
    assert_eq!(memory(&app).expression.due, Some(date("2024-02-29")));
    assert_eq!(attempt(&mut app, 0, true).origin, Origin::Relearn);
    assert!(memory(&app).knowledge.incorrect);
    day(&mut app, "2024-02-29");
    attempt(&mut app, 0, true);
    plan(&app, Phase::Reviewing, 1, Some("2024-03-03"));
    assert!(!memory(&app).knowledge.incorrect);
    day(&mut app, "2024-03-03");
    attempt(&mut app, 0, false);
    plan(&app, Phase::Relearning, 0, Some("2024-03-04"));
    manual(&mut app, true);
    let saved = memory(&app).knowledge.mastered_at;
    assert!(saved.is_some());
    assert!(app.snapshot().unwrap().review.expression);
    day(&mut app, "2024-03-04");
    manual(&mut app, true);
    assert_eq!(memory(&app).knowledge.mastered_at, saved);
    expression(&mut app, true);
    let marked = memory(&app).expression.mastered_at;
    assert!(marked.is_some());
    assert_eq!(attempt(&mut app, 0, false).origin, Origin::Practice);
    plan(&app, Phase::Relearning, 0, Some("2024-03-05"));
    assert_eq!(memory(&app).expression.mastered_at, marked);
    manual(&mut app, true);
    expression(&mut app, false);
    plan(&app, Phase::Mastered, 0, None);
    assert_eq!(memory(&app).expression.due, Some(date("2024-03-05")));
    manual(&mut app, false);
    plan(&app, Phase::Relearning, 0, Some("2024-03-05"));
    let entries = app.history(0, 10).unwrap();
    assert_eq!(entries.len(), 5);
    assert!(entries.last().unwrap().answer.expression_marked);
}

#[test]
fn correcting_a_diagnosis_recomputes_once_and_cannot_override_a_later_decision() {
    let mut app = start();
    let old = attempt(&mut app, 0, true);
    day(&mut app, "2024-02-29");
    let s = attempt(&mut app, 0, true);
    let advanced = memory(&app);
    assess(
        &mut app,
        &s,
        &[
            Reason::Misread,
            Reason::Term,
            Reason::Expression,
            Reason::Term,
        ],
    );
    plan(&app, Phase::Learning, 0, Some("2024-03-01"));
    let count = |app: &Study| {
        app.conn
            .query_row("SELECT count(*) FROM study_events", [], |r| {
                r.get::<_, u32>(0)
            })
            .unwrap()
    };
    let changes = count(&app);
    assess(
        &mut app,
        &s,
        &[Reason::Term, Reason::Misread, Reason::Expression],
    );
    assert_eq!(count(&app), changes);
    assert_eq!(
        app.history(0, 1).unwrap()[0].answer.reasons,
        [Reason::Misread, Reason::Term, Reason::Expression]
    );
    assert_eq!(memory(&app).expression.due, Some(date("2024-03-01")));
    assess(&mut app, &s, &[Reason::Guess]);
    plan(&app, Phase::Relearning, 0, Some("2024-03-01"));
    assert_eq!(memory(&app).expression.due, None);
    assess(&mut app, &s, &[Reason::Concept]);
    plan(&app, Phase::Relearning, 0, Some("2024-03-01"));
    assess(&mut app, &s, &[]);
    assert_eq!(memory(&app), advanced);
    manual(&mut app, true);
    expression(&mut app, true);
    let pinned = memory(&app);
    assess(&mut app, &s, &[Reason::Guess, Reason::Expression]);
    assess(&mut app, &old, &[Reason::Concept, Reason::Misread]);
    assert_eq!(memory(&app), pinned);
    let report = app.learning().unwrap();
    assert_eq!(report.metrics.reasons[&Reason::Concept], 1);
    assert_eq!(report.metrics.reasons[&Reason::Term], 0);
    assert_eq!(report.metrics.reasons[&Reason::Guess], 1);
    assert_eq!(report.metrics.attempts, 2);
    assert!(report.history.iter().all(|e| e.answer.correct));
}

#[test]
fn wall_clock_and_time_zone_changes_never_backdate_history_or_advance_a_day_twice() {
    let mut app = start();
    freeze(&mut app, "2025-12-31T23:59:59+09:00");
    attempt(&mut app, 0, true);
    plan(&app, Phase::Learning, 0, Some("2026-01-01"));
    freeze(&mut app, "2026-01-01T00:00:01+09:00");
    let due = pick(&mut app, 0);
    assert_eq!(due.origin, Origin::Due);
    // 同一时刻切到另一个时区，交卷时已经不是到期日。
    freeze(&mut app, "2025-12-31T07:00:01-08:00");
    assert_eq!(answer(&mut app, true).origin, Origin::Practice);
    plan(&app, Phase::Learning, 0, Some("2026-01-01"));
    assert_eq!(app.today().unwrap(), "2025-12-31");
    day(&mut app, "2026-01-01");
    attempt(&mut app, 0, true);
    plan(&app, Phase::Reviewing, 1, Some("2026-01-04"));
    day(&mut app, "2025-12-31");
    let rewound = attempt(&mut app, 0, false);
    let data = app.learning().unwrap();
    assert_eq!(data.history[0].answer.session_id, rewound.session_id);
    assert_eq!(data.cards[0].last_correct, Some(false));
    assert_eq!(
        app.snapshot().unwrap().records[0].answer.session_id,
        rewound.session_id
    );
    day(&mut app, "2026-01-01");
    assert_eq!(attempt(&mut app, 0, true).origin, Origin::Practice);
    assert_eq!(app.learning().unwrap().metrics.due_attempts, 1);
    day(&mut app, "2031-03-15");
    assert_eq!(attempt(&mut app, 0, true).origin, Origin::Due);
    plan(&app, Phase::Reviewing, 1, Some("2031-03-18"));
}

#[test]
fn closing_and_reopening_keeps_schedule_settings_and_historical_dates() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("review.sqlite3");
    let mut app = Study::open(&path).unwrap();
    day(&mut app, "2026-12-31");
    assert_eq!(app.kv("goal").unwrap(), None);
    app.set_kv("goal", "7").unwrap();
    let session = attempt(&mut app, 0, true);
    assess(&mut app, &session, &[Reason::Expression]);
    assert!(!app.has_unanswered().unwrap());
    drop(app);
    let mut reopened = Study::open(&path).unwrap();
    day(&mut reopened, "2027-01-01");
    assert_eq!(reopened.kv("goal").unwrap().as_deref(), Some("7"));
    let next = reopened.act(Action::Begin).unwrap();
    assert_eq!(next.question.id, id(&reopened, 0));
    assert!(reopened.has_unanswered().unwrap());
    assert_eq!(next.session.unwrap().origin, Origin::Due);
    assert_eq!(reopened.today_completed().unwrap(), 0);
    assert_eq!(reopened.learning().unwrap().metrics.streak, 1);
    answer(&mut reopened, true);
    plan(&reopened, Phase::Reviewing, 1, Some("2027-01-04"));
    assert_eq!(reopened.learning().unwrap().metrics.streak, 2);
    assert_eq!(memory(&reopened).expression.due, Some(date("2027-01-01")));
    assert_eq!(
        reopened.history(1, 1).unwrap()[0].answer.session_id,
        session.session_id
    );
}

#[test]
fn guessing_is_only_valid_on_a_correct_answer_and_does_not_create_a_fake_mistake() {
    let mut app = start();
    let s = attempt(&mut app, 0, true);
    assess(&mut app, &s, &[Reason::Guess]);
    let next = app
        .act(Action::StudyNext {
            mode: Mode::Review,
            category: None,
        })
        .unwrap();
    assert_eq!(next.session.unwrap().origin, Origin::Practice);
    assert_eq!(pick(&mut app, 0).origin, Origin::Practice);
    assert!(!memory(&app).knowledge.incorrect);
    let wrong = answer(&mut app, false);
    assert!(matches!(
        app.act(Action::Diagnose {
            session_id: wrong.session_id,
            reasons: vec![Reason::Term, Reason::Guess],
        }),
        Err(StudyError::InvalidGuess)
    ));
    let report = app.learning().unwrap();
    assert_eq!(report.metrics.reasons[&Reason::Guess], 1);
    assert_eq!(report.metrics.reasons[&Reason::Term], 0);
    assert_eq!(pick(&mut app, 0).origin, Origin::Relearn);
}

#[test]
fn eligibility_checks_do_not_open_sessions_or_override_empty_mode_constraints() {
    let mut app = start();
    assert!(!app.has_candidate(Mode::Review).unwrap());
    assert!(app.has_candidate(Mode::New).unwrap());
    assert!(app.snapshot().unwrap().session.is_none());
    for index in 0..app.bank.len() {
        attempt(&mut app, index, true);
        app.act(Action::SetKnowledge {
            question_id: id(&app, index),
            mastered: true,
        })
        .unwrap();
    }
    let session = app.quiz_snapshot().unwrap().session.unwrap().session_id;
    assert!(!app.has_candidate(Mode::New).unwrap());
    assert!(!app.has_candidate(Mode::Review).unwrap());
    assert!(app.has_candidate(Mode::Mixed).unwrap());
    assert_eq!(
        app.quiz_snapshot().unwrap().session.unwrap().session_id,
        session
    );
    manual(&mut app, false);
    assert!(app.has_candidate(Mode::Review).unwrap());
}

#[test]
fn filtered_queue_and_explicit_challenge_keep_one_unfinished_session() {
    let mut app = start();
    app.bank[1].question.category = "指定".into();
    let select = |mode, category: Option<&str>| Action::StudyNext {
        mode,
        category: category.map(str::to_owned),
    };
    assert!(matches!(
        app.act(select(Mode::Review, None)),
        Err(StudyError::EmptyQueue)
    ));
    assert!(matches!(
        app.act(select(Mode::New, Some("不存在"))),
        Err(StudyError::EmptyQueue)
    ));
    let s = app.act(select(Mode::New, Some("指定"))).unwrap();
    assert_eq!(s.question.id, id(&app, 1));
    let resumed = app.act(select(Mode::Review, None)).unwrap();
    assert_eq!(
        resumed.session.unwrap().session_id,
        s.session.unwrap().session_id
    );
    answer(&mut app, false);
    assert!(matches!(
        app.act(select(Mode::New, Some("指定"))),
        Err(StudyError::EmptyQueue)
    ));
    let retry = app
        .act(select(Mode::Review, Some("指定")))
        .unwrap()
        .session
        .unwrap();
    assert_eq!(retry.origin, Origin::Relearn);
    let chosen = pick(&mut app, 2);
    assert_ne!(chosen.session_id, retry.session_id);
    assert!(matches!(
        app.act(Action::Submit {
            session_id: retry.session_id,
            option_id: "gt".into(),
        }),
        Err(StudyError::StaleSession)
    ));
    answer(&mut app, true);
    let mixed = app.act(Action::Begin).unwrap();
    assert_eq!(mixed.question.id, id(&app, 0));
    assert_eq!(mixed.session.unwrap().origin, Origin::New);
}

#[test]
fn queue_prioritizes_earlier_due_dates_and_mixes_new_items_without_repeats() {
    let mut app = start();
    for i in [3, 2] {
        attempt(&mut app, i, true);
    }
    day(&mut app, "2024-02-29");
    for i in [1, 0] {
        attempt(&mut app, i, true);
    }
    day(&mut app, "2024-03-03");
    for i in [3, 2, 1] {
        let s = app.act(Action::Begin).unwrap();
        assert_eq!(s.question.id, id(&app, i));
        assert_eq!(answer(&mut app, true).origin, Origin::Due);
    }
    assert_eq!(app.act(Action::Begin).unwrap().question.id, id(&app, 4));
    assert_eq!(answer(&mut app, true).origin, Origin::New);
    assert_eq!(app.act(Action::Begin).unwrap().question.id, id(&app, 0));
}

#[test]
fn trends_first_and_due_rate_denominators_and_reason_counts_use_real_samples() {
    let mut app = start();
    let empty: Learning = app.learning().unwrap();
    assert_eq!((empty.metrics.learned, empty.metrics.due_attempts), (0, 0));
    assert!(empty.history.is_empty() && empty.metrics.weak.is_empty());
    assert!(empty.metrics.trend.iter().all(|d| d.count == 0));
    assert!(!to_value(empty)
        .unwrap()
        .to_string()
        .contains("correctOption"));
    let s = attempt(&mut app, 0, false);
    assess(&mut app, &s, &[Reason::Misread, Reason::Term]);
    attempt(&mut app, 0, true);
    attempt(&mut app, 1, true);
    assert_eq!(app.today_completed().unwrap(), 2);
    day(&mut app, "2024-02-29");
    attempt(&mut app, 0, false);
    attempt(&mut app, 1, true);
    let g = attempt(&mut app, 2, true);
    assess(&mut app, &g, &[Reason::Guess]);
    let report = app.learning().unwrap();
    let m = report.metrics;
    assert_eq!((m.first_correct, m.learned, m.attempts), (2, 3, 6));
    assert_eq!((m.due_correct, m.due_attempts), (1, 2));
    assert_eq!((m.new_today, m.completed, m.streak), (1, 3, 2));
    assert_eq!(m.weak[0].knowledge, app.bank[0].question.knowledge);
    assert_eq!(m.weak[0].errors, 2);
    assert_eq!(m.categories.iter().map(|c| c.learned).sum::<u32>(), 3);
    assert_eq!(
        m.categories.iter().map(|c| c.total as usize).sum::<usize>(),
        app.bank.len()
    );
    assert_eq!(m.trend.len(), 30);
    assert_eq!((m.trend[28].count, m.trend[29].count), (2, 3));
    assert_eq!(report.cards[0].streak, 0);
    assert_eq!(report.cards[1].streak, 2);
    assert_eq!(report.cards[2].phase, Phase::Relearning);
    let wire = to_value(&m).unwrap();
    assert_eq!(wire["today"], "2024-02-29");
    assert_eq!(
        wire["reasons"],
        json!({"guess":1,"misread":1,"term":1,"concept":0,"expression":0})
    );
    day(&mut app, "2024-03-07");
    let shifted = app.learning().unwrap().metrics;
    assert_eq!(shifted.streak, 0);
    assert!(shifted.trend[23..].iter().all(|d| d.count == 0));
    assert_eq!(shifted.trend[22].count, 3);
    day(&mut app, "2024-03-30");
    assert!(app
        .learning()
        .unwrap()
        .metrics
        .trend
        .iter()
        .all(|d| d.count == 0));
}

#[test]
fn history_pagination_keeps_every_attempt_and_bounds_the_initial_response() {
    let mut app = start();
    let mut sessions = Vec::new();
    for i in 0..103 {
        sessions.push(attempt(&mut app, 0, i % 2 == 0).session_id);
    }
    let report = app.learning().unwrap();
    assert_eq!(report.history.len(), 100);
    assert_eq!(report.metrics.attempts, 103);
    assert_eq!(report.metrics.completed, 1);
    let rest: Vec<Entry> = app.history(100, 100).unwrap();
    assert_eq!(rest.len(), 3);
    let all = report
        .history
        .into_iter()
        .chain(rest)
        .map(|entry| entry.answer.session_id)
        .collect::<Vec<_>>();
    assert_eq!(all, sessions.into_iter().rev().collect::<Vec<_>>());
    assert!(app.history(103, 100).unwrap().is_empty());
    assert_eq!(app.history(0, u32::MAX).unwrap().len(), 100);
}

#[test]
fn failed_state_and_diagnosis_writes_roll_back_facts_and_leave_the_session_retryable() {
    let mut app = start();
    let s = pick(&mut app, 0);
    let fault = "CREATE TRIGGER fault BEFORE INSERT ON study_events BEGIN SELECT RAISE(ABORT,'fault'); END;";
    app.conn.execute_batch(fault).unwrap();
    let submit = Action::Submit {
        session_id: s.session_id.clone(),
        option_id: "gt".into(),
    };
    assert!(app.act(submit.clone()).is_err());
    assert!(app.has_unanswered().unwrap());
    assert_eq!(app.learning().unwrap().metrics.attempts, 0);
    plan(&app, Phase::New, 0, None);
    app.conn.execute_batch("DROP TRIGGER fault").unwrap();
    app.act(submit).unwrap();
    app.conn.execute_batch(fault).unwrap();
    let flag = Action::Diagnose {
        session_id: s.session_id.clone(),
        reasons: vec![Reason::Expression, Reason::Guess],
    };
    assert!(app.act(flag.clone()).is_err());
    assert!(app.history(0, 1).unwrap()[0].answer.reasons.is_empty());
    plan(&app, Phase::Learning, 0, Some("2024-02-29"));
    assert!(memory(&app).expression.due.is_none());
    app.conn.execute_batch("DROP TRIGGER fault").unwrap();
    app.act(flag).unwrap();
    assert!(memory(&app).expression.due.is_some());
}
