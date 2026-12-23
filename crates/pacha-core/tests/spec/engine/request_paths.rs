use super::bubbles::{busy, waiting};
use super::cards::request_end;
use super::decisions::{answer, ask, decide, reply, request_ids, shown_request};
use super::held::seen;
use super::{
    A, B, C, T0, advance, bubbles, command, discreet, hidden, hook, kinds, new_engine, permission,
    question, reminders, replies, session, settings, shown_at, stop,
};
use crate::reader::label;
use pacha_core::engine::{
    Action, Badge, BadgeTone, Bubble, BubbleKind, Command, Effect, Engine, Mood, ReplyBody, Verdict,
};
use pacha_core::time::Millis;
use serde_json::json;

const ANOTHER: &str = "Une autre question attend dans le terminal.";

fn allow_and_look(
    engine: &mut Engine,
    request_id: &str,
    at: Millis,
) -> (Option<bool>, Vec<Bubble>) {
    engine.drain_effects();
    engine.action(&decide(request_id, Verdict::Allow), at);
    let told = bubbles(&engine.drain_effects());
    (session(engine, A, at).map(|line| line.seen), told)
}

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

#[test]
fn a_session_with_another_request_left_in_the_terminal_still_calls() {
    let sent = ReplyBody::Answer {
        label: "Non".to_owned(),
    };
    for (request, tool, click, body, line) in [
        (
            command(),
            "Bash",
            decide("r2", Verdict::Allow),
            ReplyBody::Allow,
            "Validé",
        ),
        (
            command(),
            "Bash",
            decide("r2", Verdict::Deny),
            ReplyBody::Deny,
            "Refusé · Claude attend tes instructions",
        ),
        (
            question(),
            "AskUserQuestion",
            answer("r2", "Non"),
            sent,
            "« Non » envoyé à Claude",
        ),
    ] {
        for later in [Millis(1000), Millis(6000)] {
            let first = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
            let mut engine = first.0;
            engine.hook_event(&ask(A, "r2", request.clone(), tool), shown_at() + later);
            let at = shown_at() + later + Millis(3000);
            let mut told = advance(&mut engine, at);
            engine.action(&click, at);
            told.extend(engine.drain_effects());
            assert_eq!(
                replies(&told),
                [reply("r1", ReplyBody::Gone), reply("r2", body.clone())]
            );
            let told = bubbles(&told).pop().unwrap();
            assert_eq!(told.kind, BubbleKind::Decided);
            assert_eq!(told.lines, [line, ANOTHER]);
            assert_eq!(told.mood, Mood::Waiting);
            assert_eq!(told.hide_at, Some(at + Millis(10_000)));
            assert!(!session(&engine, A, at).unwrap().seen, "{line} {later:?}");
            let badge = Badge {
                count: 1,
                tone: BadgeTone::Urgent,
            };
            assert_eq!(engine.view(at).badge, Some(badge));
        }
    }
}

#[test]
fn a_request_left_in_the_terminal_is_not_forgotten_with_the_next_ones() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    let mut at = shown_at();
    for next in ["r2", "r3", "r4"] {
        at = at + Millis(6000);
        engine.hook_event(&ask(A, next, command(), "Bash"), at);
        let (seen, told) = allow_and_look(&mut engine, next, at + Millis(3000));
        assert_eq!(seen, Some(false), "{next}");
        assert_eq!(told[0].lines, ["Validé", ANOTHER], "{next}");
    }
}

#[test]
fn a_request_that_could_not_be_read_waits_in_the_terminal_beside_the_card() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.hook_event(&hook(A, "PermissionRequest"), shown_at() + Millis(1000));
    assert_eq!(engine.drain_effects(), []);
    let (seen, told) = allow_and_look(&mut engine, "r1", shown_at() + Millis(2000));
    assert_eq!(seen, Some(false));
    assert_eq!(told[0].lines, ["Validé", ANOTHER]);
}

#[test]
fn a_session_that_works_again_has_nothing_left_in_the_terminal() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    let at = shown_at() + Millis(1000);
    engine.hook_event(&ask(A, "r2", command(), "Bash"), at);
    let (seen, _) = allow_and_look(&mut engine, "r2", at + Millis(1000));
    assert_eq!(seen, Some(false));
    engine.registry_record(&busy(A, 111, at + Millis(2000)), at + Millis(2000));
    engine.hook_event(&ask(A, "r3", command(), "Bash"), at + Millis(3000));
    let (seen, told) = allow_and_look(&mut engine, "r3", at + Millis(4000));
    assert_eq!(seen, Some(true));
    assert_eq!(told[0].lines, ["Validé · Claude continue"]);
    assert_eq!(told[0].mood, Mood::Happy);
}

#[test]
fn the_bubble_of_an_answer_goes_with_the_question_it_tells_of() {
    let at = shown_at() + Millis(1000);
    for (other, asked, hides) in [(true, "r2", true), (false, "r1", false)] {
        let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
        if other {
            engine.hook_event(&ask(A, "r2", command(), "Bash"), at);
        }
        let (_, told) = allow_and_look(&mut engine, asked, at + Millis(1000));
        assert_eq!(told[0].lines.len() == 2, other);
        engine.registry_record(&busy(A, 111, at + Millis(1500)), at + Millis(1500));
        let gone = hidden(&engine.drain_effects());
        assert_eq!(gone.contains(&told[0].id), hides, "another one: {other}");
        assert_eq!(engine.bubble_shown(), !hides, "another one: {other}");
    }
}

#[test]
fn a_request_marked_seen_or_asked_twice_is_not_another_one() {
    let at = shown_at() + Millis(1000);
    for (what, before, next) in [
        ("seen", vec![seen(A)], "r2"),
        ("seen after the second", vec![seen(A)], "r3"),
        ("asked twice", vec![], "r1"),
    ] {
        let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
        if next == "r3" {
            engine.hook_event(&ask(A, "r2", command(), "Bash"), at);
        }
        for action in &before {
            engine.action(action, at + Millis(1000));
        }
        engine.hook_event(&ask(A, next, command(), "Bash"), at + Millis(2000));
        let (seen, told) = allow_and_look(&mut engine, next, at + Millis(3000));
        assert_eq!(seen, Some(true), "{what}");
        assert_eq!(told[0].lines, ["Validé · Claude continue"], "{what}");
    }
}
