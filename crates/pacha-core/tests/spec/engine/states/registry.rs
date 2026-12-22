use crate::engine::{A, B, T0, hook, new_engine, record, session, stamp};
use pacha_core::engine::SessionState;
use pacha_core::reader::{HookEvent, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_registry_record_creates_an_untracked_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    assert!(!session(&engine, A, T0).unwrap().tracked);
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Idle);
    assert_eq!(
        session(&engine, A, T0).unwrap().name,
        "test",
        "the folder, without the registry number"
    );
}

#[test]
fn a_session_event_makes_the_session_tracked() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(10));
    assert!(session(&engine, A, T0).unwrap().tracked);
}

#[test]
fn the_registry_going_back_to_busy_lifts_a_permission_wait() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(5000))),
            ..record(A, 111)
        },
        T0 + Millis(5000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Busy);
}

#[test]
fn a_registry_record_older_than_the_current_state_is_ignored() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0 - Millis(30_000))),
            ..record(A, 111)
        },
        T0 + Millis(100),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
}

#[test]
fn the_registry_going_idle_without_an_end_event_gives_a_done_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0 - Millis(1000))),
            ..record(A, 111)
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(60_000))),
            ..record(A, 111)
        },
        T0 + Millis(60_000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
}

#[test]
fn the_end_event_that_follows_the_registry_completes_the_session_without_changing_its_date() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0 - Millis(1000))),
            ..record(A, 111)
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(60_000))),
            ..record(A, 111)
        },
        T0 + Millis(60_000),
    );
    engine.hook_event(
        &HookEvent {
            last_message: Some("Everything is green.".to_owned()),
            ..hook(A, "Stop")
        },
        T0 + Millis(60_020),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().detail,
        "Everything is green."
    );
    assert_eq!(session(&engine, A, T0).unwrap().since, T0 + Millis(60_000));
}

#[test]
fn the_first_idle_record_dates_the_session_from_its_last_status_change() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 - Millis(7_200_000))),
            ..record(A, 111)
        },
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Idle);
    assert_eq!(
        session(&engine, A, T0).unwrap().since,
        T0 - Millis(7_200_000)
    );
}

#[test]
fn the_registry_waiting_on_a_dialog_puts_the_session_waiting_for_an_answer() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Question
    );
}

#[test]
fn the_registry_waiting_on_a_permission_puts_the_session_waiting_for_permission() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("permission prompt".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Permission
    );
}

#[test]
fn the_waiting_registry_does_not_downgrade_a_known_permission_to_a_plain_question() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(20))),
            ..record(A, 111)
        },
        T0 + Millis(20),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Permission
    );
    assert_eq!(session(&engine, A, T0).unwrap().detail, "Bash : ls");
}

#[test]
fn an_unknown_registry_status_does_not_change_the_state() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("future-status".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(1000))),
            ..record(A, 111)
        },
        T0 + Millis(1000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Busy);
}

#[test]
fn a_new_session_id_for_the_same_process_replaces_the_old_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.registry_record(&record(B, 111), T0 + Millis(1000));
    assert_eq!(session(&engine, A, T0), None);
    assert!(session(&engine, B, T0).is_some());
}

#[test]
fn the_registry_record_going_away_removes_the_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.registry_gone(111, T0 + Millis(1000));
    assert_eq!(session(&engine, A, T0), None);
}
