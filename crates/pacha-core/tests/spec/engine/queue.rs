use super::answers::confirmed;
use super::bubbles::waiting;
use super::quota::rate_limit;
use super::saved::restored;
use super::snapshot::copy;
use super::turns::process;
use super::usage::{feed_context, shown_until};
use super::{
    A, B, T0, advance, bubbles, discreet, hidden, kinds, new_engine, permission, quiet, record,
    reminding, shown_at, sick, speaking, stop,
};
use pacha_core::engine::{Action, Bubble, BubbleKind, Command, Effect, Engine, Mood};
use pacha_core::reader::{HookEvent, ProcState};
use pacha_core::time::Millis;
use serde_json::json;

type Input = (BubbleKind, fn(&mut Engine));

const LATER: Millis = Millis(T0.0 + 1000);
const MUCH_LATER: Millis = Millis(T0.0 + 60_000);

fn behind_a_failure(commands: &[(Command, i64)]) -> Vec<BubbleKind> {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    advance(&mut engine, shown_at());
    for (command, after) in commands {
        engine.command(*command, &[], LATER + Millis(*after));
    }
    kinds(&bubbles(&advance(&mut engine, MUCH_LATER)))
}

#[expect(
    clippy::indexing_slicing,
    reason = "a language without its polite tone is a mistake in the test"
)]
fn said_with_a_reason(command: Command, key: &str) -> Vec<Bubble> {
    let mut engine = speaking(
        |table| table["polite"][key] = json!(["{reason} !"]),
        json!({}),
    );
    engine.command(command, &[("reason", "why")], T0);
    bubbles(&advance(&mut engine, shown_at()))
}

#[expect(
    clippy::indexing_slicing,
    reason = "a save without its session is a mistake the test reports"
)]
pub(super) fn restored_as_seen(event: &HookEvent) -> Engine {
    let mut first = new_engine(json!({}));
    first.hook_event(event, T0);
    let mut saved = copy(&first);
    assert_eq!(saved["notices"][0]["sessionId"], json!(A));
    saved["sessions"][0]["seen"] = json!(true);
    restored(&saved)
}

#[test]
fn an_answer_about_the_hookup_takes_back_a_question_not_shown_yet() {
    for (command, said) in [
        (Command::HookupLater, vec![]),
        (Command::HookupDone, vec![BubbleKind::HookupDone]),
        (Command::HookupFailed, vec![BubbleKind::HookupFailed]),
    ] {
        let mut engine = new_engine(json!({}));
        engine.command(Command::Hookup, &[], T0);
        engine.command(command, &[], T0 + Millis(100));
        let shown = shown_until(&mut engine, MUCH_LATER);
        assert_eq!(shown, said, "{command:?}");
    }
}

#[test]
fn a_hookup_update_replaces_the_hookup_question_and_settles_again() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Hookup, &[], T0);
    engine.command(Command::HookupUpdate, &[], T0 + Millis(100));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(800)));
    let shown = bubbles(&advance(&mut engine, MUCH_LATER));
    assert_eq!(kinds(&shown), [BubbleKind::HookupUpdate]);
}

#[test]
fn a_hookup_done_is_said_at_once() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::HookupDone, &[], T0);
    let shown = bubbles(&engine.drain_effects());
    assert_eq!(kinds(&shown), [BubbleKind::HookupDone]);
}

#[test]
fn a_hookup_that_failed_replaces_the_one_just_done() {
    let said = behind_a_failure(&[(Command::HookupDone, 0), (Command::HookupFailed, 1)]);
    assert_eq!(said, [BubbleKind::HookupFailed]);
}

#[test]
fn a_hookup_done_is_said_before_a_sickness_told_after_it() {
    let said = behind_a_failure(&[(Command::HookupDone, 0), (Command::Sick, 1)]);
    assert_eq!(said, [BubbleKind::HookupDone, BubbleKind::Sick]);
}

#[test]
fn a_sickness_is_said_before_a_hookup_done_after_it() {
    let said = behind_a_failure(&[(Command::Sick, 0), (Command::HookupDone, 1)]);
    assert_eq!(said, [BubbleKind::Sick, BubbleKind::HookupDone]);
}

#[test]
fn a_hookup_update_waits_behind_what_the_cat_has_to_say() {
    let said = behind_a_failure(&[(Command::HookupUpdate, 0), (Command::Sick, 1)]);
    assert_eq!(said, [BubbleKind::Sick, BubbleKind::HookupUpdate]);
}

