use super::decisions::{ask, decide, reply};
use super::{
    A, B, T0, advance, bubbles, close, command, discreet, hidden, hook, new_engine, plan, quiet,
    reminding, replies, settings, shown_at, stop,
};
use pacha_core::engine::{Action, BubbleClose, Effect, Engine, ReplyBody, Verdict};
use pacha_core::ids::RequestId;
use pacha_core::time::Millis;
use serde_json::json;

type Step = (&'static str, fn(&mut Engine, Millis), [ReplyBody; 2]);

fn answer_each_card(
    engine: &mut Engine,
    shown: Option<RequestId>,
    from: Millis,
    until: Millis,
) -> Vec<(RequestId, ReplyBody)> {
    let mut replied = Vec::new();
    let mut card = shown;
    let mut now = from;
    for _ in 0..10_000 {
        let effects = engine.drain_effects();
        if effects.is_empty() {
            if engine.bubble_shown()
                && let Some(request_id) = card.take()
            {
                engine.action(&decide(request_id.as_str(), Verdict::Allow), now);
                continue;
            }
            match engine.next_deadline() {
                Some(next) if next <= until => {
                    now = next;
                    engine.tick(now);
                }
                _ => break,
            }
            continue;
        }
        for effect in effects {
            match effect {
                Effect::Reply { request_id, body } => replied.push((request_id, body)),
                Effect::Bubble(bubble) => {
                    card = bubble.decision.map(|decision| decision.request_id);
                }
                Effect::HideBubble { .. } => card = None,
                _ => {}
            }
        }
    }
    replied.sort_by(|a, b| a.0.cmp(&b.0));
    replied
}

pub(super) fn seen(session_id: &str) -> Action {
    Action::Seen {
        session_id: session_id.into(),
    }
}

#[test]
fn a_pet_leaves_a_permission_card_in_place() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown.len(), 1);
    engine.action(&Action::Pet, shown_at() + Millis(2000));
    let effects = advance(&mut engine, shown_at() + Millis(60_000));
    assert!(!hidden(&effects).contains(&shown[0].id));
    assert_eq!(replies(&effects), Vec::<Effect>::new());
}

#[test]
fn seen_all_hands_every_held_request_back_at_once() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    advance(&mut engine, shown_at() + Millis(1000));
    engine.action(&Action::SeenAll, shown_at() + Millis(2000));
    let mut handed_back = replies(&engine.drain_effects());
    handed_back.sort_by_key(|effect| match effect {
        Effect::Reply { request_id, .. } => request_id.to_string(),
        _ => String::new(),
    });
    assert_eq!(
        handed_back,
        [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)]
    );
}

