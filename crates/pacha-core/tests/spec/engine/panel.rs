use super::answers::confirmed;
use super::bubbles::{busy, waiting};
use super::notices::D;
use super::queue::restored_as_seen;
use super::quota::rate_limit;
use super::reset_times::{feed_five_hour, feed_seven_day};
use super::turns::process;
use super::usage::feed_context;
use super::view::ids;
use super::{
    A, B, C, T0, advance, hook, idle_since, new_engine, permission, record, reminding, session,
    sick, speaking, stop,
};
use pacha_core::engine::{Engine, Mood, QuotaLine};
use pacha_core::reader::{HookEvent, ProcState, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::{Value, json};

fn without_labels(overrides: Value) -> Engine {
    speaking(
        |table| {
            table.insert("labels".to_owned(), json!({}));
        },
        overrides,
    )
}

fn label(engine: &Engine, session_id: &str, at: Millis) -> Option<String> {
    session(engine, session_id, at).map(|line| line.label)
}

#[test]
fn a_failure_shows_the_error_face_even_beside_an_end_of_turn() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    engine.hook_event(&stop(B, "Done."), T0);
    assert_eq!(engine.view(T0).mood, Mood::Error);
}

#[test]
fn the_mood_follows_the_session_reminded_the_most_and_not_the_last_one() {
    let mut engine = new_engine(reminding(&[1000], &[], &[]));
    engine.registry_record(&confirmed(A, 101, T0), T0);
    let at = T0 + Millis(20_000);
    advance(&mut engine, at);
    engine.registry_record(&waiting(B, 102, at), at);
    assert_eq!(engine.view(at).mood, Mood::Insisting);
}

#[test]
fn past_the_third_reminder_the_cat_still_shouts() {
    let mut engine = new_engine(reminding(&[1000, 2000, 3000], &[], &[]));
    engine.registry_record(&confirmed(A, 101, T0), T0);
    let moods = [700, 11_105, 72_305, 133_505].map(|after| {
        let at = T0 + Millis(after);
        advance(&mut engine, at);
        engine.view(at).mood
    });
    assert_eq!(
        moods,
        [
            Mood::Waiting,
            Mood::Insisting,
            Mood::Shouting,
            Mood::Shouting
        ]
    );
}

#[test]
fn a_sick_cat_looks_sick_even_when_a_session_waits() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&sick(true), T0);
    engine.hook_event(&permission(A), T0);
    assert_eq!(engine.view(T0).mood, Mood::Sick);
}

#[test]
fn the_panel_ranks_waiting_then_done_then_busy_then_idle() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 101), T0);
    engine.hook_event(&hook(B, "UserPromptSubmit"), T0);
    engine.hook_event(&stop(C, "Done."), T0);
    engine.hook_event(&permission(D), T0);
    let ranks: Vec<_> = engine
        .view(T0)
        .sessions
        .into_iter()
        .map(|line| (line.id, line.rank))
        .collect();
    assert_eq!(
        ranks,
        [(D, 0), (C, 1), (B, 2), (A, 3)].map(|(id, rank)| (id.into(), rank))
    );
}

#[test]
fn done_sessions_go_oldest_first_and_busy_ones_newest_first() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    engine.hook_event(&stop(B, "Done."), T0 - Millis(2000));
    engine.hook_event(&hook(C, "UserPromptSubmit"), T0 - Millis(5000));
    engine.hook_event(&hook(D, "UserPromptSubmit"), T0 - Millis(1000));
    assert_eq!(ids(&engine, T0), [B, A, D, C]);
}

#[test]
fn idle_sessions_go_newest_first() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0 - Millis(2000)), T0);
    engine.registry_record(&idle_since(B, 222, T0 - Millis(1000)), T0);
    assert_eq!(ids(&engine, T0), [B, A]);
}

#[test]
fn a_session_line_keeps_its_folder_and_pid_beside_the_name() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            cwd: Some("/home/x/Dev/other".to_owned()),
            ..record(A, 101)
        },
        T0,
    );
    engine.session_title(&A.into(), "My name", T0);
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.name, "My name");
    assert_eq!(line.folder, "other");
    assert_eq!(line.pid, Some(101));
}

#[test]
fn a_session_line_rounds_the_context_a_half_going_up() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 101), T0);
    feed_context(&mut engine, A, 72.5, T0);
    let line = session(&engine, A, T0).unwrap();
    assert_eq!(line.context_pct, Some(73.0));
}

