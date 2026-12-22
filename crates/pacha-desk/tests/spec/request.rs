#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_core::ids::RequestId;
use pacha_core::js::JSON_DEPTH;
use pacha_desk::request::{
    REQUESTS, decision_output, new_id, read_payload, tag_payload, valid_id, wait_reply, write_reply,
};
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        let path = std::env::temp_dir().join(format!(
            "pacha-request-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Scratch(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn questions() -> Value {
    json!([{"question": "Je crée salut.txt ?", "header": "Fichier", "options": [{"label": "Oui"}, {"label": "Non"}], "multiSelect": false}])
}

#[test]
fn a_reply_round_trip_gives_the_allow_output() {
    let scratch = Scratch::new();
    let id = new_id();
    assert!(valid_id(&id), "{id}");
    write_reply(&scratch.0, &id, &json!({"decision": "allow"})).unwrap();
    let reply = wait_reply(&scratch.0, &id, Duration::from_secs(2), || true).expect("a reply");
    assert!(
        !scratch.0.join(REQUESTS).join(format!("{id}.json")).exists(),
        "the reply is consumed"
    );
    let output = decision_output("Bash", &json!({"command": "git push"}), &reply).unwrap();
    assert_eq!(
        output,
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    );
}

#[cfg(unix)]
#[test]
fn the_requests_folder_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    write_reply(&scratch.0, &"r1-2".into(), &json!({"decision": "allow"})).unwrap();
    let mode = std::fs::metadata(scratch.0.join(REQUESTS))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o700);
}

#[test]
fn a_deny_output_interrupts_with_the_message() {
    let output = decision_output(
        "Bash",
        &json!({"command": "rm -rf /"}),
        &json!({"decision": "deny"}),
    )
    .unwrap();
    assert_eq!(
        output["hookSpecificOutput"]["decision"],
        json!({"behavior": "deny", "message": "Denied from the Pacha bubble.", "interrupt": true})
    );
}

#[test]
fn an_answer_echoes_the_questions_with_the_chosen_label() {
    let input = json!({"questions": questions()});
    let output = decision_output(
        "AskUserQuestion",
        &input,
        &json!({"decision": "answer", "label": "Oui"}),
    )
    .unwrap();
    assert_eq!(
        output["hookSpecificOutput"]["decision"],
        json!({
            "behavior": "allow",
            "updatedInput": {"questions": questions(), "answers": {"Je crée salut.txt ?": "Oui"}},
        })
    );
    assert_eq!(
        decision_output(
            "Bash",
            &json!({}),
            &json!({"decision": "answer", "label": "Oui"})
        ),
        None
    );
}

#[test]
fn gone_gives_no_output() {
    let scratch = Scratch::new();
    write_reply(&scratch.0, &"r1-3".into(), &json!({"decision": "gone"})).unwrap();
    assert_eq!(
        wait_reply(&scratch.0, &"r1-3".into(), Duration::from_secs(2), || true),
        None
    );
    assert_eq!(
        decision_output("Bash", &json!({}), &json!({"decision": "gone"})),
        None
    );
    write_reply(&scratch.0, &"r1-10".into(), &json!({"label": "Oui"})).unwrap();
    assert_eq!(
        wait_reply(&scratch.0, &"r1-10".into(), Duration::from_secs(2), || true),
        Some(json!({"label": "Oui"})),
        "only \"gone\" is swallowed"
    );
}

#[test]
fn an_invalid_id_is_refused() {
    let scratch = Scratch::new();
    for text in ["", "../escape", "R1", "a/b", &"x".repeat(65)] {
        let id = RequestId::from(text);
        assert!(!valid_id(&id), "{id}");
        assert!(
            write_reply(&scratch.0, &id, &json!({"decision": "allow"})).is_err(),
            "{id}"
        );
    }
}

