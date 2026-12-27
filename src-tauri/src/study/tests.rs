use super::bank::BANK;
use super::*;
use serde_json::{json, to_value};
use std::collections::BTreeSet;
use tempfile::tempdir;

fn study() -> Study {
    Study::open(Path::new(":memory:")).unwrap()
}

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
        session_id: id.into(),
        option_id: option.into(),
    }
}

fn mark(id: &str) -> Action {
    Action::MarkExpression {
        session_id: id.into(),
    }
}

fn master(study: &mut Study) -> Snapshot {
    study
        .act(Action::Master {
            question_id: study.bank[study.current].question.id.clone(),
        })
        .unwrap()
}

#[test]
fn example_sql_matches_exactly_one_choice_and_requirement_includes_boundary() {
    let item = Item::parse(BANK).unwrap();
    let q = item.question;
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE products (id TEXT PRIMARY KEY, stock INTEGER);")
        .unwrap();
    for row in q.rows {
        conn.execute("INSERT INTO products VALUES (?1, ?2)", (&row.id, row.stock))
            .unwrap();
    }
    // The question asks about membership, not the order of rows without ORDER BY.
    let result = |sql: &str| {
        conn.prepare(sql)
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<BTreeSet<_>>>()
            .unwrap()
    };
    let actual = result(&q.sql);
    let requirement = result("SELECT id FROM products WHERE stock >= 20");
    assert_eq!(
        actual,
        BTreeSet::from(["103".to_string(), "104".to_string()])
    );
    assert_eq!(
        requirement.difference(&actual).collect::<Vec<_>>(),
        vec!["102"]
    );
    let matches: Vec<_> = q
        .options
        .iter()
        .filter(|o| {
            o.text
                .split('、')
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
                == actual
        })
        .map(|o| &o.id)
        .collect();
    assert_eq!(q.options.len(), 4);
    assert_eq!(matches, vec![&item.correct_option_ids[0]]);
}

#[test]
fn duplicate_and_missing_answer_references_are_rejected() {
    for malformed in [
        BANK.replace("\"id\": \"gte\"", "\"id\": \"gt\""),
        BANK.replace("[\"gt\"]", "[\"unknown\"]"),
        BANK.replace("[\"gt\"]", "[\"gt\", \"eq\"]"),
    ] {
        assert!(matches!(
            Item::parse(&malformed),
            Err(StudyError::InvalidQuestion)
        ));
    }
}

#[test]
fn webview_contract_hides_solution_and_rejects_client_grading() {
    let mut app = study();
    let id = begin(&mut app);
    assert_eq!(id, begin(&mut app));
    let first = to_value(app.snapshot().unwrap()).unwrap();
    assert_eq!(first["session"]["sessionId"], id);
    assert_eq!(first["stats"]["attempts"], 0);
    assert!(first["session"]["answer"].is_null());
    assert!(!first.to_string().contains("correctOption"));
    assert!(!first.to_string().contains("explanationJa"));
    let mut action = json!({"type":"submit", "sessionId":id, "optionId":"gt", "correct":false});
    assert!(serde_json::from_value::<Action>(action.clone()).is_err());
    action.as_object_mut().unwrap().remove("correct");
    let action = serde_json::from_value(action).unwrap();
    let result = to_value(app.act(action).unwrap()).unwrap();
    let answer = &result["session"]["answer"];
    assert_eq!(answer["correct"], true);
    assert_eq!(answer["correctOptionId"], "gt");
    assert!(answer["explanationJa"].is_string());
    assert_eq!(answer["terms"][0]["sql"], ">= 20");
    assert_eq!(answer["answeredAt"], result["stats"]["lastAnsweredAt"]);
    assert!(answer["answeredAt"].as_i64().unwrap() > 0);
    assert_eq!(result["review"]["pending"], false);
}

