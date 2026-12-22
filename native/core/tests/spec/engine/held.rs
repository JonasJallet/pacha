use super::decisions::{ask, decide, reply};
use super::{
    A, B, T0, advance, bubbles, close, command, discreet, hidden, new_engine, quiet, replies,
    settings, shown_at,
};
use pacha_core::engine::{Action, BubbleClose, Effect, Engine, ReplyBody, Verdict};
use pacha_core::reader::{Request, RequestKind};
use pacha_core::time::Millis;
use serde_json::json;

type Step = (&'static str, fn(&mut Engine, Millis));

fn answer_each_card(
    engine: &mut Engine,
    shown: Option<String>,
    from: Millis,
    until: Millis,
) -> Vec<String> {
    let mut replied = Vec::new();
    let mut card = shown;
    let mut now = from;
    for _ in 0..10_000 {
        let effects = engine.drain_effects();
        if effects.is_empty() {
            if engine.bubble_shown()
                && let Some(request_id) = card.take()
            {
                engine.action(&decide(&request_id, Verdict::Allow), now);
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
                Effect::Reply { request_id, .. } => replied.push(request_id),
                Effect::Bubble(bubble) => {
                    card = bubble.decision.map(|decision| decision.request_id);
                }
                Effect::HideBubble { .. } => card = None,
                _ => {}
            }
        }
    }
    replied.sort();
    replied
}

fn seen(session_id: &str) -> Action {
    Action::Seen {
        session_id: session_id.to_owned(),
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
        Effect::Reply { request_id, .. } => request_id.clone(),
        _ => String::new(),
    });
    assert_eq!(
        handed_back,
        [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)]
    );
}

#[test]
fn a_plain_permission_bubble_closing_by_itself_hands_its_request_back() {
    let plan = Request {
        kind: RequestKind::Plan,
        lines: Vec::new(),
        questions: Vec::new(),
        truncated: false,
    };
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(10_000))), T0);
    engine.hook_event(&ask(A, "r1", plan, "ExitPlanMode"), T0);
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
        ("Seen { A }", |engine, at| engine.action(&seen(A), at)),
        ("Seen { B }", |engine, at| engine.action(&seen(B), at)),
        ("SeenAll", |engine, at| engine.action(&Action::SeenAll, at)),
        ("Pet", |engine, at| engine.action(&Action::Pet, at)),
        ("BubbleClosed", |engine, at| {
            engine.action(&Action::BubbleClosed, at);
        }),
        ("BubbleHover { on: true }", |engine, at| {
            engine.action(&Action::BubbleHover { on: true }, at);
        }),
        ("Decide { r2, Allow }", |engine, at| {
            engine.action(&decide("r2", Verdict::Allow), at);
        }),
        ("Decide { r1, Deny }", |engine, at| {
            engine.action(&decide("r1", Verdict::Deny), at);
        }),
        ("discreet", |engine, at| {
            engine.set_environment(&discreet(true), at);
        }),
        ("quiet", |engine, at| {
            engine.set_environment(&quiet(true), at);
        }),
    ];
    let mut failing = Vec::new();
    for (name, step) in steps {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
        engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
        advance(&mut engine, shown_at() + Millis(1000));
        let at = shown_at() + Millis(2000);
        step(&mut engine, at);
        let replied = answer_each_card(
            &mut engine,
            Some("r1".to_owned()),
            at,
            T0 + defaults.request_wait_ms - Millis(1),
        );
        if replied != ["r1", "r2"] {
            failing.push(name);
        }
    }
    assert_eq!(failing, Vec::<&str>::new());
}

#[test]
fn a_plain_bubble_making_room_hands_its_request_back_in_the_same_call() {
    let plan = Request {
        kind: RequestKind::Plan,
        lines: Vec::new(),
        questions: Vec::new(),
        truncated: false,
    };
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    engine.hook_event(&ask(A, "r1", plan, "ExitPlanMode"), T0);
    let first = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(first.len(), 1);
    engine.hook_event(&super::stop(B, "Done."), shown_at() + Millis(1000));
    engine.drain_effects();
    let due = shown_at() + Millis(1000) + settings(json!({})).settle_ms;
    engine.tick(due);
    let effects = engine.drain_effects();
    assert_eq!(hidden(&effects), [first[0].id]);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}