#[test]
fn a_test_passes_an_end_of_turn_that_waited_longer() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    advance(&mut engine, shown_at());
    engine.hook_event(&stop(B, "Done."), LATER);
    engine.command(Command::Test, &[], LATER + Millis(1000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(30_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Test, BubbleKind::Done]);
}

#[test]
fn a_test_bubble_leaves_the_variables_of_the_command_out() {
    let shown = said_with_a_reason(Command::Test, "test");
    assert_eq!(shown[0].lines, ["{reason} !"]);
}

#[test]
fn a_hello_bubble_leaves_the_variables_of_the_command_out() {
    let shown = said_with_a_reason(Command::Hello, "hello");
    assert_eq!(shown[0].lines, ["{reason} !"]);
}

#[test]
fn an_end_of_turn_does_not_cut_a_lesser_bubble() {
    let mut engine = new_engine(json!({}));
    engine.command(Command::Hello, &[], T0);
    let closes = bubbles(&advance(&mut engine, shown_at()))[0].hide_at;
    engine.hook_event(&stop(A, "Done."), T0 + Millis(800));
    let next = bubbles(&advance(&mut engine, T0 + Millis(10_835)));
    assert_eq!(closes, Some(T0 + Millis(9635)));
    assert_eq!(kinds(&next), [BubbleKind::Done]);
    assert_eq!(next[0].hide_at, Some(T0 + Millis(19_815)));
}

#[test]
fn a_question_cuts_the_bubble_of_an_end_of_turn() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, LATER);
    engine.registry_record(&waiting(B, 102, LATER), LATER);
    let effects = advance(&mut engine, LATER + Millis(700));
    assert_eq!(hidden(&effects), [1]);
    assert_eq!(kinds(&bubbles(&effects)), [BubbleKind::Question]);
}

#[test]
fn a_failure_cuts_the_bubble_of_an_end_of_turn() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, LATER);
    engine.hook_event(&rate_limit(B), LATER);
    let effects = advance(&mut engine, LATER + Millis(700));
    assert_eq!(hidden(&effects), [1]);
    assert_eq!(kinds(&bubbles(&effects)), [BubbleKind::Failed]);
}

#[test]
fn a_permission_comes_before_a_failure_told_earlier() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    engine.hook_event(&permission(B), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(kinds(&shown), [BubbleKind::Permission]);
}

#[test]
fn a_reminder_that_has_nothing_to_say_leaves_its_place_to_the_next_notice_at_once() {
    let mut engine = new_engine(reminding(&[3000], &[], &[]));
    engine.hook_event(&rate_limit(B), T0);
    engine.hook_event(&permission(A), T0);
    let closes = bubbles(&advance(&mut engine, shown_at()))[0]
        .hide_at
        .unwrap();
    advance(&mut engine, closes);
    engine.tick(closes + Millis(1200));
    let next = bubbles(&engine.drain_effects());
    assert_eq!(kinds(&next), [BubbleKind::Failed]);
}

#[test]
fn a_reminder_waits_behind_a_failure_not_told_yet() {
    let mut engine = new_engine(reminding(&[], &[], &[3000]));
    engine.hook_event(&rate_limit(A), T0);
    engine.hook_event(&rate_limit(B), T0);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(12_000)));
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[1].session_id.as_deref(), Some(B));
    assert_eq!(shown[1].stage, 0);
}

#[test]
fn a_bubble_closed_by_hand_still_leaves_its_gap() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&rate_limit(A), T0);
    advance(&mut engine, shown_at());
    engine.hook_event(&stop(B, "Done."), LATER);
    engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(3000));
    let early = bubbles(&advance(&mut engine, T0 + Millis(4199)));
    assert_eq!(early, []);
    let next = bubbles(&advance(&mut engine, T0 + Millis(4200)));
    assert_eq!(kinds(&next), [BubbleKind::Done]);
}

#[test]
fn closing_nothing_starts_no_gap() {
    let mut engine = new_engine(json!({}));
    engine.action(&Action::BubbleClosed { id: 0 }, T0);
    engine.hook_event(&stop(A, "Done."), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(kinds(&shown), [BubbleKind::Done]);
}

#[test]
fn petting_a_suspended_bubble_marks_nothing_as_seen() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&waiting(A, 101, T0), T0);
    let at = T0 + Millis(20_000);
    advance(&mut engine, at);
    engine.process_info(101, Some(&process(ProcState::Stopped, "1000")), at);
    advance(&mut engine, at + Millis(700));
    engine.action(&Action::Pet, at + Millis(1000));
    assert_eq!(engine.drain_effects(), []);
    assert!(!engine.view(at + Millis(1000)).sessions[0].seen);
}

