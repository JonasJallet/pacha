use super::waiting;
use crate::engine::{
    A, T0, advance, bash, bubbles, hidden, hook, idle_since, new_engine, permission, reminders,
    settings, stop,
};
use crate::settings::phrases;
use pacha_core::engine::{Action, BubbleKind, Command, Effect, Engine, Entry, EnvironmentChange};
use pacha_core::reader::HookEvent;
use pacha_core::settings::Phrases;
use pacha_core::text::Format;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn the_journal_keeps_the_reason_for_each_bubble_without_the_words_of_the_session() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + settle);
    let journal = engine.journal();
    assert!(journal.iter().any(|entry| matches!(
        entry,
        Entry::Bubble {
            kind: BubbleKind::Permission,
            ..
        }
    )));
    assert!(
        !serde_json::to_string(journal)
            .unwrap()
            .contains("npm run build")
    );
}

#[test]
fn the_journal_stays_bounded() {
    let mut engine = new_engine(json!({}));
    for i in 0..1000 {
        let event = if i % 2 == 1 {
            "Stop"
        } else {
            "UserPromptSubmit"
        };
        engine.hook_event(
            &HookEvent {
                last_message: Some("Done.".to_owned()),
                ..hook(A, event)
            },
            T0 + Millis(i),
        );
    }
    let size = engine.journal().len();
    assert!(size <= 200, "size {size}");
}

#[test]
fn the_counters_follow_the_events_received_and_the_bubbles_shown() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + settle);
    assert_eq!(engine.stats().events, 1);
    assert_eq!(engine.stats().bubbles_shown, 1);
}

#[test]
fn with_nothing_to_do_the_engine_has_no_deadline() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.drain_effects();
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn turning_on_discreet_mode_removes_the_current_bubble_which_quotes_the_session() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    let bubble = bubbles(&advance(&mut engine, T0 + settle))[0].clone();
    engine.set_environment(
        &EnvironmentChange {
            discreet: Some(true),
            ..EnvironmentChange::default()
        },
        T0 + Millis(2000),
    );
    assert_eq!(hidden(&engine.drain_effects()), [bubble.id]);
}

#[test]
fn the_same_permission_request_repeated_later_counts_as_a_new_request() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(2000));
    engine.action(
        &Action::Seen {
            session_id: A.to_owned(),
        },
        T0 + Millis(3000),
    );
    engine.hook_event(&permission(A), T0 + Millis(30_000));
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(40_000))).len(), 1);
}

#[test]
fn a_second_permission_request_keeps_the_registry_confirmation_for_its_reminders() {
    let first_reminder = settings(reminders()).remind.permission[0];
    let mut engine = new_engine(reminders());
    engine.hook_event(&bash(A, "npm test"), T0);
    engine.registry_record(&waiting(A, 111, T0 + Millis(10)), T0 + Millis(10));
    advance(&mut engine, T0 + Millis(2000));
    engine.hook_event(&bash(A, "git push"), T0 + Millis(30_000));
    let shown = bubbles(&advance(
        &mut engine,
        T0 + Millis(30_000) + first_reminder + Millis(2000),
    ));
    let stages: Vec<u32> = shown.iter().map(|bubble| bubble.stage).collect();
    assert_eq!(stages, [0, 1]);
}

#[test]
fn an_event_arriving_after_its_session_ended_does_not_bring_it_back() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.hook_event(
        &HookEvent {
            reason: Some("other".to_owned()),
            ..hook(A, "SessionEnd")
        },
        T0 + Millis(1000),
    );
    engine.hook_event(&stop(A, "Done."), T0 + Millis(1050));
    assert_eq!(engine.view(T0 + Millis(2000)).sessions.len(), 0);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(10_000))).len(), 0);
}

#[test]
fn a_session_that_goes_away_asks_for_its_files_to_be_forgotten() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.drain_effects();
    engine.hook_event(
        &HookEvent {
            reason: Some("other".to_owned()),
            ..hook(A, "SessionEnd")
        },
        T0 + Millis(1000),
    );
    assert!(
        engine
            .drain_effects()
            .iter()
            .any(|effect| matches!(effect, Effect::Forget { session_id } if session_id == A))
    );
}

#[test]
fn a_phrase_given_as_plain_text_is_said_in_full() {
    let mut table = phrases();
    table["polite"]["test"] = json!("All is well.");
    let mut engine = Engine::new(
        settings(json!({})),
        Phrases::read(&table),
        Format::default(),
    );
    engine.command(Command::Test, &[], T0);
    assert_eq!(bubbles(&engine.drain_effects())[0].lines[0], "All is well.");
}

#[test]
fn an_empty_list_of_phrases_falls_back_to_the_sober_tone() {
    let mut table = phrases();
    table["polite"]["test"] = json!([]);
    let mut engine = Engine::new(
        settings(json!({})),
        Phrases::read(&table),
        Format::default(),
    );
    engine.command(Command::Test, &[], T0);
    assert_eq!(
        bubbles(&engine.drain_effects())[0].lines[0],
        "Essai réussi."
    );
}

#[test]
fn a_refused_permission_gives_no_more_reminders() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.registry_record(&waiting(A, 111, T0 + Millis(10)), T0 + Millis(10));
    advance(&mut engine, T0 + Millis(5000));
    engine.registry_record(
        &idle_since(A, 111, T0 + Millis(20_000)),
        T0 + Millis(20_000),
    );
    let later: Vec<BubbleKind> = bubbles(&advance(&mut engine, T0 + Millis(4 * 3_600_000)))
        .iter()
        .map(|bubble| bubble.kind)
        .collect();
    assert!(!later.contains(&BubbleKind::Permission), "{later:?}");
}
