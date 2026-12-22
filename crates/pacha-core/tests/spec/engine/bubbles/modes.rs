use super::busy;
use crate::engine::{
    A, B, C, T0, advance, bash, bubbles, hook, idle_since, new_engine, permission, quiet, record,
    stop,
};
use pacha_core::engine::{Action, Badge, BadgeTone, BubbleKind, Command, EnvironmentChange};
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn when_quiet_mode_ends_what_is_still_waiting_is_announced() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(false), T0 + Millis(60_000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(62_000)));
    let kinds: Vec<BubbleKind> = shown.iter().map(|bubble| bubble.kind).collect();
    assert_eq!(kinds, [BubbleKind::Permission]);
}

#[test]
fn when_quiet_mode_ends_a_past_end_of_turn_is_no_longer_announced() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(false), T0 + Millis(60_000));
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(120_000))).len(),
        0
    );
}

#[test]
fn in_discreet_mode_the_bubble_carries_no_word_from_the_session() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(
        &EnvironmentChange {
            discreet: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    engine.registry_record(&record(A, 111), T0);
    engine.hook_event(
        &HookEvent {
            title: Some("Invoice migration".to_owned()),
            ..hook(A, "UserPromptSubmit")
        },
        T0,
    );
    engine.hook_event(&permission(A), T0 + Millis(100));
    let bubble = bubbles(&advance(&mut engine, T0 + Millis(5000)))[0].clone();
    assert_eq!(bubble.lines.len(), 1);
    assert!(bubble.lines[0].contains("test"));
    let text = bubble.lines.join(" ");
    assert!(!text.contains("Invoice") && !text.contains("npm"));
}

#[test]
fn when_nobody_is_waiting_anymore_after_a_queue_of_several_sessions_the_cat_says_nothing() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.registry_record(&busy(A, 111, T0 + Millis(5000)), T0 + Millis(5000));
    engine.registry_record(&busy(B, 222, T0 + Millis(5000)), T0 + Millis(5000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_000)));
    let kinds: Vec<BubbleKind> = shown.iter().map(|bubble| bubble.kind).collect();
    assert_eq!(
        kinds,
        Vec::<BubbleKind>::new(),
        "\"Nobody is waiting for you anymore\": no need to say it"
    );
}

#[test]
fn a_single_session_that_was_waiting_does_not_trigger_a_party() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.registry_record(&busy(A, 111, T0 + Millis(5000)), T0 + Millis(5000));
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(60_000))).len(), 0);
}

#[test]
fn back_from_an_absence_no_summary_each_alert_gets_its_bubble_once_and_ends_of_turn_stay_silent() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&stop(A, "Done."), T0 - Millis(600_000));
    engine.hook_event(&permission(B), T0 - Millis(300_000));
    engine.hook_event(
        &HookEvent {
            error: Some("server_error".to_owned()),
            ..hook(C, "StopFailure")
        },
        T0 - Millis(200_000),
    );
    engine.end_replay(T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(3_600_000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(
        steps,
        [(BubbleKind::Permission, 0), (BubbleKind::Failed, 0)]
    );
}

#[test]
fn back_from_an_absence_with_nothing_new_the_cat_stays_silent() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(1000));
    engine.end_replay(T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
}

#[test]
fn the_test_command_produces_a_bubble_right_away() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Test, &[], T0);
    let kinds: Vec<BubbleKind> = bubbles(&engine.drain_effects())
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert_eq!(kinds, [BubbleKind::Test]);
}

#[test]
fn in_quiet_mode_a_session_idle_for_a_long_time_does_not_keep_the_engine_running() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.registry_record(&idle_since(A, 111, T0 - Millis(8 * 3_600_000)), T0);
    engine.drain_effects();
    let mut wakeups = 0;
    while let Some(next) = engine.next_deadline()
        && next <= T0 + Millis(3_600_000)
        && wakeups < 50
    {
        engine.tick(next);
        wakeups += 1;
    }
    assert!(wakeups <= 2, "{wakeups} wakeups in one hour");
}

#[test]
fn when_quiet_mode_ends_sessions_idle_for_a_long_time_are_reported() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.registry_record(&idle_since(A, 111, T0 - Millis(8 * 3_600_000)), T0);
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(false), T0 + Millis(60_000));
    let kinds: Vec<BubbleKind> = bubbles(&advance(&mut engine, T0 + Millis(70_000)))
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert_eq!(kinds, [BubbleKind::Forgotten]);
}

#[test]
fn a_second_permission_request_in_the_same_turn_is_announced_even_after_seen() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&bash(A, "npm test"), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(3000),
    );
    engine.hook_event(&bash(A, "git push --force"), T0 + Millis(30_000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(40_000)));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines[1], "« Bash : git push --force »");
    assert_eq!(
        engine.view(T0 + Millis(40_000)).badge,
        Some(Badge {
            count: 1,
            tone: BadgeTone::Urgent
        })
    );
}
