use crate::engine::{A, T0, hook, new_engine, session};
use pacha_core::engine::SessionState;
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_permission_request_puts_the_session_on_hold_with_the_tool_and_the_command() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "npm run build".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Permission
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Bash : npm run build"
    );
}

#[test]
fn the_tool_of_a_permission_request_is_told_exactly() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("mcp__x\u{a0}: y".to_owned()),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().detail, "mcp__x‹U+00A0›: y");
}

#[test]
fn a_permission_notification_is_enough_without_a_prior_request() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            notification_type: Some("permission_prompt".to_owned()),
            message: Some("Claude needs your permission to use Bash".to_owned()),
            ..hook(A, "Notification")
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Permission
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Claude needs your permission to use Bash"
    );
}

#[test]
fn the_notification_that_follows_a_permission_request_does_not_replace_its_detail() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "npm run build".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    engine.hook_event(
        &HookEvent {
            notification_type: Some("permission_prompt".to_owned()),
            message: Some("Claude needs your permission".to_owned()),
            ..hook(A, "Notification")
        },
        T0 + Millis(50),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Bash : npm run build"
    );
    assert_eq!(session(&engine, A, T0).unwrap().since, T0);
}

#[test]
fn a_dialog_notification_puts_the_session_waiting_for_an_answer() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            notification_type: Some("elicitation_dialog".to_owned()),
            message: Some("Which environment?".to_owned()),
            ..hook(A, "Notification")
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Question
    );
}

#[test]
fn an_idle_notification_on_a_session_thought_busy_marks_it_done() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            notification_type: Some("idle_prompt".to_owned()),
            message: Some("Claude is waiting for your input".to_owned()),
            ..hook(A, "Notification")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
}

#[test]
fn a_stop_on_an_error_gives_the_failed_state_and_its_reason_in_plain_words() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            error: Some("rate_limit".to_owned()),
            error_details: Some("429".to_owned()),
            ..hook(A, "StopFailure")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Failed);
    assert_eq!(session(&engine, A, T0).unwrap().detail, "quota atteint");
}

#[test]
fn an_unknown_stop_reason_stays_readable() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            error: Some("new_code".to_owned()),
            ..hook(A, "StopFailure")
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().detail, "erreur inconnue");
}

#[test]
fn the_session_end_removes_the_session() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            reason: Some("prompt_input_exit".to_owned()),
            ..hook(A, "SessionEnd")
        },
        T0 + Millis(1000),
    );
    assert_eq!(session(&engine, A, T0), None);
}

#[test]
fn an_unknown_event_does_not_change_the_state() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(&hook(A, "FutureEvent"), T0 + Millis(10));
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Busy);
}
