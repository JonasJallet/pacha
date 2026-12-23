use super::{CALLING, DONE, LOST, allow, decide, face, gone, last_bubble, request, written};
use crate::conductor::window::{drop_event, replies};
use crate::conductor::{
    A, B, BOOT, Boot, PATHS, act, advance, boot, boot_with, bubbles, count, deliver, hook,
    last_board, outputs, record,
};
use pacha_core::brain::{Brain, Output};
use pacha_core::engine::{Bubble, Verdict};
use pacha_core::host::ChangeKind;
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use serde_json::json;

fn of_agent(id: &str, command: &str) -> String {
    let fields = json!({
        "tool_name": "Bash", "tool_input": {"command": command}, "agent_id": "a1b2",
        "pacha_request": id
    });
    hook(A, "PermissionRequest", fields)
}

fn card(bubble: &Bubble) -> Option<&str> {
    let decision = bubble.decision.as_ref()?;
    Some(decision.request_id.as_str())
}

#[test]
fn two_agents_are_answered_one_after_the_other_through_an_end_of_turn() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    let tasks = json!([
        {"type": "subagent", "status": "running"}, {"type": "subagent", "status": "running"}
    ]);
    let over = hook(A, "Stop", json!({"background_tasks": tasks}));
    drop_event(&mut brain, "3.json", &over);
    advance(&mut brain, 5000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r41-1"));
    assert_eq!(replies(&brain), []);
    act(&mut brain, allow("r41-1"));
    assert_eq!(last_bubble(&mut brain).lines, [DONE]);
    advance(&mut brain, 5000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r42-1"));
    act(&mut brain, decide("r42-1", Verdict::Allow));
    let allowed = |id| written(id, r#"{"decision":"allow"}"#);
    assert_eq!(replies(&brain), [allowed("r41-1"), allowed("r42-1")]);
}

#[test]
fn an_agent_that_was_stopped_leaves_its_place_at_the_next_event() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    advance(&mut brain, 2000);
    let shown = last_bubble(&mut brain);
    assert_eq!(card(&shown), Some("r41-1"));
    gone(&mut brain, 41);
    drop_event(
        &mut brain,
        "3.json",
        &hook(A, "UserPromptSubmit", json!({})),
    );
    let hidden = Output::HideBubble(shown.id);
    assert_eq!(count(&outputs(&mut brain), &hidden), 1);
    advance(&mut brain, 2000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r42-1"));
}

const UNSENT: &str = "Ta réponse n'est pas partie. Je te repose la question.";

fn cards(brain: &mut Brain<Memory>) -> Vec<String> {
    let seen = outputs(brain);
    let shown = bubbles(&seen);
    let ids = shown.iter().filter_map(|bubble| card(bubble));
    ids.map(str::to_owned).collect()
}

fn waits_since(seen: &[Output]) -> Option<Millis> {
    let line = last_board(seen)?.view.sessions.first()?;
    Some(line.since)
}

#[test]
fn a_stopped_agent_does_not_keep_the_card_of_another_session() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    advance(&mut brain, 2000);
    assert_eq!(cards(&mut brain), ["r41-1"]);
    gone(&mut brain, 41);
    drop_event(&mut brain, "2.json", &request(B, "r42-1"));
    advance(&mut brain, 3000);
    assert_eq!(cards(&mut brain), ["r42-1"]);
}

#[test]
fn a_stopped_agent_gets_no_card_when_its_turn_comes() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    drop_event(&mut brain, "3.json", &of_agent("r43-1", "make three"));
    advance(&mut brain, 2000);
    gone(&mut brain, 42);
    act(&mut brain, allow("r41-1"));
    advance(&mut brain, 5000);
    assert_eq!(cards(&mut brain), ["r41-1", "r43-1"]);
}

#[test]
fn a_stopped_agent_leaves_when_the_registry_speaks() {
    let path = format!("{}/101.json", PATHS.registry);
    let status = |name: &str, at: i64| {
        let fields = json!({"status": name, "statusUpdatedAt": at});
        record(A, 101, fields)
    };
    let mut brain = boot(|world| {
        world.mkdir(&PATHS.registry);
        world.put(&path, &status("busy", T0.0 - 1000));
    });
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    advance(&mut brain, 2000);
    let shown = last_bubble(&mut brain);
    gone(&mut brain, 41);
    let now = brain.host().time();
    brain.host_mut().put(&path, &status("busy", now.0 + 10));
    let registry = &PATHS.registry;
    brain
        .host_mut()
        .emit(registry, "101.json", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let hidden = Output::HideBubble(shown.id);
    assert_eq!(count(&outputs(&mut brain), &hidden), 1);
}

#[test]
fn an_answer_that_could_not_be_written_brings_the_card_of_an_agent_back() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    advance(&mut brain, 500);
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    advance(&mut brain, 2000);
    let since = waits_since(&outputs(&mut brain));
    assert!(since.is_some());
    let requests = format!("{}/requests/", PATHS.runtime);
    brain.host_mut().fail(Operation::Reply, &requests);
    act(&mut brain, allow("r41-1"));
    let seen = outputs(&mut brain);
    let told = bubbles(&seen).last().map(|told| told.lines.clone());
    assert_eq!(told, Some(vec![UNSENT.to_owned()]));
    assert_eq!(face(&seen), CALLING);
    assert_eq!(waits_since(&seen), since);
    brain.host_mut().heal();
    advance(&mut brain, 9000);
    assert_eq!(cards(&mut brain), [""; 0]);
    advance(&mut brain, 3000);
    assert_eq!(cards(&mut brain), ["r41-1"]);
    act(&mut brain, allow("r41-1"));
    assert_eq!(last_bubble(&mut brain).lines, [DONE]);
    let allowed = written("r41-1", r#"{"decision":"allow"}"#);
    assert_eq!(replies(&brain), [allowed]);
    advance(&mut brain, 3000);
    assert_eq!(cards(&mut brain), ["r42-1"]);
}

#[test]
fn an_answer_to_a_stopped_agent_brings_nothing_back() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    advance(&mut brain, 2000);
    gone(&mut brain, 41);
    act(&mut brain, decide("r41-1", Verdict::Deny));
    assert_eq!(last_bubble(&mut brain).lines, [LOST]);
    advance(&mut brain, 60_000);
    assert_eq!(cards(&mut brain), [""; 0]);
    assert_eq!(replies(&brain), []);
}

#[test]
fn an_answer_that_did_not_leave_is_told_in_every_language_and_tone() {
    let english = "Your answer was not sent. I will ask you again.";
    let japanese = "回答を送れませんでした。もう一度お聞きします。";
    for (language, line) in [("fr", UNSENT), ("en", english), ("ja", japanese)] {
        for tone in ["polite", "sober"] {
            let options = Boot {
                start_language: Some(language),
                ..BOOT
            };
            let prepare = |world: &mut Memory| {
                world.put(&PATHS.user_settings, &json!({"tone": tone}).to_string());
            };
            let mut brain = boot_with(prepare, options);
            drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
            advance(&mut brain, 2000);
            let requests = format!("{}/requests/", PATHS.runtime);
            brain.host_mut().fail(Operation::Reply, &requests);
            act(&mut brain, allow("r41-1"));
            assert_eq!(last_bubble(&mut brain).lines, [line], "{language} {tone}");
        }
    }
}
