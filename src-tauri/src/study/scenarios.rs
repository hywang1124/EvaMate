use super::*;
use serde_json::{json, to_value};
use std::collections::HashSet;
use tempfile::tempdir;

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
        session_id: id.to_owned(),
        option_id: option.to_owned(),
    }
}

fn current(study: &Study) -> &Item {
    &study.bank[study.current]
}

#[test]
fn rotates_whole_bank_across_restarts_and_wraps_without_repeating() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("cycle.sqlite3");
    let mut seen = HashSet::new();
    let bank = bank::load().unwrap();
    assert!(bank.len() >= 10);
    assert_eq!(bank[9].question.id, "test.boundary.mutants");
    for step in 0..bank.len() {
        let mut app = Study::open(&path).unwrap();
        let id = begin(&mut app);
        assert_eq!(id, begin(&mut app));
        let item = current(&app);
        assert!(seen.insert(item.question.id.clone()));
        let action = submit(&id, &item.correct_option_ids[0]);
        let result = app.act(action).unwrap();
        assert!(result.session.unwrap().answer.unwrap().correct);
        assert_eq!(result.stats.attempts, 1);
        assert_eq!(app.snapshot().unwrap().records.len(), step + 1);
    }
    let mut app = Study::open(&path).unwrap();
    assert_eq!(
        app.act(Action::Begin).unwrap().question.id,
        "sql.stock.boundary"
    );
    let history = app.snapshot().unwrap().records;
    assert_eq!(history[0].question.id, bank.last().unwrap().question.id);
    assert!(history
        .iter()
        .all(|r| r.answer.correct && !r.review.pending));
    assert!(history
        .windows(2)
        .all(|r| r[0].answer.answered_at >= r[1].answer.answered_at));
}

#[test]
fn in_process_cycle_retry_and_each_distractor_use_server_key() {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    let mut ids = HashSet::new();
    assert!(app.bank.len() >= 10);
    for _ in 0..app.bank.len() {
        let mut id = begin(&mut app);
        let item = current(&app);
        assert!(ids.insert(item.question.id.clone()));
        let correct = item.correct_option_ids[0].clone();
        let choices = item.question.options.clone();
        for (n, option) in choices.iter().enumerate() {
            let result = app.act(submit(&id, &option.id)).unwrap();
            let answer = result.session.unwrap().answer.unwrap();
            assert_eq!(answer.correct, option.id == correct);
            assert_eq!(answer.option_id, option.id);
            assert_eq!(answer.correct_option_id, correct);
            if n != choices.len() - 1 {
                let next = app
                    .act(Action::Retry {
                        session_id: id.clone(),
                    })
                    .unwrap();
                assert_eq!(next.question.id, result.question.id);
                assert!(next.records.is_empty());
                let retry = next.session.unwrap();
                assert_ne!(id, retry.session_id);
                assert!(retry.answer.is_none());
                id = retry.session_id;
            }
        }
    }
    let history = app.snapshot().unwrap().records;
    assert_eq!(history.len(), app.bank.len());
    assert!(history
        .iter()
        .all(|r| r.stats.attempts == 4 && r.stats.correct == 1 && r.review.incorrect));
}

#[test]
fn review_targets_one_question_without_replacing_other_active_sessions() {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    let first = begin(&mut app);
    let stock = app.act(submit(&first, "gt")).unwrap().question.id;
    let second = begin(&mut app);
    let null = app.act(submit(&second, "empty")).unwrap().question.id;
    let other = begin(&mut app);
    let mark = Action::FlagExpression {
        question_id: stock.clone(),
    };
    let marked = app.act(mark.clone()).unwrap();
    assert_eq!(marked.session.unwrap().session_id, other);
    assert!(marked.records[0].review.incorrect && !marked.records[0].review.expression);
    assert!(!marked.records[1].review.incorrect && marked.records[1].review.expression);
    assert!(marked.records[1].answer.expression_marked);
    let mastered = app
        .act(Action::Master {
            question_id: stock.clone(),
        })
        .unwrap();
    assert!(mastered.records[1].review.mastered_at.is_some());
    assert!(mastered.records[1].answer.expression_marked);
    assert!(!mastered.records[1].review.pending);
    let again = app.act(mark).unwrap();
    assert!(again.records[1].review.expression);
    assert!(again.records[1].review.mastered_at.is_none());
    assert_eq!(again.records[1].stats.attempts, 1);
    let next = app
        .act(Action::Challenge {
            question_id: null.clone(),
        })
        .unwrap();
    assert_eq!(next.question.id, null);
    assert!(next.records.is_empty());
    assert!(!to_value(&next)
        .unwrap()
        .to_string()
        .contains("correctOption"));
    let refreshed = app.quiz_snapshot().unwrap();
    assert_eq!(to_value(&refreshed).unwrap(), to_value(&next).unwrap());
    assert!(!to_value(&refreshed)
        .unwrap()
        .to_string()
        .contains("referenceJa"));
    let retry_id = next.session.unwrap().session_id;
    assert_ne!(retry_id, second);
    for stale in [&first, &second, &other] {
        assert!(matches!(
            app.act(submit(stale, "is-null")),
            Err(StudyError::StaleSession)
        ));
    }
    let result = app.act(submit(&retry_id, "is-null")).unwrap();
    assert!(result.review.incorrect);
    let mastered = app.act(Action::Master { question_id: null }).unwrap();
    assert!(mastered.records[0].review.mastered_at.is_some());
    assert!(mastered.records[0].answer.correct);
    assert_eq!(mastered.records[0].stats.attempts, 2);
    assert_eq!(mastered.records[0].stats.correct, 1);
    assert!(mastered.records[1].review.expression);
}

