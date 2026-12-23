use crate::engine::{A, T0, hook, new_engine, record, session, stamp};
use pacha_core::engine::SessionState;
use pacha_core::reader::{HookEvent, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_submitted_prompt_makes_the_session_busy() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Busy);
}

#[test]
fn an_end_of_turn_makes_the_session_done_with_its_last_sentence() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("I fixed the test. Everything is green.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Everything is green."
    );
}

#[test]
fn an_end_of_turn_that_ends_with_a_question_becomes_a_question() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("It is ready.\n\nShall I run the tests?".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Question
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Shall I run the tests?"
    );
}

#[test]
fn a_joined_emoji_is_drawn_in_the_last_sentence_of_claude() {
    for (message, state, shown) in [
        (
            "Fait. Relu par 👨\u{200d}💻.",
            SessionState::Done,
            "Relu par 👨💻.",
        ),
        (
            "Fait. On appelle 👨\u{200d}💻 ?",
            SessionState::Question,
            "On appelle 👨💻 ?",
        ),
        ("C'est bon 👍\u{1f3fb}", SessionState::Done, "C'est bon 👍"),
        (
            "On y va 👍\u{1f3fb} ?",
            SessionState::Question,
            "On y va 👍 ?",
        ),
        ("a\u{200d}b.", SessionState::Done, "a‹U+200D›b."),
        ("a\u{200d}b ?", SessionState::Question, "a‹U+200D›b ?"),
        (
            "- Un\n*\u{fe0f}\u{20e3} Deux ?",
            SessionState::Question,
            "* Deux ?",
        ),
    ] {
        let mut engine = new_engine(json!({}));
        let event = HookEvent {
            last_message: Some(message.to_owned()),
            ..hook(A, "Stop")
        };
        engine.hook_event(&event, T0);
        let line = session(&engine, A, T0).unwrap();
        assert_eq!((line.state, &*line.detail), (state, shown), "{message}");
    }
}

#[test]
fn an_end_of_turn_with_background_tasks_keeps_their_number() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("The build is running.".to_owned()),
            background_tasks: 2,
            ..hook(A, "Stop")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
    assert_eq!(session(&engine, A, T0).unwrap().background, 2);
}

#[test]
fn an_end_of_turn_while_agents_still_run_in_the_background_keeps_the_session_busy() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some("Three searches are running.".to_owned()),
            background_agents: 3,
            background_tasks: 1,
            ..hook(A, "Stop")
        },
        T0 + Millis(60_000),
    );
    let line = session(&engine, A, T0 + Millis(60_000)).unwrap();
    assert_eq!(line.state, SessionState::Busy);
    assert_eq!(line.since, T0);
    assert_eq!(line.background, 3);
    assert_eq!(line.label, "travaille · 3 en fond");
    engine.hook_event(
        &HookEvent {
            last_message: Some("Two are left.".to_owned()),
            background_agents: 2,
            ..hook(A, "Stop")
        },
        T0 + Millis(90_000),
    );
    assert_eq!(
        session(&engine, A, T0 + Millis(90_000)).unwrap().label,
        "travaille · 2 en fond"
    );
    assert_eq!(session(&engine, A, T0 + Millis(90_000)).unwrap().since, T0);
}

#[test]
fn the_turn_is_done_once_the_last_background_agent_has_reported() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some("A search is running.".to_owned()),
            background_agents: 1,
            ..hook(A, "Stop")
        },
        T0 + Millis(60_000),
    );
    engine.hook_event(
        &HookEvent {
            last_message: Some("Here is the study. It is complete.".to_owned()),
            background_tasks: 1,
            ..hook(A, "Stop")
        },
        T0 + Millis(120_000),
    );
    let line = session(&engine, A, T0 + Millis(120_000)).unwrap();
    assert_eq!(line.state, SessionState::Done);
    assert_eq!(line.since, T0 + Millis(120_000));
    assert_eq!(line.background, 1);
    assert_eq!(line.label, "a fini");
}

#[test]
fn a_session_first_seen_at_an_end_of_turn_with_agents_running_is_busy() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("A search is running.".to_owned()),
            background_agents: 2,
            ..hook(A, "Stop")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Busy);
    assert_eq!(session(&engine, A, T0).unwrap().background, 2);
}

#[test]
fn a_question_at_the_end_of_a_turn_is_asked_even_while_agents_run() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some(
                "The searches are running.\n\nShall I also check the tests?".to_owned(),
            ),
            background_agents: 2,
            ..hook(A, "Stop")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(
        session(&engine, A, T0 + Millis(60_000)).unwrap().state,
        SessionState::Question
    );
}

#[test]
fn the_registry_going_idle_ends_a_turn_kept_busy_by_background_agents() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some("A search is running.".to_owned()),
            background_agents: 1,
            ..hook(A, "Stop")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(
        session(&engine, A, T0 + Millis(60_000)).unwrap().state,
        SessionState::Busy
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(90_000))),
            ..record(A, 111)
        },
        T0 + Millis(90_000),
    );
    assert_eq!(
        session(&engine, A, T0 + Millis(90_000)).unwrap().state,
        SessionState::Done
    );
}

#[test]
fn a_new_prompt_forgets_the_background_tasks_of_the_turn_before() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            background_tasks: 2,
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(1000));
    assert_eq!(
        session(&engine, A, T0 + Millis(1000)).unwrap().label,
        "travaille"
    );
}

#[test]
fn a_new_prompt_while_agents_still_run_goes_back_to_plain_working() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some("Two searches are running.".to_owned()),
            background_agents: 2,
            ..hook(A, "Stop")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(
        session(&engine, A, T0 + Millis(60_000)).unwrap().label,
        "travaille · 2 en fond"
    );
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(90_000));
    let line = session(&engine, A, T0 + Millis(90_000)).unwrap();
    assert_eq!(line.state, SessionState::Busy);
    assert_eq!(line.label, "travaille");
    assert_eq!(line.background, 0);
    assert_eq!(line.since, T0);
}
