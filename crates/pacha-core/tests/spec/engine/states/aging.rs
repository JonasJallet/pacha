use crate::engine::{A, B, C, T0, advance, hook, new_engine, record, session, settings, stamp};
use pacha_core::engine::{Action, Badge, BadgeTone, Effect, SessionState};
use pacha_core::ids::SessionId;
use pacha_core::reader::{HookEvent, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_done_session_goes_back_to_idle_after_the_set_delay() {
    let rest = settings(json!({})).done_rest_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    advance(&mut engine, T0 + rest + Millis(1));
    assert_eq!(
        session(&engine, A, T0 + rest + Millis(1)).unwrap().state,
        SessionState::Idle
    );
}

#[test]
fn marking_a_done_session_as_seen_makes_it_idle() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.action(
        &Action::Seen {
            session_id: A.into(),
        },
        T0 + Millis(1000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Idle);
}

#[test]
fn marking_a_permission_as_seen_keeps_it_waiting_but_seen() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    engine.action(
        &Action::Seen {
            session_id: A.into(),
        },
        T0 + Millis(1000),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Permission
    );
    assert!(session(&engine, A, T0).unwrap().seen);
}

#[test]
fn a_permission_that_nothing_confirms_becomes_uncertain_after_the_delay() {
    let stale = settings(json!({})).stale_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    advance(&mut engine, T0 + stale + Millis(1));
    assert!(
        session(&engine, A, T0 + stale + Millis(1))
            .unwrap()
            .uncertain
    );
}

#[test]
fn a_permission_confirmed_by_the_registry_does_not_become_uncertain() {
    let stale = settings(json!({})).stale_ms;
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
            status_updated_at: Some(stamp(T0 + Millis(30))),
            ..record(A, 111)
        },
        T0 + Millis(30),
    );
    advance(&mut engine, T0 + stale + Millis(1));
    assert!(
        !session(&engine, A, T0 + stale + Millis(1))
            .unwrap()
            .uncertain
    );
}

#[test]
fn three_sessions_stay_separate() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(B, "Stop")
        },
        T0,
    );
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(C, "PermissionRequest")
        },
        T0,
    );
    assert_eq!(
        [
            SessionState::Busy,
            SessionState::Done,
            SessionState::Permission
        ],
        [A, B, C].map(|id| session(&engine, id, T0).unwrap().state)
    );
}

#[test]
fn after_a_registry_scan_sessions_whose_record_is_gone_are_removed() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.registry_record(&record(B, 222), T0);
    engine.hook_event(&hook(C, "UserPromptSubmit"), T0);
    engine.registry_sync(&[222], T0 + Millis(1000));
    let mut ids: Vec<SessionId> = engine
        .view(T0 + Millis(1000))
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [B, C]);
}

#[test]
fn a_refresh_request_checks_each_process_and_rereads_each_status_line() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0);
    engine.drain_effects();
    engine.request_refresh(T0 + Millis(1000));
    let effects = engine.drain_effects();
    let pids: Vec<u64> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::CheckProcess { pid } => Some(*pid),
            _ => None,
        })
        .collect();
    assert_eq!(pids, [111]);
    let mut ids: Vec<&str> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::ReadStatus { session_id } => Some(session_id.as_str()),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [A, B]);
}

#[test]
fn the_idle_registry_does_not_downgrade_an_end_of_turn_that_asks_a_question() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Shall we go on?".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(300))),
            ..record(A, 111)
        },
        T0 + Millis(300),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Question
    );
    assert_eq!(session(&engine, A, T0).unwrap().detail, "Shall we go on?");
}

#[test]
fn for_an_untracked_session_the_idle_registry_ends_a_wait() {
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
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(5000))),
            ..record(A, 111)
        },
        T0 + Millis(5000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
}

#[test]
fn a_truncated_end_of_turn_keeps_the_known_number_of_background_tasks() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("The build is running.".to_owned()),
            background_tasks: 2,
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(1000));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Again.".to_owned()),
            background_tasks: 3,
            ..hook(A, "Stop")
        },
        T0 + Millis(2000),
    );
    engine.hook_event(
        &HookEvent {
            partial: true,
            ..hook(A, "Stop")
        },
        T0 + Millis(2100),
    );
    assert_eq!(session(&engine, A, T0).unwrap().background, 3);
}

#[test]
fn a_refused_permission_idle_registry_no_end_of_turn_is_no_longer_waiting() {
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
            status_updated_at: Some(stamp(T0 + Millis(10))),
            ..record(A, 111)
        },
        T0 + Millis(10),
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(20_000))),
            ..record(A, 111)
        },
        T0 + Millis(20_000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
    assert_eq!(
        engine
            .view(T0 + Millis(20_000))
            .badge
            .map(|badge| badge.tone),
        Some(BadgeTone::Info)
    );
}

#[test]
fn a_question_confirmed_by_the_registry_then_cancelled_is_no_longer_waiting() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("input needed".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(1000))),
            ..record(A, 111)
        },
        T0 + Millis(1000),
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().state,
        SessionState::Question
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("idle".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(20_000))),
            ..record(A, 111)
        },
        T0 + Millis(20_000),
    );
    assert_eq!(session(&engine, A, T0).unwrap().state, SessionState::Done);
}

#[test]
fn a_permission_that_became_uncertain_is_certain_again_when_the_registry_confirms_it() {
    let stale = settings(json!({})).stale_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "ls".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    engine.tick(T0 + stale + Millis(1000));
    assert!(
        session(&engine, A, T0 + stale + Millis(1000))
            .unwrap()
            .uncertain
    );
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(50))),
            ..record(A, 111)
        },
        T0 + stale + Millis(2000),
    );
    let view = engine.view(T0 + stale + Millis(2000));
    assert!(!view.sessions[0].uncertain);
    assert_eq!(
        view.badge,
        Some(Badge {
            count: 1,
            tone: BadgeTone::Urgent
        })
    );
}

#[test]
fn the_memory_of_ended_sessions_keeps_the_last_hundred() {
    let mut engine = new_engine(json!({}));
    for index in 0..=100 {
        engine.hook_event(&hook(&format!("s{index:03}"), "SessionEnd"), T0);
    }
    engine.hook_event(&hook("s000", "UserPromptSubmit"), T0 + Millis(1000));
    engine.hook_event(&hook("s001", "UserPromptSubmit"), T0 + Millis(1000));
    let ids: Vec<SessionId> = engine
        .view(T0 + Millis(1000))
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, ["s000"]);
}
