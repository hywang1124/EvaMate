use super::*;

fn desktop() -> Desktop {
    Desktop::new(Study::open(std::path::Path::new(":memory:")).unwrap()).unwrap()
}

fn session(d: &Desktop) -> String {
    d.view()
        .unwrap()
        .snapshot
        .unwrap()
        .session
        .unwrap()
        .session_id
}

#[test]
fn auto_sleep_cannot_interrupt_learning_or_reopen_hidden_windows() {
    let mut d = desktop();
    d.transition(Intent::AutoSleep).unwrap();
    assert!(d.sleeping);
    d.transition(Intent::Menu).unwrap();
    assert!(d.sleeping);
    d.transition(Intent::Quiz).unwrap();
    let active = session(&d);
    let generation = d.generation;
    d.transition(Intent::AutoSleep).unwrap();
    assert!(!d.sleeping);
    d.transition(Intent::Sleep).unwrap();
    assert_eq!(generation, d.generation);
    assert_eq!(session(&d), active);
    d.transition(Intent::Wake).unwrap();
    d.transition(Intent::Hide).unwrap();
    d.transition(Intent::AutoSleep).unwrap();
    assert!(!d.sleeping && !d.visible && d.page.is_none());
    d.transition(Intent::Show).unwrap();
    d.transition(Intent::Quiz).unwrap();
    assert_eq!(session(&d), active);
    d.transition(Intent::Close).unwrap();
    d.settings.auto_sleep = false;
    d.transition(Intent::AutoSleep).unwrap();
    assert!(!d.sleeping);
}

#[test]
fn menu_actions_close_menu_but_preserve_settings_and_sleep() {
    let mut d = desktop();
    d.transition(Intent::Menu).unwrap();
    d.transition(Intent::Sleep).unwrap();
    assert!(d.page.is_none() && d.sleeping);
    d.transition(Intent::Settings).unwrap();
    d.transition(Intent::ResetPosition).unwrap();
    assert_eq!(d.page, Some(Page::Settings));
    assert!(d.sleeping && d.view().unwrap().snapshot.is_none());
    d.transition(Intent::Review).unwrap();
    assert!(!d.sleeping);
}

#[test]
fn review_challenge_never_leaks_previous_solution_or_accepts_old_events() {
    let mut d = desktop();
    d.transition(Intent::Quiz).unwrap();
    let original = session(&d);
    let submit = Action::Submit {
        session_id: original.clone(),
        option_id: "gte".into(),
    };
    let quiz = d.generation;
    let result = d.apply(submit.clone(), quiz).unwrap().snapshot.unwrap();
    let question_id = result.question.id;
    assert!(result.review.incorrect && result.records.is_empty());
    d.transition(Intent::Review).unwrap();
    let review = d.generation;
    assert_eq!(d.view().unwrap().snapshot.unwrap().records.len(), 1);
    let challenge = Action::Challenge {
        question_id: question_id.clone(),
    };
    d.apply(challenge.clone(), review).unwrap();
    let current = session(&d);
    assert_ne!(current, original);
    d.apply(challenge, review).unwrap();
    d.apply(
        Action::Master {
            question_id: question_id.clone(),
        },
        review,
    )
    .unwrap();
    d.apply(Action::FlagExpression { question_id }, d.generation)
        .unwrap();
    d.apply(submit, quiz).unwrap();
    assert_eq!(session(&d), current);
    let snapshot = d.view().unwrap().snapshot.unwrap();
    assert!(snapshot.review.incorrect && !snapshot.review.expression);
    assert_eq!(snapshot.stats.attempts, 1);
    assert!(snapshot.session.as_ref().unwrap().answer.is_none());
    let wire = serde_json::to_string(&snapshot).unwrap();
    assert!(!wire.contains("correctOptionId") && !wire.contains("explanationJa"));
}

#[test]
fn replayed_review_events_cannot_overwrite_newer_decisions() {
    let mut d = desktop();
    d.transition(Intent::Quiz).unwrap();
    let id = session(&d);
    let result = d
        .apply(
            Action::Submit {
                session_id: id,
                option_id: "gt".into(),
            },
            d.generation,
        )
        .unwrap();
    let question_id = result.snapshot.unwrap().question.id;
    let flag = Action::FlagExpression {
        question_id: question_id.clone(),
    };
    let master = Action::Master { question_id };
    d.transition(Intent::Review).unwrap();
    let before_flag = d.generation;
    d.apply(flag.clone(), before_flag).unwrap();
    let before_master = d.generation;
    d.apply(master.clone(), before_master).unwrap();
    d.apply(flag.clone(), before_flag).unwrap();
    assert!(d
        .view()
        .unwrap()
        .snapshot
        .unwrap()
        .review
        .mastered_at
        .is_some());
    d.apply(flag, d.generation).unwrap();
    d.apply(master.clone(), before_master).unwrap();
    assert!(d.view().unwrap().snapshot.unwrap().review.expression);
    d.transition(Intent::Quiz).unwrap();
    d.apply(master, d.generation).unwrap();
    d.transition(Intent::Review).unwrap();
    assert_eq!(d.view().unwrap().snapshot.unwrap().records.len(), 1);
    assert!(
        d.study
            .act(Action::Challenge {
                question_id: "sql.stock.boundary".into()
            })
            .unwrap()
            .review
            .expression
    );
}

#[test]
fn settings_and_status_match_frontend_wire_contract() {
    let d = desktop();
    assert_eq!(
        serde_json::to_value(d.status()).unwrap(),
        serde_json::json!({
            "sleeping": false, "visible": true, "studying": false,
            "settings": {
                "size": 220, "theme": "terminal", "idleAnimation": true,
                "reducedMotion": false, "autoSleep": true, "companionLines": true
            }
        })
    );
}