#[test]
fn a_very_long_text_stays_fifteen_seconds() {
    let mut engine = new_engine(json!({}));
    let reason = "z".repeat(400);
    engine.command(Command::HookupFailed, &[("reason", &reason)], T0);
    let shown = bubbles(&engine.drain_effects());
    assert_eq!(shown[0].hide_at, Some(T0 + Millis(15_000)));
}

#[test]
fn an_end_of_turn_shown_once_is_saved_as_shown() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, shown_at());
    assert_eq!(copy(&engine)["sessions"][0]["shown"], json!(1));
}

#[test]
fn a_suspended_bubble_does_not_calm_a_cat_that_insists() {
    let mut engine = new_engine(reminding(&[1000, 2000, 900_000], &[], &[]));
    engine.registry_record(&confirmed(A, 101, T0), T0);
    let at = T0 + Millis(140_000);
    advance(&mut engine, at);
    engine.process_info(101, Some(&process(ProcState::Stopped, "1000")), at);
    let shown = bubbles(&advance(&mut engine, at + Millis(2000)));
    assert_eq!(kinds(&shown), [BubbleKind::Suspended]);
    assert_eq!(engine.view(at + Millis(2000)).mood, Mood::Shouting);
}

#[test]
fn a_reminder_falling_in_a_second_quiet_time_is_counted_again() {
    let mut engine = new_engine(reminding(&[], &[5000], &[]));
    engine.set_environment(&quiet(true), T0);
    engine.registry_record(&waiting(A, 101, T0), T0);
    engine.tick(shown_at());
    engine.set_environment(&quiet(false), LATER);
    engine.set_environment(&quiet(true), T0 + Millis(2000));
    engine.tick(T0 + Millis(6000));
    assert_eq!(engine.stats().bubbles_shown, 1);
    assert_eq!(engine.stats().bubbles_muted, 2);
}

#[test]
fn a_setting_changed_in_quiet_mode_counts_no_bubble_twice() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&rate_limit(A), T0);
    engine.tick(shown_at());
    engine.set_environment(&sick(true), LATER);
    assert_eq!(engine.stats().bubbles_muted, 1);
}

#[test]
fn quiet_or_discreet_mode_hides_any_bubble_at_once() {
    let starts: [Input; 2] = [
        (BubbleKind::Sick, |engine| {
            engine.command(Command::Sick, &[], T0);
        }),
        (BubbleKind::DoneMany, |engine| {
            engine.hook_event(&stop(A, "Done."), T0);
            engine.hook_event(&stop(B, "Done."), T0);
        }),
    ];
    for (kind, input) in starts {
        for mode in [quiet(true), discreet(true)] {
            let mut engine = new_engine(json!({}));
            input(&mut engine);
            assert_eq!(shown_until(&mut engine, shown_at()), [kind]);
            engine.set_environment(&mode, LATER);
            let effects = engine.drain_effects();
            assert_eq!(effects, [Effect::HideBubble { id: 1 }], "{kind:?} {mode:?}");
        }
    }
}

#[test]
fn what_quiet_mode_swallows_does_not_come_back() {
    for command in [
        Command::Hookup,
        Command::Hello,
        Command::Test,
        Command::Sick,
    ] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&quiet(true), T0);
        engine.command(command, &[], T0);
        engine.tick(shown_at());
        assert_eq!(engine.stats().notices, 0, "{command:?}");
        engine.set_environment(&quiet(false), LATER);
        let effects = advance(&mut engine, T0 + Millis(10_000));
        assert_eq!(effects, [], "{command:?}");
    }
}

#[test]
fn a_context_step_and_a_stopped_program_swallowed_by_quiet_mode_do_not_come_back() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    feed_context(&mut engine, A, 40.0, T0);
    engine.set_environment(&quiet(true), T0);
    feed_context(&mut engine, A, 72.0, T0);
    engine.process_info(111, Some(&process(ProcState::Stopped, "1000")), T0);
    engine.tick(shown_at());
    assert_eq!(engine.stats().notices, 0);
    assert_eq!(engine.stats().bubbles_muted, 2);
    engine.set_environment(&quiet(false), LATER);
    assert_eq!(shown_until(&mut engine, MUCH_LATER), []);
}

#[test]
fn a_permission_saved_as_seen_is_not_announced_again() {
    let mut engine = restored_as_seen(&permission(A));
    assert_eq!(advance(&mut engine, T0 + Millis(3000)), []);
}

#[test]
fn an_end_of_turn_saved_as_seen_is_not_announced_again() {
    let mut engine = restored_as_seen(&stop(A, "Done."));
    assert_eq!(advance(&mut engine, T0 + Millis(3000)), []);
}
