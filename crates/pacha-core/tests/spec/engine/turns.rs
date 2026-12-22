use super::{
    A, B, C, T0, advance, bash, bubbles, hook, new_engine, quiet, record, reminders, session,
    settings, stop,
};
use pacha_core::engine::{Action, Command, Effect, SessionState, Stats};
use pacha_core::reader::{HookEvent, ProcStat, ProcState, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

pub(super) fn process(state: ProcState, start_time: &str) -> ProcStat {
    ProcStat {
        state,
        start_time: start_time.to_owned(),
        ppid: Some(1.0),
    }
}

#[test]
fn a_second_permission_request_for_another_tool_is_a_new_wait() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&bash(A, "npm test"), T0);
    advance(&mut engine, T0 + Millis(1000));
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(2000),
    );
    engine.hook_event(
        &HookEvent {
            tool: Some("Edit".to_owned()),
            tool_detail: "src/main.rs".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0 + Millis(4000),
    );
    let line = session(&engine, A, T0 + Millis(4000)).unwrap();
    assert_eq!(line.state, SessionState::Permission);
    assert_eq!(line.since, T0 + Millis(4000));
    assert!(!line.seen);
    assert_eq!(line.detail, "Edit : src/main.rs");
    let shown = bubbles(&advance(&mut engine, T0 + Millis(4700)));
    assert_eq!(shown.len(), 1);
    assert_eq!(
        shown[0].lines,
        [
            "Excuse-moi, test attend ton feu vert.",
            "« Edit : src/main.rs »"
        ]
    );
}

#[test]
fn the_journal_records_skipped_seen_uncertain_and_suspended() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&bash(A, "npm test"), T0);
    engine.registry_record(&record(C, 333), T0);
    engine.hook_event(&stop(B, "Done."), T0);
    engine.process_info(
        333,
        Some(&process(ProcState::Stopped, "1000")),
        T0 + Millis(100),
    );
    engine.action(
        &Action::Seen {
            session_id: B.to_owned(),
        },
        T0 + Millis(200),
    );
    engine.hook_event(&hook(B, "SessionEnd"), T0 + Millis(300));
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0 + Millis(400));
    advance(&mut engine, T0 + settings(reminders()).stale_ms);
    let at = 1_800_000_000_000_i64;
    assert_eq!(
        serde_json::to_value(engine.journal()).unwrap(),
        json!([
            {"what": "state", "at": at, "session": A, "state": "permission", "why": "permission request"},
            {"what": "state", "at": at, "session": B, "state": "done", "why": "end of turn"},
            {"what": "state", "at": at + 100, "session": C, "state": "suspended", "why": "program stopped"},
            {"what": "seen", "at": at + 200, "session": B},
            {"what": "state", "at": at + 300, "session": B, "state": "gone", "why": "session ended"},
            {"what": "skipped", "at": at + 400, "session": B, "why": "event after the session ended"},
            {"what": "bubble", "at": at + 700, "kind": "permission", "session": A, "stage": 0},
            {"what": "bubble", "at": at + 12_005, "kind": "suspended", "session": C, "stage": 0},
            {"what": "skipped", "at": at + 120_700, "kind": "permission", "session": A, "why": "unconfirmed wait"},
            {"what": "state", "at": at + 600_000, "session": A, "state": "uncertain", "why": "unconfirmed wait"}
        ])
    );
}

#[test]
fn an_end_of_turn_coming_to_rest_keeps_its_start_time() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, T0 + defaults.done_rest_ms);
    let line = session(&engine, A, T0 + defaults.done_rest_ms).unwrap();
    assert_eq!(line.state, SessionState::Idle);
    assert_eq!(line.since, T0);
    assert_eq!(line.since_text, "30 min");
    assert_eq!(engine.next_deadline(), Some(T0 + defaults.forgotten_ms));
}

#[test]
fn a_record_without_a_start_time_forgets_the_previous_one() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.registry_record(
        &RegistryEntry {
            proc_start: None,
            ..record(A, 111)
        },
        T0 + Millis(1000),
    );
    engine.drain_effects();
    assert_eq!(engine.snapshot().sessions[0].proc_start, None);
    engine.process_info(
        111,
        Some(&process(ProcState::Running, "2000")),
        T0 + Millis(2000),
    );
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert_eq!(engine.view(T0 + Millis(2000)).sessions.len(), 1);
}

#[test]
fn the_counters_follow_events_registry_bubbles_and_sessions() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    for _ in 0..4 {
        engine.registry_record(&record(B, 222), T0);
    }
    engine.hook_event(&bash(A, "npm test"), T0);
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0);
    engine.hook_event(&stop(B, "Done."), T0 + Millis(100));
    advance(&mut engine, T0 + Millis(30_000));
    engine.set_environment(&quiet(true), T0 + Millis(30_000));
    let at = T0 + Millis(31_000);
    engine.hook_event(&hook(C, "UserPromptSubmit"), at);
    engine.hook_event(&bash(C, "git push"), at);
    engine.hook_event(&hook(C, "Unknown"), at);
    engine.hook_event(&hook(C, "Unknown"), at);
    for command in [Command::Hello, Command::Test, Command::Sick] {
        engine.command(command, &[], at);
    }
    advance(&mut engine, T0 + Millis(40_000));
    assert_eq!(
        engine.stats(),
        Stats {
            events: 7,
            registry: 5,
            bubbles_shown: 2,
            bubbles_muted: 4,
            sessions: 3,
            notices: 1,
        }
    );
}
