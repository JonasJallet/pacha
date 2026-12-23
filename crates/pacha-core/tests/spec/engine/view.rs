use super::{
    A, B, T0, bash, discreet, hook, new_engine, record, reminding, session, sick, stamp, status,
    stop, utc,
};
use pacha_core::engine::{Action, Badge, BadgeTone, Engine, EnvironmentChange, Mood, Pose};
use pacha_core::ids::{Nickname, SessionId};
use pacha_core::reader::{HookEvent, ProcStat, ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use serde_json::json;

pub(super) fn ids(engine: &Engine, at: Millis) -> Vec<SessionId> {
    engine
        .view(at)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect()
}

#[test]
fn among_the_waiting_sessions_the_oldest_comes_first() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&bash(A, "ls"), T0 + Millis(5000));
    engine.hook_event(&bash(B, "ls"), T0);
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
    engine.hook_event(&bash(A, "ls"), T0);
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
    engine.hook_event(&stop(A, "Done."), T0);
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
    engine.hook_event(&stop(A, "Done."), T0);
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
    engine.hook_event(&bash(A, "ls"), T0);
    engine.action(
        &Action::Seen {
            session_id: A.into(),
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
    engine.hook_event(&bash(A, "ls"), T0);
    engine.hook_event(&stop(B, "Done."), T0);
    engine.action(&Action::SeenAll, T0 + Millis(1000));
    assert_eq!(engine.view(T0 + Millis(1000)).badge, None);
}

#[test]
fn each_panel_line_gives_the_state_and_since_when() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&bash(A, "ls"), T0);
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
    engine.hook_event(&bash(A, "ls"), T0);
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
fn the_board_writes_out_names_and_keeps_the_nickname() {
    let mut engine = new_engine(json!({}));
    let event = HookEvent {
        cwd: Some("/home/x/\u{202e}d".to_owned()),
        ..bash(A, "\u{61c}")
    };
    engine.hook_event(&event, T0);
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.name, "‹U+202E›d");
    engine.set_nickname(&A.into(), Nickname::read("a\u{5d0}"));
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.name, "a‹U+05D0›");
    assert_eq!(
        line.nickname.as_ref().map(Nickname::as_str),
        Some("a\u{5d0}")
    );
    assert_eq!(line.folder, "‹U+202E›d");
    assert_eq!(line.detail, "Bash : ‹U+061C›");
    engine.set_environment(&discreet(true), T0);
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.name, "‹U+202E›d");
}

#[test]
fn a_name_is_written_out_before_it_is_cut() {
    let mut engine = new_engine(json!({}));
    let event = HookEvent {
        cwd: Some(format!("/home/x/{}\u{202e}", "x".repeat(31))),
        ..hook(A, "UserPromptSubmit")
    };
    engine.hook_event(&event, T0);
    let cut = format!("{}…", "x".repeat(31));
    assert_eq!(session(&engine, A, T0).unwrap().name, cut);
    engine.set_environment(&discreet(true), T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, cut);
}

#[test]
fn the_mood_rises_with_the_number_of_reminders() {
    let mut engine = new_engine(reminding(&[1000, 2000], &[], &[]));
    engine.hook_event(&bash(A, "ls"), T0);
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
    engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(800));
    engine.tick(T0 + Millis(2100));
    assert_eq!(engine.view(T0 + Millis(2100)).mood, Mood::Insisting);
}

#[test]
fn the_sick_cat_shows_it_whatever_else_happens() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&sick(true), T0);
    let view = engine.view(T0);
    assert_eq!(view.mood, Mood::Sick);
    assert_eq!(view.pose, Pose::Peek);
}
