use super::bubbles::waiting;
use super::cards::request_end;
use super::decisions::{ask, decide, reply, request_ids, shown_request};
use super::held::seen;
use super::{
    A, B, C, T0, advance, bubbles, command, discreet, hidden, hook, kinds, new_engine, permission,
    question, reminders, replies, session, settings, shown_at, stop,
};
use crate::reader::label;
use pacha_core::engine::{
    Action, Badge, BadgeTone, Bubble, BubbleKind, Command, Effect, ReplyBody, Verdict,
};
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_request_answered_in_the_terminal_before_its_card_shows_nothing() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&request_end(A, Some("r1")), T0 + Millis(100));
    let effects = advance(&mut engine, T0 + Millis(60_000));
    assert_eq!(bubbles(&effects), Vec::<Bubble>::new());
    assert_eq!(replies(&effects), Vec::<Effect>::new());
}

#[test]
fn a_request_that_expires_behind_another_card_never_shows() {
    let mut engine = new_engine(json!({"requestWaitMs": 40_000}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    let effects = advance(&mut engine, T0 + Millis(120_000));
    let shown = bubbles(&effects);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].session_id, Some(A.into()));
    assert_eq!(
        replies(&effects),
        [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)]
    );
}

#[test]
fn a_request_is_handed_back_without_those_of_the_other_sessions() {
    for (what, event) in [
        ("a new request", ask(A, "r3", command(), "Bash")),
        ("the end of the session", hook(A, "SessionEnd")),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
        engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
        engine.hook_event(&event, T0 + Millis(200));
        let gone = reply("r1", ReplyBody::Gone);
        assert_eq!(replies(&engine.drain_effects()), [gone], "{what}");
    }
}

#[test]
fn a_request_that_ends_leaves_those_of_the_other_sessions() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    engine.hook_event(&ask(C, "r3", command(), "Bash"), T0 + Millis(200));
    advance(&mut engine, T0 + Millis(2000));
    engine.hook_event(&request_end(B, Some("r2")), T0 + Millis(2000));
    assert_eq!(engine.drain_effects(), []);
    engine.hook_event(&request_end(A, Some("r1")), T0 + Millis(3000));
    assert_eq!(engine.drain_effects(), [Effect::HideBubble { id: 1 }]);
    let effects = advance(&mut engine, T0 + Millis(4200));
    assert_eq!(replies(&effects), []);
    assert_eq!(request_ids(&bubbles(&effects)), [Some("r3")]);
}

#[test]
fn a_card_that_expires_leaves_its_place_to_the_next_request() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(300_000));
    advance(&mut engine, T0 + Millis(589_999));
    let gone = reply("r1", ReplyBody::Gone);
    let effects = advance(&mut engine, T0 + Millis(590_000));
    assert_eq!(effects, [Effect::HideBubble { id: 1 }, gone]);
    let next = advance(&mut engine, T0 + Millis(591_200));
    assert_eq!(replies(&next), []);
    assert_eq!(request_ids(&bubbles(&next)), [Some("r2")]);
    assert_eq!(bubbles(&next)[0].hide_at, Some(T0 + Millis(890_000)));
}

#[test]
fn a_request_that_expires_leaves_the_card_of_another_session() {
    let mut engine = new_engine(json!({"requestWaitMs": 40_000}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(20_000));
    advance(&mut engine, T0 + Millis(21_000));
    engine.set_environment(&discreet(true), T0 + Millis(21_000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(39_999)));
    assert_eq!(request_ids(&shown), [Some("r2")]);
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(40_000)));
    let effects = advance(&mut engine, T0 + Millis(40_000));
    assert_eq!(effects, [reply("r1", ReplyBody::Gone)]);
    assert!(engine.bubble_shown());
}

#[test]
fn a_rest_or_a_doubt_leaves_the_card_and_the_requests_of_the_other_sessions() {
    let due = T0 + Millis(20_000);
    for (delay, event) in [("doneRestMs", stop(B, "Done.")), ("staleMs", permission(B))] {
        let mut engine = new_engine(json!({(delay): 20_000}));
        engine.hook_event(&event, T0);
        advance(&mut engine, shown_at());
        engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(1000));
        engine.hook_event(&ask(A, "r1", command(), "Bash"), T0 + Millis(10_000));
        engine.hook_event(&ask(C, "r2", command(), "Bash"), T0 + Millis(10_100));
        let shown = bubbles(&advance(&mut engine, due - Millis(1)));
        assert_eq!(request_ids(&shown), [Some("r1")], "{delay}");
        engine.tick(due);
        assert_eq!(engine.drain_effects(), [], "{delay}");
        assert!(engine.bubble_shown(), "{delay}");
    }
}