#[test]
fn waiting_stops_when_the_cat_is_gone() {
    let scratch = Scratch::new();
    let start = Instant::now();
    assert_eq!(
        wait_reply(&scratch.0, &"r1-4".into(), Duration::from_secs(30), || {
            false
        }),
        None
    );
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn waiting_stops_at_the_limit() {
    let scratch = Scratch::new();
    let start = Instant::now();
    assert_eq!(
        wait_reply(
            &scratch.0,
            &"r1-5".into(),
            Duration::from_millis(300),
            || true
        ),
        None
    );
    let waited = start.elapsed();
    assert!(
        waited >= Duration::from_millis(300) && waited < Duration::from_secs(2),
        "{waited:?}"
    );
}

#[test]
fn a_payload_is_tagged_and_its_long_texts_clipped() {
    let payload =
        json!({"session_id": "s", "hook_event_name": "PermissionRequest", "tool_name": "Write",
        "tool_input": {"file_path": "/tmp/a", "content": "x".repeat(50_000)}})
        .to_string();
    let text = tag_payload(&payload, &"r1-6".into()).unwrap();
    assert!(
        text.starts_with("{\"pacha_request\":\"r1-6\""),
        "the id comes first: {}",
        &text[..40]
    );
    let tagged: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(tagged["pacha_request"], "r1-6");
    assert_eq!(tagged["pacha_clipped"], true);
    assert_eq!(
        tagged["tool_input"]["content"]
            .as_str()
            .unwrap()
            .chars()
            .count(),
        12_000
    );
    assert_eq!(tagged["tool_input"]["file_path"], "/tmp/a");
    let small: Value = serde_json::from_str(
        &tag_payload(
            &json!({"tool_input": {"command": "ls"}}).to_string(),
            &"r1-9".into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(small.get("pacha_clipped").is_none(), "{small}");
    assert_eq!(tag_payload("[1, 2]", &"r1-7".into()), None);
    assert_eq!(tag_payload("not json", &"r1-8".into()), None);
}

#[test]
fn every_long_text_of_a_payload_is_clipped_not_only_the_first() {
    let long = "x".repeat(20_000);
    let payload = json!({"tool_input": {
        "edits": [
            {"old_string": long, "new_string": long},
            {"old_string": long, "new_string": "y"},
        ],
        "first": long, "second": long,
    }})
    .to_string();
    let tagged: Value =
        serde_json::from_str(&tag_payload(&payload, &"r2-1".into()).unwrap()).unwrap();
    let length = |value: &Value| value.as_str().unwrap().chars().count();
    let input = &tagged["tool_input"];
    for text in [
        &input["edits"][0]["old_string"],
        &input["edits"][0]["new_string"],
        &input["edits"][1]["old_string"],
        &input["first"],
        &input["second"],
    ] {
        assert_eq!(length(text), 12_000);
    }
    assert_eq!(input["edits"][1]["new_string"], "y");
}

fn permission_as_deep_as(depth: usize) -> String {
    let arrays = depth - 2;
    format!(
        r#"{{"session_id":"s","hook_event_name":"PermissionRequest","tool_name":"mcp__files__write","tool_input":{{"payload":{}0{}}}}}"#,
        "[".repeat(arrays),
        "]".repeat(arrays)
    )
}

#[test]
fn a_permission_request_as_deep_as_the_core_reads_is_tagged() {
    let small = std::thread::Builder::new().stack_size(512 * 1024);
    let worker = small
        .spawn(|| {
            let tagged = tag_payload(&permission_as_deep_as(JSON_DEPTH), &"r1".into())
                .expect("a request at the bound is tagged");
            let read = read_payload(&tagged).expect("and read back");
            assert_eq!(read["pacha_request"], "r1");
            assert_eq!(read["tool_name"], "mcp__files__write");
            drop(read);
            assert_eq!(
                tag_payload(&permission_as_deep_as(JSON_DEPTH + 1), &"r1".into()),
                None,
                "one level more is left untagged, as beyond 128 levels before"
            );
        })
        .unwrap();
    worker.join().unwrap();
}

#[test]
fn the_decisions_are_written_byte_for_byte() {
    let written = |tool: &str, input: &Value, reply: Value| {
        decision_output(tool, input, &reply).unwrap().to_string()
    };
    assert_eq!(
        written("Bash", &json!({}), json!({"decision": "allow"})),
        r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}"#
    );
    assert_eq!(
        written("Bash", &json!({}), json!({"decision": "deny"})),
        r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Denied from the Pacha bubble.","interrupt":true}}}"#
    );
    assert_eq!(
        written(
            "AskUserQuestion",
            &json!({"questions": questions()}),
            json!({"decision": "answer", "label": "Oui"})
        ),
        r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow","updatedInput":{"questions":[{"question":"Je crée salut.txt ?","header":"Fichier","options":[{"label":"Oui"},{"label":"Non"}],"multiSelect":false}],"answers":{"Je crée salut.txt ?":"Oui"}}}}}"#
    );
}
