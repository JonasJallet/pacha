use super::reader::{SESSION, event_of, hook};
use pacha_core::basics;
use pacha_core::ids::RequestId;
use pacha_core::reader::{
    Hook, HookEvent, PachaCommand, Status, parse_hook, parse_registry, parse_status,
};
use serde_json::{Value, json};

pub(super) fn letters(count: usize) -> String {
    ('a'..='z').cycle().take(count).collect()
}

fn assert_cut(text: &str, fields: &[(&str, Option<&str>, usize)]) {
    for &(name, read, most) in fields {
        assert_eq!(read.map(basics::utf16_len), Some(most), "{name}");
        assert!(read == text.get(..most), "{name}");
    }
}

#[test]
fn every_field_of_an_event_is_cut_at_its_own_length() {
    let text = letters(5000);
    let event = event_of(
        &json!({
            "session_id": text, "hook_event_name": text, "cwd": text, "session_title": text,
            "source": text, "reason": text, "notification_type": text, "message": text,
            "tool_name": text, "tool_input": {"command": text}, "last_assistant_message": text,
            "error": text, "error_details": text, "pacha_request": text,
        })
        .to_string(),
    );
    assert_cut(
        &text,
        &[
            ("hook_event_name", Some(&event.event), 60),
            ("session_id", Some(event.session_id.as_str()), 80),
            ("session_title", event.title.as_deref(), 200),
            ("source", event.source.as_deref(), 40),
            ("reason", event.reason.as_deref(), 40),
            ("notification_type", event.notification_type.as_deref(), 60),
            ("message", event.message.as_deref(), 400),
            ("tool_input", Some(&event.tool_detail), 400),
            ("error", event.error.as_deref(), 60),
            ("error_details", event.error_details.as_deref(), 400),
            (
                "pacha_request",
                event.request_id.as_ref().map(RequestId::as_str),
                64,
            ),
        ],
    );
    assert_eq!(event.tool, Some(format!("{}…", &text[..79])), "tool_name");
    assert_eq!(event.cwd, Some(format!("{}…", &text[..999])), "cwd");
    let last = event.last_message.as_deref();
    assert_eq!(
        last.map(basics::utf16_len),
        Some(4000),
        "last_assistant_message"
    );
    assert!(last == Some(&text[1000..]), "last_assistant_message");
}

#[test]
fn the_end_of_a_long_message_never_starts_with_a_mark_without_its_symbol() {
    for (symbol, mark, belongs) in [
        ("⚠", "\u{fe0f}", true),
        ("👍", "\u{1f3fd}", true),
        ("か", "\u{3099}", true),
        ("a", "\u{fe0f}", false),
        ("a", "\u{1f3fd}", false),
    ] {
        let rest = letters(4000 - basics::utf16_len(mark));
        let message = format!("{symbol}{mark}{rest}");
        let event =
            event_of(&json!({"session_id": "s1", "last_assistant_message": message}).to_string());
        let kept = if belongs {
            rest
        } else {
            format!("{mark}{rest}")
        };
        assert!(event.last_message == Some(kept), "{symbol}{mark}");
    }
}

#[test]
fn an_event_says_when_its_tool_or_its_folder_is_cut() {
    let read = |tool: usize, cwd: usize| {
        let event = event_of(
            &json!({"session_id": "s1", "tool_name": letters(tool), "cwd": letters(cwd)})
                .to_string(),
        );
        (event.tool.unwrap(), event.cwd.unwrap())
    };
    assert_eq!(read(80, 1000), (letters(80), letters(1000)));
    let cut = |count: usize| format!("{}…", letters(count));
    assert_eq!(read(81, 1001), (cut(79), cut(999)));
}

#[test]
fn the_detail_of_an_event_writes_out_what_is_hidden() {
    let detail =
        |command: &str| event_of(&hook(json!({"tool_input": {"command": command}}))).tool_detail;
    assert_eq!(detail("a\u{feff}b\u{202e}\nc"), "a‹U+FEFF›b‹U+202E› c");
    let long = letters(398);
    assert_eq!(detail(&format!("{long}\u{202e}c")), format!("{long}‹U"));
}

#[test]
fn a_field_of_an_event_that_is_not_a_text_is_left_out() {
    let source = json!({
        "session_id": "s1", "hook_event_name": 5, "cwd": 5, "session_title": true, "source": [],
        "reason": {}, "notification_type": 5, "message": 5, "tool_name": 5, "tool_input": "x",
        "background_tasks": "x", "last_assistant_message": 5, "error": 5, "error_details": 5,
        "pacha_request": 5,
    });
    assert_eq!(
        event_of(&source.to_string()),
        HookEvent {
            cwd: None,
            ..crate::engine::hook("s1", "")
        }
    );
    assert_eq!(parse_hook(&json!({"session_id": 5}).to_string()), None);
}

#[test]
fn every_field_of_a_registry_record_is_cut_at_its_own_length() {
    let text = letters(2000);
    let record = parse_registry(
        &json!({
            "pid": 7, "sessionId": text, "cwd": text, "name": text, "nameSource": text,
            "status": text, "waitingFor": text, "procStart": text, "kind": text,
        })
        .to_string(),
    )
    .unwrap();
    assert_cut(
        &text,
        &[
            ("sessionId", Some(record.session_id.as_str()), 80),
            ("cwd", record.cwd.as_deref(), 1000),
            ("name", record.name.as_deref(), 200),
            ("nameSource", record.name_source.as_deref(), 40),
            ("status", record.status.as_deref(), 40),
            ("waitingFor", record.waiting_for.as_deref(), 80),
            ("procStart", record.proc_start.as_deref(), 40),
            ("kind", record.kind.as_deref(), 40),
        ],
    );
}

#[test]
fn the_texts_of_a_status_are_cut_at_their_own_length() {
    let text = letters(500);
    let source = json!({"session_id": text, "session_name": text}).to_string();
    assert_eq!(
        parse_status(&source),
        Some(Status {
            session_id: text[..80].into(),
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
            "three",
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