#[test]
fn a_plain_permission_bubble_closing_by_itself_hands_its_request_back() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(10_000))), T0);
    engine.hook_event(&ask(A, "r1", plan(), "ExitPlanMode"), T0);
    let effects = advance(&mut engine, shown_at() + Millis(11_000));
    let shown = bubbles(&effects);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].decision, None);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn an_unconfirmed_wait_turning_uncertain_hands_its_request_back() {
    let mut engine = new_engine(json!({"staleMs": 60000}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    let effects = advance(&mut engine, T0 + Millis(60_001));
    let shown = bubbles(&effects);
    assert_eq!(shown.len(), 1);
    assert!(hidden(&effects).contains(&shown[0].id));
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn every_held_request_ends_with_a_reply_whatever_the_action() {
    let defaults = settings(json!({}));
    let steps: [Step; 10] = [
        (
            "Seen { A }",
            |engine, at| engine.action(&seen(A), at),
            [ReplyBody::Gone, ReplyBody::Allow],
        ),
        (
            "Seen { B }",
            |engine, at| engine.action(&seen(B), at),
            [ReplyBody::Allow, ReplyBody::Gone],
        ),
        (
            "SeenAll",
            |engine, at| engine.action(&Action::SeenAll, at),
            [ReplyBody::Gone, ReplyBody::Gone],
        ),
        (
            "Pet",
            |engine, at| engine.action(&Action::Pet, at),
            [ReplyBody::Allow, ReplyBody::Allow],
        ),
        (
            "BubbleClosed",
            |engine, at| engine.action(&Action::BubbleClosed { id: 1 }, at),
            [ReplyBody::Gone, ReplyBody::Allow],
        ),
        (
            "BubbleHover { on: true }",
            |engine, at| engine.action(&Action::BubbleHover { on: true }, at),
            [ReplyBody::Allow, ReplyBody::Allow],
        ),
        (
            "Decide { r2, Allow }",
            |engine, at| engine.action(&decide("r2", Verdict::Allow), at),
            [ReplyBody::Allow, ReplyBody::Allow],
        ),
        (
            "Decide { r1, Deny }",
            |engine, at| engine.action(&decide("r1", Verdict::Deny), at),
            [ReplyBody::Deny, ReplyBody::Allow],
        ),
        (
            "discreet",
            |engine, at| engine.set_environment(&discreet(true), at),
            [ReplyBody::Allow, ReplyBody::Allow],
        ),
        (
            "quiet",
            |engine, at| engine.set_environment(&quiet(true), at),
            [ReplyBody::Gone, ReplyBody::Gone],
        ),
    ];
    let mut failing = Vec::new();
    for (name, step, [first, second]) in steps {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
        engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
        advance(&mut engine, shown_at() + Millis(1000));
        let at = shown_at() + Millis(2000);
        step(&mut engine, at);
        let replied = answer_each_card(
            &mut engine,
            Some("r1".into()),
            at,
            T0 + defaults.request_wait_ms - Millis(1),
        );
        if replied != [("r1".into(), first), ("r2".into(), second)] {
            failing.push((name, replied));
        }
    }
    assert!(failing.is_empty(), "{failing:?}");
}

#[test]
fn a_plain_bubble_making_room_hands_its_request_back_in_the_same_call() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    engine.hook_event(&ask(A, "r1", plan(), "ExitPlanMode"), T0);
    let first = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(first.len(), 1);
    engine.hook_event(&stop(B, "Done."), shown_at() + Millis(1000));
    engine.drain_effects();
    let due = shown_at() + Millis(1000) + settings(json!({})).settle_ms;
    engine.tick(due);
    let effects = engine.drain_effects();
    assert_eq!(hidden(&effects), [first[0].id]);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn a_late_click_does_not_release_the_card_shown_since() {
    let mut engine = new_engine(reminding(&[], &[], &[]));
    engine.hook_event(&stop(A, "Done."), T0);
    let first = bubbles(&advance(&mut engine, shown_at()))[0].id;
    engine.action(
        &Action::BubbleClosed { id: first },
        shown_at() + Millis(1000),
    );
    engine.hook_event(&ask(B, "r2", command(), "Bash"), shown_at() + Millis(1000));
    let shown = bubbles(&advance(&mut engine, shown_at() + Millis(5000)));
    let second = shown[0].id;
    let at = shown_at() + Millis(6000);
    engine.action(&Action::BubbleClosed { id: first }, at);
    assert_eq!(replies(&engine.drain_effects()), Vec::<Effect>::new());
    engine.action(&Action::BubbleClosed { id: second }, at);
    assert_eq!(
        replies(&engine.drain_effects()),
        [reply("r2", ReplyBody::Gone)]
    );
}

#[test]
fn a_request_asked_during_the_replay_gets_its_card() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0 - Millis(30_000));
    engine.end_replay(T0);
    let effects = advance(&mut engine, shown_at());
    assert_eq!(replies(&effects), Vec::<Effect>::new());
    let shown = bubbles(&effects);
    assert_eq!(shown.len(), 1);
    let card = shown[0].decision.as_ref();
    assert_eq!(card.map(|card| card.request_id.as_str()), Some("r1"));
}

#[test]
fn a_request_from_a_session_that_just_ended_is_handed_back_at_once() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(5000));
    engine.hook_event(&hook(A, "SessionEnd"), T0 - Millis(1000));
    engine.drain_effects();
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    assert_eq!(engine.drain_effects(), [reply("r1", ReplyBody::Gone)]);
    let later = advance(&mut engine, shown_at() + Millis(60_000));
    assert_eq!(bubbles(&later).len(), 0);
    assert_eq!(replies(&later), Vec::<Effect>::new());
    assert_eq!(engine.view(T0).sessions.len(), 0);
}