#[test]
fn correct_history_can_be_mastered_and_a_new_mistake_reopens_only_that_reason() {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    let first = begin(&mut app);
    let correct = app.act(submit(&first, "gt")).unwrap();
    assert!(!correct.review.pending && correct.review.mastered_at.is_none());
    let question_id = correct.question.id;
    let mastered = app
        .act(Action::Master {
            question_id: question_id.clone(),
        })
        .unwrap();
    assert!(mastered.records[0].review.mastered_at.is_some());
    let retry = app
        .act(Action::Challenge { question_id })
        .unwrap()
        .session
        .unwrap();
    let wrong = app.act(submit(&retry.session_id, "gte")).unwrap();
    assert!(wrong.review.pending && wrong.review.incorrect);
    assert!(!wrong.review.expression && wrong.review.mastered_at.is_none());
    let records = app.snapshot().unwrap().records;
    assert_eq!(records[0].stats.attempts, 2);
    assert_eq!(records[0].stats.correct, 1);
    assert!(!records[0].answer.correct);
    assert!(db::attempt(&app.conn, &first).unwrap().unwrap().correct);
}

#[test]
fn unattempted_or_unknown_ids_cannot_mutate_history() {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    let active = begin(&mut app);
    for question_id in ["sql.stock.boundary", "unknown"] {
        for kind in ["master", "challenge", "flagExpression"] {
            let action =
                serde_json::from_value(json!({"type":kind,"questionId":question_id})).unwrap();
            assert!(app.act(action).is_err());
        }
        assert_eq!(begin(&mut app), active);
        assert!(app.snapshot().unwrap().records.is_empty());
        assert!(!db::review(&app.conn, question_id).unwrap().pending);
        assert!(db::review(&app.conn, question_id)
            .unwrap()
            .mastered_at
            .is_none());
    }
}

#[test]
fn failed_flagging_rolls_back_history_and_allows_retry() {
    let mut app = Study::open(Path::new(":memory:")).unwrap();
    let id = begin(&mut app);
    let question_id = app.act(submit(&id, "gt")).unwrap().question.id;
    app.conn
        .execute_batch(
            "CREATE TRIGGER fail BEFORE INSERT ON reviews BEGIN SELECT RAISE(ABORT, 'fault'); END;",
        )
        .unwrap();
    let action = Action::FlagExpression { question_id };
    assert!(matches!(app.act(action.clone()), Err(StudyError::Sql(_))));
    let result = app.snapshot().unwrap();
    assert!(!result.review.pending && !result.records[0].answer.expression_marked);
    app.conn.execute_batch("DROP TRIGGER fail;").unwrap();
    assert!(app.act(action).unwrap().review.expression);
}

#[test]
fn appearance_and_negative_position_survive_restart_and_reset_preserves_learning() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("preferences.sqlite3");
    let mut app = Study::open(&path).unwrap();
    assert_eq!(app.settings().unwrap(), Settings::default());
    assert_eq!(app.position().unwrap(), None);
    let id = begin(&mut app);
    app.act(submit(&id, "gte")).unwrap();
    let night: Settings = serde_json::from_value(json!({
        "theme":"night", "size":280, "idleAnimation":false, "reducedMotion":true,
        "autoSleep":false, "companionLines":false
    }))
    .unwrap();
    app.save_settings(night).unwrap();
    app.save_position(-1360, -208).unwrap();
    assert!(app.save_settings(Settings { size: 1, ..night }).is_err());
    assert_eq!(app.settings().unwrap(), night);
    let mut invalid = to_value(night).unwrap();
    invalid["theme"] = json!("unknown");
    assert!(serde_json::from_value::<Settings>(invalid).is_err());
    drop(app);
    let mut app = Study::open(&path).unwrap();
    assert_eq!(app.settings().unwrap(), night);
    assert_eq!(app.position().unwrap(), Some((-1360, -208)));
    app.save_settings(Settings::default()).unwrap();
    drop(app);
    let app = Study::open(&path).unwrap();
    assert_eq!(app.settings().unwrap(), Settings::default());
    assert_eq!(app.position().unwrap(), Some((-1360, -208)));
    let history = app.snapshot().unwrap();
    assert_eq!(history.stats.attempts, 1);
    assert!(history.review.incorrect);
}
