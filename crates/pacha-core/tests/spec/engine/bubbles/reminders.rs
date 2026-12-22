use super::waiting;
use crate::engine::{
    A, B, T0, advance, bubbles, hidden, idle_since, new_engine, permission, record, reminders,
    settings, stamp, stop,
};
use pacha_core::engine::{Action, Badge, BadgeTone, BubbleKind};
use pacha_core::reader::RegistryEntry;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_permission_confirmed_by_the_registry_is_reminded_twice_no_more() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&permission(A), T0);
    engine.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(10))),
            ..record(A, 111)
        },
        T0 + Millis(10),
    );
    let shown = bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000)));
    let stages: Vec<u32> = shown.iter().map(|bubble| bubble.stage).collect();
    assert_eq!(stages, [0, 1, 2]);
    assert!(shown[1].lines[0].contains("2 min"));
    assert!(shown[1].sticky);
    assert!(!shown[0].sticky);
}

#[test]
fn a_permission_the_registry_does_not_confirm_is_not_reminded() {
    let mut engine = new_engine(reminders());
    engine.hook_event(&permission(A), T0);
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000))).len(),
        1
    );
}

#[test]
fn a_question_is_reminded_without_needing_a_confirmation() {
    let first_reminder = settings(reminders()).remind.question[0];
    let mut engine = new_engine(reminders());
    engine.hook_event(&stop(A, "Shall we go on?"), T0);
    let shown = bubbles(&advance(&mut engine, T0 + first_reminder + Millis(1000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(
        steps,
        [(BubbleKind::Question, 0), (BubbleKind::Question, 1)]
    );
    assert!(shown[1].lines[0].contains("5 min"));
}

#[test]
fn marking_as_seen_removes_the_bubble_and_stops_the_reminders() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(reminders());
    engine.hook_event(&stop(A, "Shall we go on?"), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(2000),
    );
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000))).len(),
        0
    );
}

#[test]
fn a_permission_requested_while_the_screen_was_locked_and_confirmed_by_the_registry_counts_on_return()
 {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&permission(A), T0 - Millis(3_600_000));
    engine.registry_record(&idle_since(B, 222, T0 - Millis(7_200_000)), T0);
    engine.registry_record(&waiting(A, 111, T0 - Millis(3_600_000) + Millis(50)), T0);
    engine.end_replay(T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(30_000)));
    let kinds: Vec<BubbleKind> = shown.iter().map(|bubble| bubble.kind).collect();
    assert_eq!(kinds, [BubbleKind::Permission]);
    assert_eq!(
        engine.view(T0 + Millis(30_000)).badge,
        Some(Badge {
            count: 1,
            tone: BadgeTone::Urgent
        })
    );
}

#[test]
fn after_a_long_stop_an_old_question_the_user_has_answered_since_is_no_longer_announced() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&stop(A, "Shall we go on?"), T0 - Millis(3 * 3_600_000));
    engine.registry_record(&idle_since(A, 111, T0 - Millis(2 * 3_600_000)), T0);
    engine.end_replay(T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(30_000)));
    let first_lines: Vec<&str> = shown
        .iter()
        .map(|bubble| bubble.lines[0].as_str())
        .collect();
    assert!(
        !shown
            .iter()
            .any(|bubble| bubble.lines[0].contains("t'attend")
                || bubble.kind == BubbleKind::Question),
        "{}",
        first_lines.join(" | ")
    );
    assert_eq!(engine.view(T0 + Millis(30_000)).badge, None);
}

#[test]
fn more_reminders_than_planned_phrases_reuse_the_last_phrase() {
    let mut engine = new_engine(json!({
        "remind": {
            "permission": [60_000, 120_000, 300_000, 600_000],
            "question": [],
            "failed": [],
        }
    }));
    engine.hook_event(&permission(A), T0);
    engine.registry_record(&waiting(A, 111, T0 + Millis(10)), T0 + Millis(10));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(3_600_000)));
    let stages: Vec<u32> = shown.iter().map(|bubble| bubble.stage).collect();
    assert_eq!(stages, [0, 1, 2, 3, 4]);
    for bubble in &shown {
        let line = &bubble.lines[0];
        assert!(
            !(0..=9).any(|digit| line.contains(&format!("permission.{digit}"))),
            "{line}"
        );
    }
}
