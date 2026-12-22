use super::{
    A, T0, advance, bubbles, command, discreet, hook, new_engine, question, replies, settings,
    shown_at,
};
use crate::reader::line;
use pacha_core::engine::{Action, Bubble, DecisionCard, Effect, Engine, ReplyBody, Verdict};
use pacha_core::reader::{HookEvent, Line, Request, RequestKind, Tone};
use pacha_core::time::Millis;
use serde_json::json;

fn request(kind: RequestKind, lines: Vec<Line>) -> Request {
    Request {
        kind,
        lines,
        questions: Vec::new(),
        truncated: false,
    }
}

fn card(kind: RequestKind, tool: &str, lines: Vec<Line>) -> DecisionCard {
    DecisionCard {
        request_id: "r1".to_owned(),
        kind,
        tool: tool.to_owned(),
        name: "test".to_owned(),
        lines,
        choices: None,
        masked: false,
        truncated: false,
    }
}

fn ask(engine: &mut Engine, request: Request, tool: &str, detail: &str) -> Vec<Bubble> {
    let event = HookEvent {
        tool: Some(tool.to_owned()),
        tool_detail: detail.to_owned(),
        request_id: Some("r1".to_owned()),
        request: Some(request),
        ..hook(A, "PermissionRequest")
    };
    engine.hook_event(&event, T0);
    bubbles(&advance(engine, shown_at()))
}

fn decide(engine: &mut Engine, value: Verdict, at: Millis) {
    let action = Action::Decide {
        request_id: "r1".to_owned(),
        value,
    };
    engine.action(&action, at);
}

fn answer(engine: &mut Engine, label: &str, at: Millis) {
    let action = Action::Answer {
        request_id: "r1".to_owned(),
        label: label.to_owned(),
    };
    engine.action(&action, at);
}

fn reply(body: ReplyBody) -> Effect {
    Effect::Reply {
        request_id: "r1".to_owned(),
        body,
    }
}

pub(super) fn request_end(session_id: &str, request_id: Option<&str>) -> HookEvent {
    HookEvent {
        request_id: request_id.map(str::to_owned),
        ..hook(session_id, "RequestEnd")
    }
}

#[test]
fn an_edit_request_shows_the_edit_card() {
    let lines = vec![line("- old", Tone::Removed), line("+ new", Tone::Added)];
    let edit = request(RequestKind::Edit, lines.clone());
    let shown = ask(&mut new_engine(json!({})), edit, "Edit", "src/main.rs");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux modifier ce fichier ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Edit, "Edit", lines))
    );
}

#[test]
fn a_write_request_shows_the_write_card() {
    let lines = vec![line("hello", Tone::Added)];
    let write = request(RequestKind::Write, lines.clone());
    let shown = ask(&mut new_engine(json!({})), write, "Write", "notes.txt");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux créer ce fichier ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Write, "Write", lines))
    );
}

#[test]
fn another_tool_request_shows_the_generic_card() {
    let lines = vec![line("https://example.com", Tone::Plain)];
    let other = request(RequestKind::Other, lines.clone());
    let shown = ask(
        &mut new_engine(json!({})),
        other,
        "WebFetch",
        "https://example.com",
    );
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].lines, ["Je peux utiliser WebFetch ?"]);
    assert_eq!(
        shown[0].decision,
        Some(card(RequestKind::Other, "WebFetch", lines))
    );
}

#[test]
fn a_click_on_the_card_of_any_tool_is_answered() {
    for kind in [
        RequestKind::Command,
        RequestKind::Edit,
        RequestKind::Write,
        RequestKind::Other,
    ] {
        for (value, body) in [
            (Verdict::Allow, ReplyBody::Allow),
            (Verdict::Deny, ReplyBody::Deny),
        ] {
            let mut engine = new_engine(json!({}));
            ask(&mut engine, request(kind, Vec::new()), "Tool", "x");
            decide(&mut engine, value, shown_at() + Millis(1000));
            let replied = replies(&engine.drain_effects());
            assert_eq!(replied, [reply(body)], "{kind:?} {value:?}");
        }
    }
}

#[test]
fn allow_or_deny_on_a_question_is_refused() {
    let mut engine = new_engine(json!({}));
    let shown = ask(&mut engine, question(), "AskUserQuestion", "");
    assert!(shown[0].decision.is_some());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(1000));
    decide(&mut engine, Verdict::Deny, shown_at() + Millis(2000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    answer(&mut engine, "Oui", shown_at() + Millis(3000));
    let answered = ReplyBody::Answer {
        label: "Oui".to_owned(),
    };
    assert_eq!(replies(&engine.drain_effects()), [reply(answered)]);
}

#[test]
fn allow_or_deny_on_a_plan_is_refused() {
    let plan = request(RequestKind::Plan, Vec::new());
    let mut engine = new_engine(json!({}));
    let shown = ask(&mut engine, plan, "ExitPlanMode", "");
    assert_eq!(shown[0].decision, None);
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(1000));
    decide(&mut engine, Verdict::Deny, shown_at() + Millis(2000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    engine.hook_event(&request_end(A, Some("r1")), shown_at() + Millis(3000));
    assert_eq!(
        engine.drain_effects(),
        [Effect::HideBubble { id: shown[0].id }]
    );
}

#[test]
fn an_answer_outside_a_question_is_refused() {
    let carried = Request {
        questions: question().questions,
        ..command()
    };
    let mut engine = new_engine(json!({}));
    ask(&mut engine, carried, "Bash", "git push");
    answer(&mut engine, "Oui", shown_at() + Millis(1000));
    answer(&mut engine, "git push", shown_at() + Millis(1500));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}

#[test]
fn turning_discreet_off_during_a_card_shows_it_in_full() {
    let gap = settings(json!({})).gap_ms;
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    let first = ask(&mut engine, command(), "Bash", "git push");
    assert!(first[0].decision.as_ref().unwrap().masked);
    engine.set_environment(&discreet(false), shown_at() + Millis(1000));
    assert_eq!(
        engine.drain_effects(),
        [Effect::HideBubble { id: first[0].id }]
    );
    let again = bubbles(&advance(&mut engine, shown_at() + Millis(1000) + gap));
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].lines, ["Je peux lancer ça ?"]);
    let lines = vec![line("git push", Tone::Plain)];
    assert_eq!(
        again[0].decision,
        Some(card(RequestKind::Command, "Bash", lines))
    );
}

#[test]
fn a_request_end_with_another_id_changes_nothing() {
    let mut engine = new_engine(json!({}));
    ask(&mut engine, command(), "Bash", "git push");
    engine.hook_event(&request_end(A, Some("zz")), shown_at() + Millis(1000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}

#[test]
fn a_request_end_without_an_id_changes_nothing() {
    let mut engine = new_engine(json!({}));
    ask(&mut engine, command(), "Bash", "git push");
    engine.hook_event(&request_end(A, None), shown_at() + Millis(1000));
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert!(engine.bubble_shown());
    decide(&mut engine, Verdict::Allow, shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), [reply(ReplyBody::Allow)]);
}
