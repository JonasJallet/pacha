use super::{A, B, C, T0, hook, new_engine, record, session, stamp, status, utc};
use pacha_core::engine::{Action, Badge, BadgeTone, Engine, EnvironmentChange, Mood, Pose};
use pacha_core::reader::{HookEvent, ProcStat, ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use serde_json::json;

fn permission(session_id: &str) -> HookEvent {
    HookEvent {
        tool: Some("Bash".to_owned()),
        tool_detail: "ls".to_owned(),
        ..hook(session_id, "PermissionRequest")
    }
}

fn done(session_id: &str) -> HookEvent {
    HookEvent {
        last_message: Some("Done.".to_owned()),
        ..hook(session_id, "Stop")
    }
}

fn ids(engine: &Engine, at: Millis) -> Vec<String> {
    engine
        .view(at)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect()
}

#[test]
fn the_panel_lists_first_what_waits_for_an_answer_then_what_is_working_then_what_is_idle() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0);
    engine.hook_event(&permission(C), T0);
    assert_eq!(ids(&engine, T0), [C, B, A]);
}

#[test]
fn among_the_waiting_sessions_the_oldest_comes_first() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0 + Millis(5000));
    engine.hook_event(&permission(B), T0);
    assert_eq!(ids(&engine, T0 + Millis(6000)), [B, A]);
}

#[test]
fn when_everything_is_idle_the_cat_is_hidden_and_has_no_badge() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    let view = engine.view(T0);
    assert_eq!(view.pose, Pose::Hidden);
    assert_eq!(view.badge, None);
    assert_eq!(view.mood, Mood::Calm);
}

#[test]
fn a_waiting_session_puts_the_cat_on_the_lookout_with_an_urgent_badge() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let view = engine.view(T0);
    assert_eq!(view.pose, Pose::Peek);
    assert_eq!(
        view.badge,
        Some(Badge {
            count: 1,
            tone: BadgeTone::Urgent
        })
    );
    assert_eq!(view.mood, Mood::Waiting);
}

#[test]
fn a_done_session_not_yet_seen_gives_an_info_badge() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&done(A), T0);
    assert_eq!(
        engine.view(T0).badge,
        Some(Badge {
            count: 1,
            tone: BadgeTone::Info
        })
    );
}

#[test]
fn the_badge_counts_what_waits_and_what_is_done_together_in_the_most_urgent_tone() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&done(A), T0);
    engine.hook_event(
        &HookEvent {
            error: Some("server_error".to_owned()),
            ..hook(B, "StopFailure")
        },
        T0,
    );
    assert_eq!(
        engine.view(T0).badge,
        Some(Badge {
            count: 2,
            tone: BadgeTone::Urgent
        })
    );
}

#[test]
fn a_seen_session_no_longer_counts_in_the_badge() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(1000),
    );
    let view = engine.view(T0 + Millis(1000));
    assert_eq!(view.badge, None);
    assert_eq!(view.pose, Pose::Hidden);
}

#[test]
fn marking_everything_as_seen_empties_the_badge() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&done(B), T0);
    engine.action(&Action::SeenAll, T0 + Millis(1000));
    assert_eq!(engine.view(T0 + Millis(1000)).badge, None);
}

#[test]
fn each_panel_line_gives_the_state_and_since_when() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let line = session(&engine, A, T0 + Millis(3 * 60_000)).unwrap();
    assert_eq!(line.label, "attend ta permission");
    assert_eq!(line.since_text, "3 min");
}

#[test]
fn an_untracked_session_says_so_in_its_label() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            status: Some("busy".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    assert_eq!(
        session(&engine, A, T0).unwrap().label,
        "travaille (non suivie)"
    );
}

#[test]
fn a_suspended_session_says_so_in_its_label() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.process_info(
        111,
        Some(&ProcStat {
            state: ProcState::Stopped,
            start_time: "1000".to_owned(),
            ppid: Some(1.0),
        }),
        T0,
    );
    assert!(
        session(&engine, A, T0)
            .unwrap()
            .label
            .starts_with("suspendue")
    );
}

#[test]
fn a_permission_that_became_uncertain_changes_its_label_and_leaves_the_badge() {
    let mut engine = new_engine(json!({"staleMs": 1000}));
    engine.hook_event(&permission(A), T0);
    engine.tick(T0 + Millis(1001));
    let view = engine.view(T0 + Millis(1001));
    assert_eq!(view.sessions[0].label, "attendait une permission ?");
    assert_eq!(view.badge, None);
}

#[test]
fn the_context_read_from_the_status_line_appears_on_the_session_line() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(
        Some(&Status {
            context_pct: Some(43.2),
            cost: Some(1.5),
            ..status(A)
        }),
        &utc,
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().context_pct, Some(43.0));
}

#[test]
fn the_session_name_from_the_status_line_serves_as_the_title() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(
        Some(&Status {
            session_name: Some("Invoice migration".to_owned()),
            ..status(A)
        }),
        &utc,
        T0,
    );
    assert_eq!(session(&engine, A, T0).unwrap().name, "Invoice migration");
}

#[test]
fn in_discreet_mode_the_panel_shows_the_folder_and_no_detail() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(
        &HookEvent {
            title: Some("Invoice migration".to_owned()),
            last_message: Some("Everything is green.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    engine.set_environment(
        &EnvironmentChange {
            discreet: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.name, "test");
    assert_eq!(line.detail, "");
}

#[test]
fn the_mood_rises_with_the_number_of_reminders() {
    let mut engine = new_engine(json!({
        "remind": {"permission": [1000, 2000], "question": [], "failed": []}
    }));
    engine.hook_event(&permission(A), T0);
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0)),
            ..record(A, 111)
        },
        T0,
    );
    engine.tick(T0 + Millis(700));
    assert_eq!(engine.view(T0 + Millis(700)).mood, Mood::Waiting);
    engine.action(&Action::BubbleClosed, T0 + Millis(800));
    engine.tick(T0 + Millis(2100));
    assert_eq!(engine.view(T0 + Millis(2100)).mood, Mood::Insisting);
}

#[test]
fn the_sick_cat_shows_it_whatever_else_happens() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(
        &EnvironmentChange {
            sick: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    let view = engine.view(T0);
    assert_eq!(view.mood, Mood::Sick);
    assert_eq!(view.pose, Pose::Peek);
}
