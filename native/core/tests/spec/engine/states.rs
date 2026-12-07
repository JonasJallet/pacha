use super::{A, B, C, T0, advance, hook, new_engine, record, session, settings, stamp};
use pacha_core::engine::{Action, Badge, BadgeTone, Effect, SessionState};
use pacha_core::js;
use pacha_core::reader::{HookEvent, ProcStat, ProcState, RegistryEntry};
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
    assert!(js::utf16_len(&name) <= 32, "{name}");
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
            session_id: A.to_owned(),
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
            session_id: A.to_owned(),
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
    let mut ids: Vec<String> = engine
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
    let ids: Vec<String> = engine
        .view(T0 + rest + Millis(60_000))
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, [B]);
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
    let ids: Vec<String> = engine
        .view(T0 + Millis(1000))
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, ["s000"]);
}
