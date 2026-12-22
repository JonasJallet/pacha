use super::decisions::{answer, ask, decide, reply, request_ids, shown_request};
use super::{
    A, B, T0, advance, bubbles, close, command, hidden, hook, new_engine, permission, plan,
    question, reminders, replies, settings, shown_at, status, stop, utc,
};
use pacha_core::engine::{Action, BubbleClose, Effect, Engine, ReplyBody, Verdict};
use pacha_core::reader::{HookEvent, Status};
use pacha_core::time::Millis;
use serde_json::json;

const MOVES: [(&str, &[(i64, bool)]); 3] = [
    ("no mouse", &[]),
    ("still mouse", &[(100, true)]),
    ("mouse that leaves", &[(100, true), (1000, false)]),
];

fn point(engine: &mut Engine, moves: &[(i64, bool)], from: Millis) {
    for &(after, on) in moves {
        engine.action(&Action::BubbleHover { on }, from + Millis(after));
    }
}

fn asks_next(engine: &mut Engine, at: Millis) {
    engine.hook_event(&ask(B, "r2", command(), "Bash"), at);
}

#[test]
fn the_next_card_comes_although_the_mouse_stays_on_the_answer() {
    let defaults = settings(json!({}));
    let at = shown_at() + Millis(2000);
    let due = at + defaults.decision_result_ms + defaults.gap_ms;
    for (request, tool, choice) in [
        (command(), "Bash", decide("r1", Verdict::Allow)),
        (command(), "Bash", decide("r1", Verdict::Deny)),
        (question(), "AskUserQuestion", answer("r1", "Oui")),
    ] {
        for (what, moves) in MOVES {
            let what = format!("{choice:?}, {what}");
            let engine = new_engine(json!({}));
            let (mut engine, _) = shown_request(A, "r1", request.clone(), tool, engine);
            asks_next(&mut engine, shown_at() + Millis(100));
            engine.action(&choice, at);
            point(&mut engine, moves, at);
            let before = bubbles(&advance(&mut engine, due - Millis(1)));
            assert_eq!(request_ids(&before), [None], "{what}");
            let next = bubbles(&advance(&mut engine, due));
            assert_eq!(request_ids(&next), [Some("r2")], "{what}");
        }
    }
}

#[test]
fn the_answer_closes_on_time_although_the_mouse_stays_on_it() {
    let at = shown_at() + Millis(2000);
    let end = at + settings(json!({})).decision_result_ms;
    for (what, moves) in MOVES {
        let engine = new_engine(json!({}));
        let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", engine);
        engine.action(&decide("r1", Verdict::Allow), at);
        point(&mut engine, moves, at);
        let effects = advance(&mut engine, end - Millis(1));
        assert_eq!(hidden(&effects), Vec::<u64>::new(), "{what}");
        let effects = advance(&mut engine, end);
        assert_eq!(hidden(&effects), [shown[0].id + 1], "{what}");
    }
}

#[test]
fn a_permission_without_a_card_gives_way_to_a_card_although_the_mouse_stays_on_it() {
    let defaults = settings(json!({}));
    for (what, moves) in MOVES {
        let (mut engine, shown) =
            shown_request(A, "r1", plan(), "ExitPlanMode", new_engine(json!({})));
        let end = shown[0].hide_at.unwrap();
        asks_next(&mut engine, shown_at() + Millis(50));
        point(&mut engine, moves, shown_at());
        let effects = advance(&mut engine, end - Millis(1));
        assert_eq!(hidden(&effects), Vec::<u64>::new(), "{what}");
        let effects = advance(&mut engine, end + defaults.gap_ms - Millis(1));
        assert_eq!(hidden(&effects), [shown[0].id], "{what}");
        assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)], "{what}");
        let next = bubbles(&advance(&mut engine, end + defaults.gap_ms));
        assert_eq!(request_ids(&next), [Some("r2")], "{what}");
    }
}

