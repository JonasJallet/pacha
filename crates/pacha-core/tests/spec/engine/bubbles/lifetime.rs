use super::{busy, waiting};
use crate::engine::{
    A, B, C, T0, advance, bubbles, close, hidden, hook, new_engine, permission, quiet, settings,
    stop,
};
use pacha_core::engine::{
    Action, Bubble, BubbleClose, BubbleKind, Command, Engine, Entry, EnvironmentChange, NoticeKind,
};
use pacha_core::ids::Nickname;
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
use serde_json::{Value, json};

#[expect(
    clippy::indexing_slicing,
    reason = "an end of turn that shows no bubble is a mistake the test reports"
)]
fn shown_done(engine: &mut Engine) -> (Bubble, Millis) {
    let at = T0 + settings(json!({})).settle_ms;
    engine.hook_event(&stop(A, "Done."), T0);
    let bubble = bubbles(&advance(engine, at))[0].clone();
    (bubble, at)
}

#[test]
fn resuming_work_removes_the_current_bubble() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.registry_record(&busy(A, 111, T0 + Millis(3000)), T0 + Millis(3000));
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
}

#[test]
fn closing_the_bubble_by_hand_makes_room_for_the_next_one() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    advance(&mut engine, T0 + defaults.settle_ms);
    engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(1000));
    let next = bubbles(&advance(&mut engine, T0 + Millis(1000) + defaults.gap_ms));
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].session_id, Some(B.into()));
}

#[test]
fn a_late_click_keeps_the_bubble_shown_since() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    let first = bubbles(&advance(&mut engine, T0 + defaults.settle_ms))[0].id;
    engine.action(&Action::BubbleClosed { id: first }, T0 + Millis(1000));
    let later = T0 + Millis(1000) + defaults.gap_ms;
    let second = bubbles(&advance(&mut engine, later))[0].id;
    engine.action(&Action::BubbleClosed { id: first }, later);
    engine.drain_effects();
    engine.registry_record(&busy(B, 222, later + Millis(3000)), later + Millis(3000));
    assert_eq!(hidden(&engine.drain_effects()), [second]);
}

#[test]
fn in_quiet_mode_no_bubble_comes_out_but_the_badge_counts() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&permission(A), T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
    assert_eq!(engine.view(T0 + Millis(30_000)).badge.unwrap().count, 1);
    assert_eq!(engine.stats().bubbles_muted, 1);
}

#[test]
fn a_bubble_stays_for_the_set_duration() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    let (bubble, at) = shown_done(&mut engine);
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(4900))),
        Vec::<u64>::new()
    );
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(5100))),
        [bubble.id]
    );
}

#[test]
fn an_alert_also_follows_the_set_duration_its_badge_stays() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    engine.hook_event(&permission(A), T0);
    let at = T0 + settings(json!({})).settle_ms;
    let bubble = bubbles(&advance(&mut engine, at))[0].clone();
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(5100))),
        [bubble.id]
    );
    assert!(
        engine.view(at + Millis(5100)).badge.is_some(),
        "the badge stays"
    );
}

#[test]
fn never_the_bubble_stays() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    let (_, at) = shown_done(&mut engine);
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(600_000))),
        Vec::<u64>::new()
    );
}

#[test]
fn the_pointer_on_the_bubble_pauses_the_countdown() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    let (bubble, at) = shown_done(&mut engine);
    advance(&mut engine, at + Millis(3000));
    engine.action(&Action::BubbleHover { on: true }, at + Millis(3000));
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(20_000))),
        Vec::<u64>::new(),
        "not while under the pointer"
    );
    engine.action(&Action::BubbleHover { on: false }, at + Millis(20_000));
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(24_900))),
        Vec::<u64>::new()
    );
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(25_100))),
        [bubble.id],
        "a full duration after the pointer leaves"
    );
}

#[test]
fn changing_the_duration_keeps_the_deadline_of_the_bubble_shown() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    let (bubble, at) = shown_done(&mut engine);
    engine.set_environment(
        &close(BubbleClose::After(Millis(60_000))),
        at + Millis(1000),
    );
    assert_eq!(
        hidden(&advance(&mut engine, at + Millis(5100))),
        [bubble.id]
    );
}

#[test]
fn with_never_the_bubble_sent_to_the_view_stays_valid_json() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    let (bubble, _) = shown_done(&mut engine);
    assert_eq!(
        serde_json::to_value(&bubble).unwrap()["hideAt"],
        Value::Null
    );
}

#[test]
fn never_the_next_bubble_replaces_it_except_under_the_pointer() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    let (bubble, at) = shown_done(&mut engine);
    engine.action(&Action::BubbleHover { on: true }, at + Millis(1000));
    engine.hook_event(&stop(B, "Done too."), at + Millis(1000));
    let effects = advance(&mut engine, at + Millis(30_000));
    assert_eq!(
        hidden(&effects),
        Vec::<u64>::new(),
        "not while it is being read"
    );
    engine.action(&Action::BubbleHover { on: false }, at + Millis(30_000));
    let effects = advance(
        &mut engine,
        at + Millis(30_000) + defaults.gap_ms + defaults.settle_ms + Millis(100),
    );
    assert_eq!(hidden(&effects), [bubble.id]);
    let kinds: Vec<BubbleKind> = bubbles(&effects).iter().map(|next| next.kind).collect();
    assert_eq!(kinds, [BubbleKind::Done]);
}

#[test]
fn by_default_an_alert_is_said_only_once_no_reminder() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.registry_record(&waiting(A, 111, T0 + Millis(10)), T0 + Millis(10));
    engine.hook_event(&stop(B, "Shall we go on?"), T0 + Millis(20));
    engine.hook_event(
        &HookEvent {
            error: Some("server_error".to_owned()),
            ..hook(C, "StopFailure")
        },
        T0 + Millis(30),
    );
    let mut shown: Vec<String> = bubbles(&advance(&mut engine, T0 + Millis(3 * 3_600_000)))
        .iter()
        .map(|bubble| {
            let kind = serde_json::to_value(bubble.kind).unwrap();
            format!("{}.{}", kind.as_str().unwrap(), bubble.stage)
        })
        .collect();
    shown.sort();
    assert_eq!(shown, ["failed.0", "permission.0", "question.0"]);
}

#[test]
fn a_notice_added_again_under_its_key_keeps_its_place() {
    let mut engine = new_engine(json!({}));
    let quiet = EnvironmentChange {
        quiet: Some(true),
        ..EnvironmentChange::default()
    };
    engine.set_environment(&quiet, T0);
    engine.command(Command::Hello, &[], T0);
    engine.command(Command::Hookup, &[], T0);
    engine.command(Command::Hello, &[], T0 + Millis(100));
    engine.tick(T0 + Millis(800));
    let muted: Vec<NoticeKind> = engine
        .journal()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Muted { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(muted, [NoticeKind::Hello, NoticeKind::Hookup]);
}

#[test]
fn a_bubble_lasts_by_its_length_in_javascript_units() {
    let mut engine = new_engine(json!({}));
    let cats = "🐱".repeat(20);
    engine.set_nickname(&A.into(), Nickname::read(&cats));
    engine.hook_event(
        &HookEvent {
            last_message: Some("Done.".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    let shown = bubbles(&advance(&mut engine, T0 + Millis(700)));
    assert_eq!(
        shown[0].lines,
        [
            format!("{cats} a fini. Merci de ta patience."),
            "« Done. »".to_owned()
        ]
    );
    assert_eq!(shown[0].hide_at, Some(T0 + Millis(700 + 7000 + 45 * 80)));
}
