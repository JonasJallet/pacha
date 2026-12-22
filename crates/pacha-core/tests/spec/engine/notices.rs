use super::{
    A, B, C, R1, T0, advance, bubbles, french, hidden, idle_since, kinds, new_engine, permission,
    session, settings, stamp, status, stop, utc,
};
use crate::settings::phrases;
use pacha_core::engine::{
    Action, Bubble, BubbleKind, Choice, ChoiceAction, Command, Effect, Engine,
};
use pacha_core::reader::{HookEvent, Limit, Status};
use pacha_core::settings::Phrases;
use pacha_core::time::Millis;
use serde_json::json;

pub(super) const D: &str = "dddddddd-0000-4000-8000-000000000004";

#[test]
fn the_hookup_update_choices_take_the_buttons_of_the_language() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.command(Command::HookupUpdate, &[], T0);
    let shown = bubbles(&advance(&mut engine, T0 + settle));
    assert_eq!(kinds(&shown), [BubbleKind::HookupUpdate]);
    assert_eq!(
        shown[0].choices,
        Some(vec![
            Choice {
                label: "Mettre à jour".to_owned(),
                action: ChoiceAction::Hookup,
            },
            Choice {
                label: "Plus tard".to_owned(),
                action: ChoiceAction::HookupLater,
            },
        ])
    );
    let mut table = phrases();
    table["buttons"]["update"] = json!("");
    let (_, format) = french();
    let mut blank = Engine::new(settings(json!({})), Phrases::read(&table), format);
    blank.command(Command::HookupUpdate, &[], T0);
    let shown = bubbles(&advance(&mut blank, T0 + settle));
    let labels: Vec<&str> = shown[0]
        .choices
        .iter()
        .flatten()
        .map(|choice| choice.label.as_str())
        .collect();
    assert_eq!(labels, ["Update", "Plus tard"]);
}

#[test]
fn the_variables_of_a_command_reach_its_bubble() {
    let mut engine = new_engine(json!({}));
    engine.command(
        Command::HookupFailed,
        &[("reason", "the settings file is read-only")],
        T0,
    );
    let shown = bubbles(&engine.drain_effects());
    assert_eq!(kinds(&shown), [BubbleKind::HookupFailed]);
    assert_eq!(
        shown[0].lines,
        ["Je n’ai pas pu me brancher : the settings file is read-only"]
    );
}

#[test]
fn beyond_three_finished_sessions_the_done_many_bubble_is_cut() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    for (id, folder) in [(A, "alpha"), (B, "beta"), (C, "gamma"), (D, "delta")] {
        engine.hook_event(
            &HookEvent {
                cwd: Some(format!("/home/x/Dev/{folder}")),
                ..stop(id, "Done.")
            },
            T0,
        );
    }
    let shown = bubbles(&advance(&mut engine, T0 + settle));
    assert_eq!(kinds(&shown), [BubbleKind::DoneMany]);
    assert_eq!(
        shown[0].lines,
        ["4 sessions ont fini : alpha, beta, gamma…."]
    );
}

#[test]
fn a_notice_is_due_after_the_settle_delay_to_the_millisecond() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    assert_eq!(engine.next_deadline(), Some(T0 + settle));
    engine.tick(T0 + settle - Millis(1));
    assert_eq!(bubbles(&engine.drain_effects()), Vec::<Bubble>::new());
    engine.tick(T0 + settle);
    assert_eq!(
        kinds(&bubbles(&engine.drain_effects())),
        [BubbleKind::Permission]
    );
}

#[test]
fn closing_a_bubble_by_hand_asks_for_no_hide() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + settle);
    engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(1000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(!engine.bubble_shown());
}

#[test]
fn the_forgotten_many_bubble_gives_the_forgotten_delay_in_words() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0 - Millis(8 * 3_600_000)), T0);
    engine.registry_record(&idle_since(B, 222, T0 - Millis(9 * 3_600_000)), T0);
    let shown = bubbles(&advance(&mut engine, T0 + settle));
    assert_eq!(kinds(&shown), [BubbleKind::ForgottenMany]);
    assert_eq!(
        shown[0].lines,
        ["2 sessions n'ont rien fait depuis plus de 6 h 00. Elles gardent de la mémoire."]
    );
}

#[test]
fn two_forgotten_bubbles_are_kept_apart_by_the_forgotten_gap() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0), T0);
    engine.registry_record(
        &idle_since(B, 222, T0 + Millis(600_000)),
        T0 + Millis(600_000),
    );
    let first_at = T0 + defaults.forgotten_ms + defaults.settle_ms;
    let first = bubbles(&advance(&mut engine, first_at));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].session_id.as_deref(), Some(A));
    let second_at = first_at + defaults.forgotten_gap_ms;
    assert_eq!(
        bubbles(&advance(&mut engine, second_at - Millis(1))),
        Vec::<Bubble>::new()
    );
    let second = bubbles(&advance(&mut engine, second_at));
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].session_id.as_deref(), Some(B));
    assert_eq!(
        second[0].lines,
        ["test 22 n'a rien fait depuis 7 h 50. Elle garde de la mémoire."]
    );
}

#[test]
fn hovering_a_bubble_in_auto_close_holds_it() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let shown = bubbles(&advance(&mut engine, T0 + defaults.settle_ms));
    assert_eq!(shown[0].hide_at, Some(T0 + Millis(9680)));
    engine.action(&Action::BubbleHover { on: true }, T0 + Millis(3000));
    assert_eq!(engine.next_deadline(), Some(T0 + defaults.done_rest_ms));
    assert_eq!(
        hidden(&advance(&mut engine, T0 + Millis(60_000))),
        Vec::<u64>::new()
    );
    engine.action(&Action::BubbleHover { on: false }, T0 + Millis(60_000));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(68_980)));
    assert_eq!(
        hidden(&advance(&mut engine, T0 + Millis(68_979))),
        Vec::<u64>::new()
    );
    assert_eq!(
        hidden(&advance(&mut engine, T0 + Millis(68_980))),
        [shown[0].id]
    );
}

#[test]
fn the_replay_window_applies_titles_seen_and_readings_but_announces_only_the_alerts() {
    let reading = |five_hour, context_pct| Status {
        five_hour: Some(Limit {
            pct: five_hour,
            resets_at: Some(stamp(R1)),
        }),
        context_pct: Some(context_pct),
        ..status(A)
    };
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&stop(A, "Shall we go on?"), T0 - Millis(600_000));
    engine.hook_event(&stop(B, "Shall we go on?"), T0 - Millis(590_000));
    engine.session_title(A, "Boutique", T0 - Millis(580_000));
    engine.action(
        &Action::Seen {
            session_id: B.to_owned(),
        },
        T0 - Millis(570_000),
    );
    engine.status_info(Some(&reading(40.0, 10.0)), &utc, T0 - Millis(560_000));
    engine.status_info(Some(&reading(60.0, 75.0)), &utc, T0 - Millis(550_000));
    engine.end_replay(T0);
    let at = T0 + Millis(60_000);
    let shown = bubbles(&advance(&mut engine, at));
    assert_eq!(kinds(&shown), [BubbleKind::Question]);
    assert_eq!(
        shown[0].lines,
        [
            "Boutique a une petite question pour toi.",
            "« Shall we go on? »"
        ]
    );
    assert_eq!(session(&engine, A, at).unwrap().name, "Boutique");
    assert!(session(&engine, B, at).unwrap().seen);
}
