use crate::engine::{A, B, T0, hook, new_engine, record, session, settings, stamp};
use pacha_core::basics;
use pacha_core::engine::Effect;
use pacha_core::ids::SessionId;
use pacha_core::reader::{HookEvent, ProcStat, ProcState, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn the_name_given_by_the_user_wins_over_the_title_which_wins_over_the_folder() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "test");
    engine.hook_event(
        &HookEvent {
            title: Some("Invoice migration".to_owned()),
            ..hook(A, "UserPromptSubmit")
        },
        T0 + Millis(10),
    );
    assert_eq!(session(&engine, A, T0).unwrap().name, "Invoice migration");
    engine.registry_record(
        &RegistryEntry {
            name: Some("invoices".to_owned()),
            name_source: Some("user".to_owned()),
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(20))),
            ..record(A, 111)
        },
        T0 + Millis(20),
    );
    assert_eq!(session(&engine, A, T0).unwrap().name, "invoices");
}

#[test]
fn without_registry_or_title_the_session_is_named_after_its_folder() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "test");
}

#[test]
fn a_title_that_is_too_long_is_cut() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            title: Some("A title that is really much too long to fit in a cat bubble".to_owned()),
            ..hook(A, "UserPromptSubmit")
        },
        T0,
    );
    let name = session(&engine, A, T0).unwrap().name;
    assert!(basics::utf16_len(&name) <= 32, "{name}");
}

#[test]
fn a_suspended_session_is_marked_then_unmarked_when_it_resumes() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.process_info(
        111,
        Some(&ProcStat {
            state: ProcState::Stopped,
            start_time: "1000".to_owned(),
            ppid: Some(1.0),
        }),
        T0 + Millis(10),
    );
    assert!(session(&engine, A, T0).unwrap().suspended);
    engine.process_info(
        111,
        Some(&ProcStat {
            state: ProcState::Running,
            start_time: "1000".to_owned(),
            ppid: Some(1.0),
        }),
        T0 + Millis(20),
    );
    assert!(!session(&engine, A, T0).unwrap().suspended);
}

#[test]
fn a_vanished_process_removes_the_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.process_info(
        111,
        Some(&ProcStat {
            state: ProcState::Missing,
            start_time: String::new(),
            ppid: None,
        }),
        T0 + Millis(10),
    );
    assert_eq!(session(&engine, A, T0), None);
}

#[test]
fn a_process_id_reused_by_another_program_is_treated_as_gone() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.process_info(
        111,
        Some(&ProcStat {
            state: ProcState::Running,
            start_time: "9999".to_owned(),
            ppid: Some(1.0),
        }),
        T0 + Millis(10),
    );
    assert_eq!(session(&engine, A, T0), None);
}

#[test]
fn a_new_registry_record_asks_for_a_process_check() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    assert!(
        engine
            .drain_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::CheckProcess { pid: 111 }))
    );
}

#[test]
fn an_end_of_turn_asks_for_the_status_line_of_the_session_to_be_read() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    assert!(
        engine
            .drain_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::ReadStatus { session_id } if session_id == A))
    );
}

#[test]
fn the_registry_scan_has_the_process_of_each_kept_session_checked_again() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.drain_effects();
    engine.registry_sync(&[111], T0 + Millis(1000));
    assert!(
        engine
            .drain_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::CheckProcess { pid: 111 }))
    );
}

#[test]
fn the_registry_scan_removes_a_session_with_no_known_process_and_silent_for_a_long_time() {
    let rest = settings(json!({})).done_rest_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0 + rest);
    engine.registry_sync(&[], T0 + rest + Millis(60_000));
    let ids: Vec<SessionId> = engine
        .view(T0 + rest + Millis(60_000))
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, [B]);
}
