use super::reader::{SESSION, event_of, hook};
use pacha_core::reader::{
    Hook, HookEvent, PachaCommand, RegistryEntry, Status, parse_hook, parse_registry, parse_status,
};
use serde_json::{Value, json};

pub(super) fn letters(count: usize) -> String {
    ('a'..='z').cycle().take(count).collect()
}

pub(super) fn blank(session_id: &str) -> HookEvent {
    HookEvent {
        event: String::new(),
        session_id: session_id.to_owned(),
        cwd: None,
        title: None,
        source: None,
        reason: None,
        notification_type: None,
        message: None,
        tool: None,
        tool_detail: String::new(),
        last_message: None,
        background_tasks: 0,
        background_agents: 0,
        error: None,
        error_details: None,
        partial: false,
        request_id: None,
        request: None,
    }
}

#[test]
fn every_field_of_an_event_is_cut_at_its_own_length() {
    let text = letters(5000);
    let start = |count: usize| text[..count].to_owned();
    let event = event_of(
        &json!({
            "session_id": text, "hook_event_name": text, "cwd": text, "session_title": text,
            "source": text, "reason": text, "notification_type": text, "message": text,
            "tool_name": text, "tool_input": {"command": text}, "last_assistant_message": text,
            "error": text, "error_details": text, "pacha_request": text,
        })
        .to_string(),
    );
    assert_eq!(
        event,
        HookEvent {
            event: start(60),
            session_id: start(80),
            cwd: Some(start(1000)),
            title: Some(start(200)),
            source: Some(start(40)),
            reason: Some(start(40)),
            notification_type: Some(start(60)),
            message: Some(start(400)),
            tool: Some(start(80)),
            tool_detail: start(400),
            last_message: Some(text[1000..].to_owned()),
            background_tasks: 0,
            background_agents: 0,
            error: Some(start(60)),
            error_details: Some(start(400)),
            partial: false,
            request_id: Some(start(64)),
            request: None,
        }
    );
}

#[test]
fn a_field_of_an_event_that_is_not_a_text_is_left_out() {
    let source = json!({
        "session_id": "s1", "hook_event_name": 5, "cwd": 5, "session_title": true, "source": [],
        "reason": {}, "notification_type": 5, "message": 5, "tool_name": 5, "tool_input": "x",
        "background_tasks": "x", "last_assistant_message": 5, "error": 5, "error_details": 5,
        "pacha_request": 5,
    });
    assert_eq!(event_of(&source.to_string()), blank("s1"));
    assert_eq!(parse_hook(&json!({"session_id": 5}).to_string()), None);
}

#[test]
fn every_field_of_a_registry_record_is_cut_at_its_own_length() {
    let text = letters(2000);
    let start = |count: usize| text[..count].to_owned();
    let record = parse_registry(
        &json!({
            "pid": 7, "sessionId": text, "cwd": text, "name": text, "nameSource": text,
            "status": text, "waitingFor": text, "statusUpdatedAt": 5, "procStart": text, "kind": text,
        })
        .to_string(),
    );
    assert_eq!(
        record,
        Some(RegistryEntry {
            pid: 7,
            session_id: start(80),
            cwd: Some(start(1000)),
            name: Some(start(200)),
            name_source: Some(start(40)),
            status: Some(start(40)),
            waiting_for: Some(start(80)),
            status_updated_at: Some(5.0),
            proc_start: Some(start(40)),
            kind: Some(start(40)),
        })
    );
}

#[test]
fn the_texts_of_a_status_are_cut_at_their_own_length() {
    let text = letters(500);
    let source = json!({"session_id": text, "session_name": text}).to_string();
    assert_eq!(
        parse_status(&source),
        Some(Status {
            session_id: text[..80].to_owned(),
            session_name: Some(text[..200].to_owned()),
            context_pct: None,
            five_hour: None,
            seven_day: None,
            cost: None,
        })
    );
}

#[test]
fn an_empty_session_id_is_no_session() {
    assert_eq!(parse_hook(r#"{"session_id": ""}"#), None);
    assert_eq!(parse_hook(r#"{"session_id": "", "cwd": "/a"#), None);
    assert_eq!(parse_registry(r#"{"pid": 1, "sessionId": ""}"#), None);
    assert_eq!(parse_status(r#"{"session_id": ""}"#), None);
}

#[test]
fn a_process_id_is_read_up_to_two_to_the_53() {
    let pid = |pid: u64| {
        parse_registry(&json!({"pid": pid, "sessionId": "s1"}).to_string()).map(|entry| entry.pid)
    };
    assert_eq!(pid(9_007_199_254_740_992), Some(9_007_199_254_740_992));
    assert_eq!(pid(9_007_199_254_740_994), None);
}

#[test]
fn an_event_inside_an_array_is_not_an_event() {
    let source = r#"[{"session_id": "s1", "hook_event_name": "Stop"}]"#;
    assert_eq!(parse_hook(source), None);
}

#[test]
fn a_command_for_the_cat_is_bounded_and_comes_before_the_session() {
    let text = letters(500);
    let read = |fields: Value| parse_hook(&fields.to_string());
    assert_eq!(
        read(json!({"pacha": text, "argument": text})),
        Some(Hook::Command(PachaCommand {
            command: text[..40].to_owned(),
            argument: Some(text[..400].to_owned()),
        }))
    );
    assert_eq!(
        read(json!({"pacha": "test", "session_id": SESSION})),
        Some(Hook::Command(PachaCommand {
            command: "test".to_owned(),
            argument: None,
        }))
    );
}

#[test]
fn a_tool_is_summed_up_by_its_command_then_its_path_then_its_other_fields() {
    let cases = [
        (json!({"command": "ls", "file_path": "/a/b"}), "ls"),
        (json!({"command": "ls", "description": "d"}), "ls"),
        (json!({"command": "ls\n -la"}), "ls -la"),
        (json!({"path": "/a/dir"}), "dir"),
        (json!({"notebook_path": "/a/book.ipynb"}), "book.ipynb"),
        (json!({"path": "/a/one", "file_path": "/a/two"}), "two"),
        (
            json!({"notebook_path": "/a/three", "path": "/a/one"}),
            "one",
        ),
        (json!({"description": "d", "file_path": "/a/two"}), "two"),
        (json!({"url": "u"}), "u"),
        (json!({"pattern": "p"}), "p"),
        (json!({"query": "q"}), "q"),
        (json!({"description": "d"}), "d"),
        (json!({"prompt": "ask"}), "ask"),
        (json!({"pattern": "p", "url": "u"}), "u"),
        (json!({"query": "q", "pattern": "p"}), "p"),
        (json!({"description": "d", "query": "q"}), "q"),
        (json!({"prompt": "ask", "description": "d"}), "d"),
        (json!({"command": 5, "url": "u"}), "u"),
        (json!({"other": "x"}), ""),
    ];
    for (input, detail) in cases {
        let event = event_of(&hook(
            json!({"hook_event_name": "PreToolUse", "tool_input": input}),
        ));
        assert_eq!(event.tool_detail, detail, "{input}");
    }
}

#[test]
fn a_task_with_a_null_status_is_over_and_an_empty_one_is_running() {
    let running = |tasks: Value| {
        event_of(&hook(
            json!({"hook_event_name": "Stop", "background_tasks": tasks}),
        ))
        .background_tasks
    };
    assert_eq!(running(json!([{"status": null}])), 0);
    assert_eq!(running(json!([[]])), 1);
}
