use super::{A, PATHS, act, advance, boot, bubbles, deliver, hook, outputs, running, session_of};
use pacha_core::brain::{Action, Brain, Output};
use pacha_core::engine::Verdict;
use pacha_core::host::ChangeKind;
use pacha_core::memory::Memory;
use serde_json::json;

pub(super) fn drop_event(brain: &mut Brain<Memory>, name: &str, text: &str) {
    brain
        .host_mut()
        .put(&format!("{}/{name}", PATHS.events), text);
    brain
        .host_mut()
        .emit(&PATHS.events, name, ChangeKind::Written);
    deliver(brain);
}

pub(super) fn ask(brain: &mut Brain<Memory>, tool: &str, input: &serde_json::Value) {
    let text = hook(
        A,
        "PermissionRequest",
        json!({"tool_name": tool, "tool_input": input, "pacha_request": "r1-1"}),
    );
    drop_event(brain, "1.json", &text);
    advance(brain, 2000);
}

pub(super) fn replies(brain: &Brain<Memory>) -> Vec<(String, String)> {
    let requests = format!("{}/requests/", PATHS.runtime);
    brain
        .host()
        .files()
        .into_iter()
        .filter(|(path, _)| path.starts_with(&requests))
        .collect()
}

#[test]
fn the_verdict_chosen_on_a_card_is_the_one_written_back() {
    for (value, body) in [
        ("allow", r#"{"decision":"allow"}"#),
        ("deny", r#"{"decision":"deny"}"#),
    ] {
        let mut brain = boot(|_| {});
        ask(&mut brain, "Bash", &json!({"command": "git push"}));
        act(
            &mut brain,
            Action::Decide {
                request_id: "r1-1".into(),
                value: Verdict::named(value).unwrap(),
            },
        );
        assert_eq!(
            replies(&brain),
            [(
                format!("{}/requests/r1-1.json", PATHS.runtime),
                body.to_owned()
            )],
            "{value}"
        );
        let (_, errors, last_error) = running(&brain);
        assert_eq!(errors, 0, "{last_error:?}");
        brain.stop(brain.host().time());
    }
}

#[test]
fn an_answer_chosen_on_a_card_is_written_back_with_its_label() {
    let mut brain = boot(|_| {});
    let question = json!({"questions": [
        {"question": "Je crée salut.txt ?", "header": "Fichier",
         "options": [{"label": "Oui"}, {"label": "Non"}], "multiSelect": false},
    ]});
    ask(&mut brain, "AskUserQuestion", &question);
    act(
        &mut brain,
        Action::Answer {
            request_id: "r1-1".into(),
            label: "Oui".to_owned(),
        },
    );
    assert_eq!(
        replies(&brain),
        [(
            format!("{}/requests/r1-1.json", PATHS.runtime),
            r#"{"decision":"answer","label":"Oui"}"#.to_owned()
        )]
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_command_of_another_tool_asks_with_the_name_of_the_tool() {
    let mut brain = boot(|_| {});
    ask(&mut brain, "mcp__prod-db__run", &json!({"command": "ls"}));
    let seen = outputs(&mut brain);
    let bubble = bubbles(&seen).last().copied().expect("a bubble");
    assert_eq!(bubble.lines, ["Je peux utiliser mcp__prod-db__run ?"]);
    let card = bubble.decision.as_ref().expect("a card");
    assert_eq!(card.lines[0].text, "command: ls");
    brain.stop(brain.host().time());
}

#[test]
fn seeing_a_session_marks_it_seen() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &hook(A, "Stop", json!({})));
    advance(&mut brain, 2000);
    let before = outputs(&mut brain);
    assert_eq!(session_of(&before, A).map(|line| line.seen), Some(false));
    act(
        &mut brain,
        Action::Seen {
            session_id: A.into(),
        },
    );
    let after = outputs(&mut brain);
    assert_eq!(session_of(&after, A).map(|line| line.seen), Some(true));
    brain.stop(brain.host().time());
}

#[test]
fn a_bubble_under_the_pointer_stays_until_the_pointer_leaves() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &hook(A, "Stop", json!({})));
    advance(&mut brain, 2000);
    let shown = outputs(&mut brain);
    assert!(
        shown
            .iter()
            .any(|output| matches!(output, Output::ShowBubble(_)))
    );
    act(&mut brain, Action::BubbleHover { on: true });
    advance(&mut brain, 30_000);
    let held = outputs(&mut brain);
    assert!(
        !held
            .iter()
            .any(|output| matches!(output, Output::HideBubble(_))),
        "{held:?}"
    );
    act(&mut brain, Action::BubbleHover { on: false });
    advance(&mut brain, 11_000);
    let left = outputs(&mut brain);
    assert!(
        left.iter()
            .any(|output| matches!(output, Output::HideBubble(_))),
        "{left:?}"
    );
    brain.stop(brain.host().time());
}
