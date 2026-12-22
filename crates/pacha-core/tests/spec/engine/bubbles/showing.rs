use crate::engine::{
    A, B, C, T0, advance, bubbles, hidden, hook, new_engine, permission, settings, stop,
};
use pacha_core::engine::{Action, Bubble, BubbleKind, Command};
use pacha_core::js;
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_permission_produces_a_bubble_after_the_grouping_delay() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    assert_eq!(bubbles(&engine.drain_effects()).len(), 0);
    assert_eq!(engine.next_deadline(), Some(T0 + settle));
    let shown = bubbles(&advance(&mut engine, T0 + settle));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, BubbleKind::Permission);
    assert_eq!(shown[0].session_id.as_deref(), Some(A));
    assert!(shown[0].lines[0].contains("test"));
    assert_eq!(shown[0].lines[1], "« Bash : npm run build »");
    assert!(shown[0].actions);
}

#[test]
fn a_detail_that_is_too_long_is_cut_in_the_bubble() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "x".repeat(300),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    let length = js::utf16_len(&bubble.lines[1]);
    assert!(length <= 96, "length {length}");
}

#[test]
fn the_bubble_goes_away_by_itself_after_its_duration() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert_eq!(
        hidden(&advance(&mut engine, bubble.hide_at.unwrap())),
        [bubble.id]
    );
}

#[test]
fn the_display_duration_grows_with_the_text_and_stays_bounded() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + defaults.settle_ms))[0].clone();
    let shown_for = bubble.hide_at.unwrap() - (T0 + defaults.settle_ms);
    assert!(
        shown_for > defaults.bubble_ms && shown_for <= defaults.bubble_max_ms,
        "duration {shown_for:?}"
    );
}

#[test]
fn one_bubble_at_a_time_the_next_one_waits_for_the_first_one_to_end() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&permission(B), T0);
    let first = bubbles(&advance(&mut engine, T0 + defaults.settle_ms));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].session_id.as_deref(), Some(A));
    let first_end = first[0].hide_at.unwrap();
    assert_eq!(
        bubbles(&advance(
            &mut engine,
            first_end + defaults.gap_ms - Millis(1)
        ))
        .len(),
        0
    );
    let second = bubbles(&advance(&mut engine, first_end + defaults.gap_ms));
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].session_id.as_deref(), Some(B));
}

#[test]
fn a_permission_interrupts_the_bubble_of_an_end_of_turn() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let done = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.hook_event(&permission(B), T0 + Millis(1000));
    let effects = advance(&mut engine, T0 + Millis(1000) + settle);
    assert_eq!(hidden(&effects), [done.id]);
    assert_eq!(bubbles(&effects)[0].kind, BubbleKind::Permission);
}

#[test]
fn several_ends_of_turn_arriving_together_give_a_single_bubble() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    engine.hook_event(&stop(B, "Done."), T0 + Millis(100));
    engine.hook_event(&stop(C, "Done."), T0 + Millis(200));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_000)));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, BubbleKind::DoneMany);
    assert!(shown[0].lines[0].starts_with("3 sessions ont fini"));
    assert_eq!(shown[0].lines.len(), 1);
}

#[test]
fn a_single_end_of_turn_quotes_the_last_sentence_of_the_session() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "I fixed it. Everything is green."), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert_eq!(bubble.kind, BubbleKind::Done);
    assert_eq!(bubble.lines[1], "« Everything is green. »");
}

#[test]
fn an_end_of_turn_with_background_tasks_says_so() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            background_tasks: 2,
            ..stop(A, "The build is running.")
        },
        T0,
    );
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    assert!(bubble.lines[0].contains("2 tâche(s) de fond"));
}

#[test]
fn an_end_of_turn_while_agents_still_run_in_the_background_shows_no_bubble_the_last_one_does() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            background_agents: 3,
            ..stop(A, "Three searches are running.")
        },
        T0 + Millis(60_000),
    );
    assert_eq!(
        bubbles(&advance(
            &mut engine,
            T0 + Millis(60_000) + Millis(10 * settle.0)
        )),
        Vec::<Bubble>::new()
    );
    let later = T0 + Millis(600_000);
    engine.hook_event(&stop(A, "Here is the study. It is complete."), later);
    let bubble = bubbles(&advance(&mut engine, later + settle))[0].clone();
    assert_eq!(bubble.kind, BubbleKind::Done);
    assert_eq!(bubble.lines[1], "« It is complete. »");
}

#[test]
fn the_hello_command_produces_a_bubble() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Hello, &[], T0);
    let kinds: Vec<BubbleKind> = bubbles(&advance(&mut engine, T0 + Millis(2000)))
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert_eq!(kinds, [BubbleKind::Hello]);
}

#[test]
fn petting_shows_no_bubble() {
    let mut engine = new_engine(json!({}));
    for at in [
        T0,
        T0 + Millis(500),
        T0 + Millis(4000),
        T0 + Millis(9000),
        T0 + Millis(20_000),
    ] {
        engine.action(&Action::Pet, at);
    }
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(30_000))).len(), 0);
}

#[test]
fn the_end_of_a_laser_game_shows_no_bubble() {
    let mut engine = new_engine(json!({}));
    engine.tick(T0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(5000))).len(), 0);
}

#[test]
fn petting_during_an_alert_counts_as_seen() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.action(&Action::Pet, T0 + Millis(2000));
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
    assert_eq!(engine.view(T0 + Millis(2000)).badge, None);
}