#[test]
fn correct_answer_can_require_expression_review_across_restarts() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("study.sqlite3");
    let mut app = Study::open(&path).unwrap();
    let id = begin(&mut app);
    let correct = app.act(submit(&id, "gt")).unwrap();
    assert_eq!(correct.stats.correct, 1);
    assert!(!correct.review.pending);
    assert!(app.act(mark(&id)).unwrap().review.expression);
    drop(app);

    let mut reopened = Study::open(&path).unwrap();
    let saved = reopened.snapshot().unwrap();
    assert!(saved.session.is_none());
    assert!(saved.review.pending && saved.review.expression && !saved.review.incorrect);
    assert_eq!(saved.stats.last_answered_at, correct.stats.last_answered_at);
    let next = reopened
        .act(Action::Challenge {
            question_id: saved.question.id,
        })
        .unwrap()
        .session
        .unwrap()
        .session_id;
    assert_ne!(id, next);
    assert!(reopened.act(submit(&next, "gt")).unwrap().review.expression);
    let cleared = master(&mut reopened);
    assert!(cleared.review.mastered_at.is_some());
    assert!(!cleared.review.pending && !cleared.review.expression);
    drop(reopened);

    let final_app = Study::open(&path).unwrap();
    let history = final_app.snapshot().unwrap();
    assert_eq!(history.review.mastered_at, cleared.review.mastered_at);
    assert_eq!(history.stats.attempts, 2);
    assert_eq!(history.stats.correct, 2);
    assert!(
        db::attempt(&final_app.conn, &id)
            .unwrap()
            .unwrap()
            .expression_marked
    );
}

#[test]
fn wrong_answer_replays_do_not_change_history_or_undo_mastery() {
    let mut app = study();
    let id = begin(&mut app);
    let wrong = app.act(submit(&id, "gte")).unwrap();
    assert!(wrong.review.pending && wrong.review.incorrect);
    let replay = app.act(submit(&id, "gt")).unwrap();
    assert_eq!(to_value(replay).unwrap(), to_value(wrong).unwrap());
    let marked = app.act(mark(&id)).unwrap();
    assert!(marked.review.incorrect && marked.review.expression);
    let cleared = master(&mut app);
    assert!(!cleared.review.pending);
    assert!(!app.act(submit(&id, "gte")).unwrap().review.pending);
    assert!(!app.act(mark(&id)).unwrap().review.pending);
    let again = master(&mut app);
    assert_eq!(cleared.review.mastered_at, again.review.mastered_at);
    assert!(again.session.unwrap().answer.unwrap().expression_marked);
    assert_eq!(again.stats.attempts, 1);
    assert_eq!(again.stats.correct, 0);
}

#[test]
fn retry_requires_an_answer_and_rejects_stale_events() {
    let mut app = study();
    let first = begin(&mut app);
    let retry = Action::Retry {
        session_id: first.clone(),
    };
    assert!(matches!(app.act(mark(&first)), Err(StudyError::Unanswered)));
    assert!(matches!(
        app.act(retry.clone()),
        Err(StudyError::Unanswered)
    ));
    assert!(matches!(
        app.act(submit(&first, "?!")),
        Err(StudyError::InvalidOption)
    ));
    assert_eq!(app.snapshot().unwrap().stats.attempts, 0);
    app.act(submit(&first, "eq")).unwrap();
    let second = app.act(retry.clone()).unwrap().session.unwrap();
    assert_ne!(first, second.session_id);
    assert!(second.answer.is_none());
    for stale in [retry, mark(&first), submit(&first, "gte")] {
        assert!(matches!(app.act(stale), Err(StudyError::StaleSession)));
    }
    let answer = app.act(submit(&second.session_id, "gt")).unwrap();
    assert_eq!(answer.stats.attempts, 2);
    assert_eq!(answer.stats.correct, 1);
    assert!(answer.review.incorrect);
    assert_ne!(begin(&mut app), second.session_id);
}

#[test]
fn failed_review_write_rolls_back_submission_and_allows_retry() {
    let mut app = study();
    let id = begin(&mut app);
    app.conn
        .execute_batch(
            "CREATE TRIGGER fail BEFORE INSERT ON reviews BEGIN SELECT RAISE(ABORT, 'fault'); END;",
        )
        .unwrap();
    assert!(matches!(
        app.act(submit(&id, "eq")),
        Err(StudyError::Sql(_))
    ));
    let before = app.snapshot().unwrap();
    assert_eq!(before.stats.attempts, 0);
    assert!(!before.review.pending);
    assert!(before.session.unwrap().answer.is_none());
    app.conn.execute_batch("DROP TRIGGER fail;").unwrap();
    assert!(app.act(submit(&id, "eq")).unwrap().review.incorrect);
}