#[test]
fn an_answer_about_the_hookup_leaves_the_card_and_the_request_behind_it() {
    for answer in [
        Command::HookupLater,
        Command::HookupDone,
        Command::HookupFailed,
    ] {
        let engine = new_engine(json!({}));
        let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
        engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(800));
        engine.command(answer, &[], T0 + Millis(1000));
        assert_eq!(engine.drain_effects(), [], "{answer:?}");
        assert!(engine.bubble_shown(), "{answer:?}");
    }
}

#[test]
fn a_request_that_ends_or_expires_leaves_its_session_waiting() {
    let expiry = T0 + settings(json!({})).request_wait_ms;
    for ends in [true, false] {
        let engine = new_engine(json!({}));
        let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
        if ends {
            engine.hook_event(&request_end(A, Some("r1")), T0 + Millis(1000));
        }
        let effects = advance(&mut engine, expiry);
        assert_eq!(hidden(&effects), [1], "ends: {ends}");
        assert_eq!(bubbles(&effects), [], "ends: {ends}");
        let badge = Badge {
            count: 1,
            tone: BadgeTone::Urgent,
        };
        assert_eq!(engine.view(expiry).badge, Some(badge), "ends: {ends}");
    }
}

#[test]
fn a_card_under_the_pointer_closes_on_time_when_its_request_expires() {
    let expiry = T0 + settings(json!({})).request_wait_ms;
    let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(2000));
    assert_eq!(engine.next_deadline(), Some(expiry));
    let effects = advance(&mut engine, expiry);
    assert_eq!(hidden(&effects), [shown[0].id]);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn a_card_closes_with_its_request_however_late_it_shows() {
    let expiry = T0 + settings(json!({})).request_wait_ms;
    let (_, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    assert_eq!(shown[0].hide_at, Some(expiry));
}

#[test]
fn a_new_request_after_vu_counts_again() {
    let at = shown_at() + Millis(2000);
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.action(&seen(A), at);
    assert!(session(&engine, A, at).unwrap().seen);
    engine.hook_event(&ask(A, "r2", command(), "Bash"), at + Millis(1000));
    assert!(!session(&engine, A, at + Millis(1000)).unwrap().seen);
}

#[test]
fn a_question_the_card_cannot_answer_in_full_shows_no_card() {
    let labelled = |labels: &[&str]| {
        let mut request = question();
        request.questions[0].labels = labels.iter().map(|text| label(text)).collect();
        request
    };
    let mut two_questions = question();
    two_questions.questions.extend(question().questions);
    for (what, request) in [
        ("one choice", labelled(&["Oui"])),
        (
            "four choices",
            labelled(&["Oui", "Non", "Plus tard", "Jamais"]),
        ),
        ("two questions", two_questions),
    ] {
        let engine = new_engine(json!({}));
        let (_, shown) = shown_request(A, "r1", request, "AskUserQuestion", engine);
        assert_eq!(shown.len(), 1, "{what}");
        assert_eq!(shown[0].decision, None, "{what}");
    }
}

#[test]
fn an_answered_request_is_seen_and_not_reminded() {
    let at = shown_at() + Millis(2000);
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(reminders()));
    engine.registry_record(&waiting(A, 111, at), at);
    engine.action(&decide("r1", Verdict::Allow), at);
    assert!(session(&engine, A, at).unwrap().seen);
    let later = bubbles(&advance(&mut engine, T0 + Millis(800_000)));
    assert_eq!(kinds(&later), [BubbleKind::Decided]);
}

#[test]
fn a_session_resumed_right_after_its_end_shows_its_cards() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "SessionStart"), T0 - Millis(5000));
    engine.hook_event(&hook(A, "SessionEnd"), T0 - Millis(2000));
    engine.hook_event(&hook(A, "SessionStart"), T0 - Millis(1000));
    let (_, shown) = shown_request(A, "r1", command(), "Bash", engine);
    assert_eq!(shown.len(), 1);
    assert!(shown[0].decision.is_some());
}