#[test]
fn a_permission_held_past_its_end_by_the_mouse_closes_when_a_card_comes() {
    let defaults = settings(json!({}));
    let (mut engine, shown) = shown_request(A, "r1", plan(), "ExitPlanMode", new_engine(json!({})));
    let asked = shown[0].hide_at.unwrap() + Millis(5000);
    let due = asked + defaults.settle_ms;
    engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(100));
    assert_eq!(hidden(&advance(&mut engine, asked)), Vec::<u64>::new());
    asks_next(&mut engine, asked);
    let effects = advance(&mut engine, due - Millis(1));
    assert_eq!(hidden(&effects), Vec::<u64>::new());
    assert_eq!(hidden(&advance(&mut engine, due)), [shown[0].id]);
    let next = bubbles(&advance(&mut engine, due + defaults.gap_ms));
    assert_eq!(request_ids(&next), [Some("r2")]);
}

#[test]
fn a_permission_that_never_closes_makes_room_for_a_card_although_the_mouse_stays_on_it() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    let (mut engine, shown) = shown_request(A, "r1", plan(), "ExitPlanMode", engine);
    engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(100));
    let asked = shown_at() + Millis(5000);
    asks_next(&mut engine, asked);
    let effects = advance(&mut engine, asked + settings(json!({})).settle_ms);
    assert_eq!(hidden(&effects), [shown[0].id]);
    assert_eq!(request_ids(&bubbles(&effects)), [Some("r2")]);
}

#[test]
fn a_card_takes_the_place_of_a_lesser_bubble_at_once_even_under_the_mouse() {
    let asked = T0 + Millis(60_000);
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(100));
    asks_next(&mut engine, asked);
    let effects = advance(&mut engine, asked + settings(json!({})).settle_ms);
    assert_eq!(hidden(&effects), [shown[0].id]);
    assert_eq!(request_ids(&bubbles(&effects)), [Some("r2")]);
}

#[test]
fn the_mouse_holds_a_permission_past_its_own_reminder() {
    let engine = new_engine(reminders());
    let (mut engine, _) = shown_request(A, "r1", plan(), "ExitPlanMode", engine);
    engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(100));
    let effects = advance(&mut engine, T0 + Millis(300_000));
    assert_eq!(effects, Vec::<Effect>::new());
}

#[test]
fn a_notice_of_its_own_session_does_not_take_a_permission_from_the_mouse() {
    for never in [false, true] {
        let mut engine = new_engine(json!({}));
        if never {
            engine.set_environment(&close(BubbleClose::Never), T0);
        }
        let context = |pct| Status {
            context_pct: Some(pct),
            ..status(A)
        };
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(60_000));
        engine.status_info(Some(&context(40.0)), &utc, T0 - Millis(58_000));
        let (mut engine, _) = shown_request(A, "r1", plan(), "ExitPlanMode", engine);
        engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(1000));
        engine.status_info(Some(&context(72.0)), &utc, shown_at() + Millis(1000));
        let effects = advance(&mut engine, T0 + Millis(300_000));
        assert_eq!(hidden(&effects), Vec::<u64>::new(), "never closes: {never}");
        assert_eq!(
            replies(&effects),
            Vec::<Effect>::new(),
            "never closes: {never}"
        );
    }
}

#[test]
fn with_no_hook_waiting_behind_it_the_mouse_still_holds_a_permission() {
    let behind: [HookEvent; 3] = [permission(B), stop(B, "Done."), hook(B, "SessionStart")];
    for next in behind {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&permission(A), T0);
        assert_eq!(bubbles(&advance(&mut engine, shown_at())).len(), 1);
        engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(100));
        engine.hook_event(&next, shown_at() + Millis(200));
        let effects = advance(&mut engine, shown_at() + Millis(300_000));
        assert_eq!(hidden(&effects), Vec::<u64>::new(), "{}", next.event);
        assert_eq!(replies(&effects), Vec::<Effect>::new(), "{}", next.event);
    }
}
