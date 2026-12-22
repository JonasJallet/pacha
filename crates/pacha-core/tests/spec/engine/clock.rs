use super::answers::confirmed;
use super::bubbles::waiting;
use super::held::seen;
use super::quota::rate_limit;
use super::usage::shown_until;
use super::{
    A, B, T0, advance, bash, bubbles, close, hidden, hook, idle_since, kinds, new_engine,
    permission, quiet, reminders, reminding, settings, shown_at, stop,
};
use pacha_core::engine::{
    Action, BubbleClose, BubbleKind, Command, Effect, Engine, Entry, LoggedState, Mood,
};
use pacha_core::time::Millis;
use serde_json::json;

type Input = (&'static str, i64, fn(&mut Engine));

#[test]
fn an_end_of_turn_at_rest_behind_another_bubble_wakes_the_engine_no_more() {
    let mut engine = new_engine(json!({"doneRestMs": 5000}));
    engine.hook_event(&rate_limit(B), T0);
    engine.hook_event(&stop(A, "Done."), T0);
    let closes = bubbles(&advance(&mut engine, T0 + Millis(5000)))[0].hide_at;
    assert_eq!(engine.stats().notices, 0);
    advance(&mut engine, closes.unwrap());
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(21_600_000)));
}

#[test]
fn an_end_of_turn_bubble_that_never_closes_goes_away_at_rest() {
    let mut engine = new_engine(json!({"doneRestMs": 5000}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    engine.hook_event(&stop(A, "Done."), T0);
    assert_eq!(hidden(&advance(&mut engine, T0 + Millis(4999))).len(), 0);
    engine.tick(T0 + Millis(5000));
    assert_eq!(hidden(&engine.drain_effects()), [1]);
}

#[test]
fn a_refresh_also_closes_a_bubble_whose_time_has_come() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, shown_at());
    engine.request_refresh(T0 + Millis(9680));
    assert_eq!(
        engine.drain_effects(),
        [
            Effect::ReadStatus {
                session_id: A.to_owned()
            },
            Effect::HideBubble { id: 1 }
        ]
    );
}

#[test]
fn a_failure_held_by_the_mouse_outlasts_the_time_a_permission_turns_uncertain() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    advance(&mut engine, shown_at());
    engine.action(&Action::BubbleHover { on: true }, T0 + Millis(1000));
    assert_eq!(advance(&mut engine, T0 + Millis(700_000)), []);
    assert!(engine.bubble_shown());
}

#[test]
fn in_quiet_mode_a_forgotten_session_puts_nothing_in_the_queue() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.set_environment(&quiet(true), T0);
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.tick(T0 + Millis(60_000));
    assert_eq!(engine.stats().notices, 0);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn during_a_replay_a_forgotten_session_puts_nothing_in_the_queue() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.begin_replay();
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.tick(T0 + Millis(60_000));
    assert_eq!(engine.stats().notices, 0);
}

#[test]
fn past_the_forgotten_gap_the_grouping_delay_still_applies() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000, "forgottenGapMs": 50_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    advance(&mut engine, T0 + Millis(100_000));
    let later = T0 + Millis(140_000);
    engine.registry_record(&idle_since(B, 102, later), later);
    let early = advance(&mut engine, T0 + Millis(200_699));
    assert_eq!(bubbles(&early), []);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(200_700)));
    assert_eq!(kinds(&shown), [BubbleKind::Forgotten]);
}

#[test]
fn a_session_forgotten_at_the_very_instant_the_bubble_shows_is_counted() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    let later = T0 + Millis(700);
    engine.registry_record(&idle_since(B, 102, later), later);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(60_700)));
    assert_eq!(kinds(&shown), [BubbleKind::ForgottenMany]);
}

#[test]
fn several_forgotten_sessions_are_told_once() {
    let delays = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.registry_record(&idle_since(B, 102, T0), T0);
    let end = T0 + delays.forgotten_ms + delays.forgotten_gap_ms + Millis(10_000);
    assert_eq!(shown_until(&mut engine, end), [BubbleKind::ForgottenMany]);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn a_forgotten_notice_with_nobody_left_says_nothing_and_starts_no_gap() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.tick(T0 + Millis(60_000));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(60_100));
    let effects = advance(&mut engine, T0 + Millis(62_000));
    assert_eq!(bubbles(&effects), []);
    let since = T0 + Millis(3000);
    engine.registry_record(&idle_since(B, 102, since), T0 + Millis(62_000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(63_700)));
    assert_eq!(kinds(&shown), [BubbleKind::Forgotten]);
}

#[test]
fn the_journal_drops_its_oldest_entries_and_keeps_two_hundred() {
    let mut engine = new_engine(json!({}));
    for turn in 0..120 {
        let at = T0 + Millis(turn * 10);
        engine.hook_event(&hook(A, "UserPromptSubmit"), at);
        engine.hook_event(&bash(A, &turn.to_string()), at + Millis(5));
    }
    assert_eq!(engine.journal().len(), 200);
    assert_eq!(
        engine.journal().first(),
        Some(&Entry::State {
            at: T0 + Millis(200),
            session: A.to_owned(),
            state: LoggedState::Busy,
            why: "prompt submitted",
        })
    );
}

#[test]
fn the_engine_wakes_when_an_unconfirmed_permission_turns_uncertain() {
    let mut engine = new_engine(json!({"staleMs": 30_000}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(29_999));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(30_000)));
}

