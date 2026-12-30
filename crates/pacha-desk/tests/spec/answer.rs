use std::path::Path;
use std::time::Duration;

use super::common::{Scratch, quiet_desk};
use pacha_core::basics;
use pacha_core::engine::{Action, Effect, Engine};
use pacha_core::host::Host;
use pacha_core::reader::{Hook, parse_hook};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use pacha_desk::request::{decision_output, new_id, tag_payload, wait_reply};
use serde_json::{Map, Value, json};

const NOW: Millis = Millis(1_800_000_000_000);
const QUESTION: &str = "Je continue ?";

fn waiting_engine() -> Engine {
    let shipped = basics::parse(include_str!("../../../../data/settings.json")).unwrap();
    let settings = Settings::read(shipped.as_object().unwrap()).unwrap();
    Engine::new(settings, Phrases::read(&Map::new()), Format::default())
}

fn answers_after_a_click(runtime: &Path, label: &str) -> Value {
    let input = json!({"questions": [{
        "question": QUESTION, "options": [{"label": label}, {"label": "Autre"}],
    }]});
    let payload = json!({
        "session_id": "s1", "hook_event_name": "PermissionRequest",
        "tool_name": "AskUserQuestion", "tool_input": input,
    });
    let id = new_id();
    let tagged = tag_payload(&payload.to_string(), &id).unwrap();
    let Some(Hook::Event(event)) = parse_hook(&tagged) else {
        panic!("not an event: {tagged}");
    };
    let sent = event.request.as_ref().unwrap().questions[0].labels[0]
        .sent
        .clone();

    let mut engine = waiting_engine();
    engine.hook_event(&event, NOW);
    let click = Action::Answer {
        request_id: id.clone(),
        label: sent,
    };
    engine.action(&click, NOW);
    let body = engine
        .drain_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Reply { request_id, body } if request_id == id => Some(body),
            _ => None,
        })
        .expect("a reply");

    quiet_desk()
        .reply(&runtime.to_string_lossy(), &id, &body)
        .unwrap();
    let reply = wait_reply(runtime, &id, Duration::from_secs(2), || true).expect("its file");
    let output = decision_output("AskUserQuestion", &input, &reply).expect("an answer");
    output["hookSpecificOutput"]["decision"]["updatedInput"]["answers"].clone()
}

#[test]
fn a_label_reaches_claude_as_it_was_written() {
    let scratch = Scratch::new();
    for label in [
        "\u{a0}Oui\u{a0}",
        "\tOui\tvite",
        "Oui\nvite\n",
        "Oui\u{200b}",
        "e\u{301}",
        "\"Oui\"",
        r"C:\Oui\n",
        &"x".repeat(80),
        &"x".repeat(81),
        "⚠\u{fe0f} Forcer",
        "👨\u{200d}💻 Coder",
        "1\u{fe0f}\u{20e3} Un",
        "👍\u{1f3fb} Oui",
    ] {
        let answers = answers_after_a_click(&scratch.0, label);
        assert_eq!(answers, json!({ QUESTION: label }), "{label:?}");
    }
}

#[test]
fn the_card_offers_only_what_the_hook_accepts() {
    let options = json!([{"label": "Oui"}, {"label": "Non"}]);
    let asked = |question: Value| json!({"question": question, "options": options});
    for questions in [
        json!([asked(json!(QUESTION))]),
        json!([asked(json!(""))]),
        json!([asked(json!(QUESTION)), "no"]),
        json!(["no", asked(json!(QUESTION))]),
        json!([asked(json!(3))]),
        json!([asked(json!(null))]),
        json!([{"options": options}]),
        json!([[asked(json!(QUESTION))]]),
    ] {
        let input = json!({"questions": questions});
        let payload = json!({
            "session_id": "s1", "hook_event_name": "PermissionRequest",
            "tool_name": "AskUserQuestion", "tool_input": input,
        });
        let Some(Hook::Event(event)) = parse_hook(&payload.to_string()) else {
            panic!("not an event: {payload}");
        };
        let offered = !event.request.unwrap().questions[0].labels.is_empty();
        let reply = json!({"decision": "answer", "label": "Oui"});
        let accepted = decision_output("AskUserQuestion", &input, &reply).is_some();
        assert_eq!(offered, accepted, "{questions}");
    }
}
