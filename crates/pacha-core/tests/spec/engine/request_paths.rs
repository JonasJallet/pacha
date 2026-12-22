use super::bubbles::waiting;
use super::cards::request_end;
use super::decisions::{ask, decide, reply, shown_request};
use super::held::seen;
use super::{
    A, B, T0, advance, bubbles, command, hidden, hook, kinds, new_engine, question, reminders,
    replies, session, settings, shown_at,
};
use pacha_core::engine::{Action, Bubble, BubbleKind, Effect, ReplyBody, Verdict};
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
    assert_eq!(shown[0].session_id.as_deref(), Some(A));
    assert_eq!(
        replies(&effects),
        [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)]
    );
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
        request.questions[0].labels = labels.iter().map(|&label| label.to_owned()).collect();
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