#[test]
fn a_notice_due_now_behind_a_bubble_asks_for_no_wake_of_its_own() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&rate_limit(B), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(engine.next_deadline(), shown[0].hide_at);
}

#[test]
fn a_wait_already_told_wakes_the_engine_no_more() {
    let waits: [Input; 3] = [
        ("an uncertain permission", 600_000, |engine| {
            engine.hook_event(&permission(A), T0);
        }),
        ("a confirmed permission", 20_000, |engine| {
            engine.registry_record(&confirmed(A, 101, T0), T0);
        }),
        ("a question", 20_000, |engine| {
            engine.hook_event(&stop(A, "Shall we go on?"), T0);
        }),
    ];
    for (what, after, input) in waits {
        let mut engine = new_engine(json!({}));
        input(&mut engine);
        advance(&mut engine, T0 + Millis(after));
        assert_eq!(engine.next_deadline(), None, "{what}");
    }
}

#[test]
fn a_permission_muted_by_quiet_mode_wakes_the_engine_only_when_it_turns_uncertain() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&permission(A), T0);
    engine.tick(shown_at());
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(600_000)));
}

#[test]
fn a_session_forgotten_now_asks_for_no_wake_of_its_own() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    engine.tick(T0 + Millis(60_000));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(60_700)));
}

#[test]
fn during_a_replay_the_queue_asks_for_no_wake() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.registry_record(&waiting(A, 101, T0), T0);
    engine.command(Command::Hello, &[], T0);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn no_bubble_comes_out_during_a_replay() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.command(Command::Test, &[], T0);
    engine.tick(T0 + Millis(1000));
    assert_eq!(engine.drain_effects(), []);
}

#[test]
fn a_replay_begun_again_forgets_what_the_first_one_changed() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.registry_record(&waiting(A, 101, T0), T0);
    engine.begin_replay();
    engine.end_replay(T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(5000)));
    assert_eq!(shown, []);
}

#[test]
fn a_replay_announces_no_permission_already_seen() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&permission(A), T0);
    engine.action(&seen(A), T0 + Millis(100));
    engine.end_replay(T0 + Millis(200));
    assert_eq!(engine.stats().notices, 0);
}

#[test]
fn a_replay_announces_no_permission_turned_uncertain() {
    let mut engine = new_engine(json!({"staleMs": 30_000}));
    engine.begin_replay();
    engine.hook_event(&permission(A), T0);
    engine.tick(T0 + Millis(30_000));
    engine.end_replay(T0 + Millis(40_000));
    assert_eq!(advance(&mut engine, T0 + Millis(50_000)), []);
}

#[test]
fn a_replay_keeps_what_was_asked_after_its_end() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.command(Command::Hello, &[], T0 + Millis(5000));
    engine.end_replay(T0 + Millis(4000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(5700)));
    assert_eq!(kinds(&shown), [BubbleKind::Hello]);
}

#[test]
fn a_test_asked_during_a_replay_shows_as_soon_as_it_ends() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.command(Command::Test, &[], T0);
    engine.end_replay(T0 + Millis(1000));
    assert_eq!(kinds(&bubbles(&engine.drain_effects())), [BubbleKind::Test]);
}

#[test]
fn a_sickness_told_during_a_replay_shows_as_soon_as_it_ends() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.command(Command::Sick, &[], T0);
    engine.end_replay(T0 + Millis(1000));
    assert_eq!(kinds(&bubbles(&engine.drain_effects())), [BubbleKind::Sick]);
}

#[test]
fn a_reminder_said_early_does_not_bring_the_next_one_forward() {
    let mut engine = new_engine(reminding(&[900_000, 1_800_000], &[], &[]));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, T0 + Millis(600_000));
    engine.registry_record(&confirmed(A, 101, T0), T0 + Millis(601_000));
    let last = T0 + Millis(1_800_000);
    let early = bubbles(&advance(&mut engine, last - Millis(1)));
    assert_eq!(early.len(), 1);
    assert_eq!(early[0].stage, 1);
    let shown = bubbles(&advance(&mut engine, last));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].stage, 2);
}

#[test]
fn the_reminders_of_a_question_come_at_five_and_twenty_minutes() {
    let mut engine = new_engine(reminders());
    engine.registry_record(&waiting(A, 101, T0), T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(1_300_000)));
    let closing: Vec<_> = shown.iter().map(|bubble| bubble.hide_at).collect();
    assert_eq!(
        closing,
        [9320, 360_700, 1_260_700].map(|after| Some(T0 + Millis(after)))
    );
    let moods: Vec<_> = shown.iter().map(|bubble| bubble.mood).collect();
    assert_eq!(moods, [Mood::Waiting, Mood::Insisting, Mood::Shouting]);
}

#[test]
fn the_journal_gives_the_stage_of_a_reminder() {
    let mut engine = new_engine(reminders());
    engine.registry_record(&waiting(A, 101, T0), T0);
    let at = T0 + Millis(300_700);
    advance(&mut engine, at);
    assert_eq!(
        engine.journal().last(),
        Some(&Entry::Bubble {
            at,
            kind: BubbleKind::Question,
            session: Some(A.to_owned()),
            stage: 1,
        })
    );
}

#[test]
fn a_reminder_follows_the_set_duration_too() {
    let mut engine = new_engine(reminders());
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    engine.registry_record(&waiting(A, 101, T0), T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(400_000)));
    assert!(shown[1].sticky);
    assert_eq!(shown[1].hide_at, Some(T0 + Millis(305_700)));
}
