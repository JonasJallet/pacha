use super::bubbles::{busy, waiting};
use super::hooks::notification;
use super::turns::process;
use super::{A, B, T0, hook, idle_since, new_engine, record, settings, stop};
use pacha_core::engine::{Engine, Entry, LoggedState};
use pacha_core::reader::{HookEvent, ProcState};
use pacha_core::time::Millis;
use serde_json::json;

const NEXT: Millis = Millis(T0.0 + 1);

type Case = (&'static str, LoggedState, Millis, fn(&mut Engine));

fn check(cases: &[Case]) {
    for (row, &(why, state, at, run)) in cases.iter().enumerate() {
        let mut engine = new_engine(json!({}));
        run(&mut engine);
        let last = engine
            .journal()
            .iter()
            .rfind(|entry| matches!(entry, Entry::State { .. }));
        let expected = Entry::State {
            at,
            session: A.to_owned(),
            state,
            why,
        };
        assert_eq!(last, Some(&expected), "row {row}");
    }
}

#[test]
fn the_journal_says_which_event_changed_a_state() {
    check(&[
        ("prompt submitted", LoggedState::Busy, T0, |engine| {
            engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
        }),
        ("notification", LoggedState::Permission, T0, |engine| {
            engine.hook_event(&notification("permission_prompt"), T0);
        }),
        ("notification", LoggedState::Question, T0, |engine| {
            engine.hook_event(&notification("agent_needs_input"), T0);
        }),
        ("idle notification", LoggedState::Done, NEXT, |engine| {
            engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
            engine.hook_event(&notification("idle_prompt"), NEXT);
        }),
        (
            "end of turn, agents still running",
            LoggedState::Busy,
            T0,
            |engine| {
                let agents = HookEvent {
                    background_agents: 1,
                    ..hook(A, "Stop")
                };
                engine.hook_event(&agents, T0);
            },
        ),
        ("stopped on an error", LoggedState::Failed, T0, |engine| {
            engine.hook_event(&hook(A, "StopFailure"), T0);
        }),
    ]);
}

#[test]
fn the_journal_says_which_record_changed_a_state() {
    let before = T0 - Millis(1);
    check(&[
        ("registry", LoggedState::Busy, before, |engine| {
            engine.registry_record(&busy(A, 111, T0 - Millis(1)), T0);
        }),
        ("registry", LoggedState::Question, before, |engine| {
            engine.registry_record(&waiting(A, 111, T0 - Millis(1)), T0);
        }),
        ("registry", LoggedState::Busy, NEXT, |engine| {
            engine.hook_event(&stop(A, "Done."), T0);
            engine.registry_record(&busy(A, 111, NEXT), NEXT + Millis(1));
        }),
        ("registry", LoggedState::Question, NEXT, |engine| {
            engine.hook_event(&stop(A, "Done."), T0);
            engine.registry_record(&waiting(A, 111, NEXT), NEXT + Millis(1));
        }),
        ("registry", LoggedState::Done, NEXT, |engine| {
            engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
            engine.registry_record(&idle_since(A, 111, NEXT), NEXT + Millis(1));
        }),
    ]);
}

#[test]
fn the_journal_says_why_a_session_is_gone() {
    let replaced = "session replaced under the same pid";
    let silent = T0 + settings(json!({})).done_rest_ms + Millis(1);
    check(&[
        (replaced, LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.registry_record(&record(B, 111), NEXT);
        }),
        ("registry record gone", LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.registry_gone(111, NEXT);
        }),
        (
            "missing from the registry scan",
            LoggedState::Gone,
            NEXT,
            |engine| {
                engine.registry_record(&record(A, 111), T0);
                engine.registry_sync(&[], NEXT);
            },
        ),
        (
            "no known pid and silent",
            LoggedState::Gone,
            silent,
            |engine| {
                engine.hook_event(&hook(A, "SessionStart"), T0);
                let silence = settings(json!({})).done_rest_ms + Millis(1);
                engine.registry_sync(&[], T0 + silence);
            },
        ),
        ("program gone", LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.process_info(111, Some(&process(ProcState::Missing, "")), NEXT);
        }),
        ("pid reused", LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.process_info(111, Some(&process(ProcState::Missing, "2000")), NEXT);
        }),
        ("pid reused", LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.process_info(111, Some(&process(ProcState::Running, "2000")), NEXT);
        }),
        ("pid reused", LoggedState::Gone, NEXT, |engine| {
            engine.registry_record(&record(A, 111), T0);
            engine.process_info(111, Some(&process(ProcState::Stopped, "2000")), NEXT);
        }),
    ]);
}