#[test]
fn a_quota_line_gives_the_rounded_share_the_reset_and_the_time_of_the_reading() {
    let mut engine = new_engine(json!({}));
    let resets_at = T0 + Millis(1000);
    feed_five_hour(&mut engine, 55.5, Some(resets_at), T0);
    feed_seven_day(&mut engine, 80.4, None, T0 + Millis(1));
    let quota = engine.view(T0 + Millis(1)).quota;
    let five_hour = QuotaLine {
        pct: 56.0,
        resets_at: Some(resets_at),
        stale: false,
        at: T0,
    };
    let seven_day = QuotaLine {
        pct: 80.0,
        resets_at: None,
        stale: false,
        at: T0 + Millis(1),
    };
    assert_eq!(quota.five_hour, Some(five_hour));
    assert_eq!(quota.seven_day, Some(seven_day));
}

#[test]
fn a_quota_reading_is_stale_only_after_its_reset() {
    let mut engine = new_engine(json!({}));
    let resets_at = T0 + Millis(1000);
    feed_five_hour(&mut engine, 55.0, Some(resets_at), T0);
    feed_seven_day(&mut engine, 80.0, None, T0);
    let stale = [resets_at, resets_at + Millis(1)].map(|at| {
        let quota = engine.view(at).quota;
        [quota.five_hour, quota.seven_day].map(|line| line.unwrap().stale)
    });
    assert_eq!(stale, [[false, false], [true, false]]);
}

#[test]
fn a_language_without_labels_falls_back_to_the_name_of_each_state() {
    let mut engine = without_labels(json!({}));
    engine.registry_record(&busy(A, 101, T0), T0);
    engine.registry_record(&waiting(B, 102, T0), T0);
    engine.hook_event(&rate_limit(C), T0);
    engine.hook_event(&permission(D), T0);
    assert_eq!(label(&engine, A, T0).as_deref(), Some("busy (not tracked)"));
    assert_eq!(
        label(&engine, B, T0).as_deref(),
        Some("question (not tracked)")
    );
    assert_eq!(label(&engine, C, T0).as_deref(), Some("failed"));
    assert_eq!(label(&engine, D, T0).as_deref(), Some("permission"));
}

#[test]
fn a_language_without_labels_still_tells_done_from_idle() {
    let mut engine = without_labels(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    engine.registry_record(&record(B, 102), T0);
    assert_eq!(label(&engine, A, T0).as_deref(), Some("done"));
    assert_eq!(label(&engine, B, T0).as_deref(), Some("idle (not tracked)"));
}

#[test]
fn a_language_without_labels_keeps_the_state_of_an_uncertain_wait() {
    let mut engine = without_labels(json!({"staleMs": 30_000}));
    engine.hook_event(&permission(A), T0);
    let at = T0 + Millis(30_000);
    engine.tick(at);
    assert_eq!(label(&engine, A, at).as_deref(), Some("permission"));
}

#[test]
fn a_language_without_labels_says_suspended_in_english() {
    let mut engine = without_labels(json!({}));
    engine.registry_record(&record(A, 101), T0);
    engine.process_info(101, Some(&process(ProcState::Stopped, "1000")), T0);
    assert_eq!(
        label(&engine, A, T0).as_deref(),
        Some("suspended (not tracked)")
    );
}

#[test]
fn a_suspended_session_says_so_rather_than_uncertain() {
    let mut engine = new_engine(json!({"staleMs": 30_000}));
    engine.registry_record(&busy(A, 101, T0 - Millis(5)), T0);
    engine.hook_event(&permission(A), T0);
    let at = T0 + Millis(30_000);
    engine.tick(at);
    engine.process_info(101, Some(&process(ProcState::Stopped, "1000")), at);
    let line = session(&engine, A, at).unwrap();
    assert!(line.uncertain);
    assert_eq!(line.label, "suspendue");
}

#[test]
fn one_agent_in_the_background_is_told_in_the_label() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            background_tasks: 1,
            background_agents: 1,
            ..stop(A, "Done.")
        },
        T0,
    );
    assert_eq!(
        label(&engine, A, T0).as_deref(),
        Some("travaille · 1 en fond")
    );
}

#[test]
fn an_end_of_turn_saved_as_seen_ranks_with_the_idle_ones_and_has_no_badge() {
    let engine = restored_as_seen(&stop(A, "Done."));
    assert_eq!(session(&engine, A, T0).unwrap().rank, 3);
    assert_eq!(engine.view(T0).badge, None);
}
