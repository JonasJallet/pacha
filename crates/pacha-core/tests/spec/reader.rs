use pacha_core::basics;
use pacha_core::reader::{
    Hook, HookEvent, Label, Limit, Line, RegistryEntry, Request, RequestKind, Tone, last_ai_title,
    parse_hook, parse_registry, parse_status,
};
use serde_json::{Map, Value, json};

pub(super) const SESSION: &str = "3980c3b7-8b21-4be9-b8ca-0be6ced79e75";

#[expect(
    clippy::unnecessary_wraps,
    reason = "the helper stands for an expected optional field"
)]
pub(super) fn owned(text: &str) -> Option<String> {
    Some(text.to_owned())
}

pub(super) fn hook(fields: Value) -> String {
    let mut object = Map::new();
    object.insert("session_id".to_owned(), json!(SESSION));
    object.insert("cwd".to_owned(), json!("/home/x/Dev/test"));
    if let Value::Object(fields) = fields {
        object.extend(fields);
    }
    Value::Object(object).to_string()
}

#[expect(
    clippy::panic,
    reason = "an answer that is not an event fails the calling test"
)]
pub(super) fn event_of(source: &str) -> HookEvent {
    match parse_hook(source) {
        Some(Hook::Event(event)) => event,
        other => panic!("an event, got {other:?}"),
    }
}

#[expect(
    clippy::panic,
    reason = "an event without a request fails the calling test"
)]
pub(super) fn request_of(source: &str) -> Request {
    match event_of(source).request {
        Some(request) => request,
        None => panic!("a request"),
    }
}

pub(super) fn line(text: &str, tone: Tone) -> Line {
    Line {
        text: text.to_owned(),
        tone,
    }
}

pub(crate) fn label(text: &str) -> Label {
    Label {
        shown: text.to_owned(),
        sent: text.to_owned(),
    }
}

#[test]
fn parse_hook_reads_an_end_of_turn_with_its_last_message_and_background_tasks() {
    let event = event_of(&hook(json!({
        "hook_event_name": "Stop",
        "last_assistant_message": "The tests pass.",
        "background_tasks": [{"id": "a"}, {"id": "b"}],
    })));
    assert_eq!(event.event, "Stop");
    assert_eq!(event.session_id, SESSION);
    assert_eq!(event.cwd, owned("/home/x/Dev/test"));
    assert_eq!(event.last_message, owned("The tests pass."));
    assert_eq!(event.background_tasks, 2);
    assert!(!event.partial);
}

#[test]
fn parse_hook_tells_running_agents_from_other_background_tasks_and_leaves_monitors_out() {
    let event = event_of(&hook(json!({
        "hook_event_name": "Stop",
        "last_assistant_message": "Three searches are running.",
        "background_tasks": [
            {"id": "m", "type": "monitor", "status": "running", "description": "live updates"},
            {"id": "a", "type": "subagent", "status": "running", "agent_type": "general-purpose"},
            {"id": "b", "type": "subagent", "status": "running"},
            {"id": "c", "type": "subagent", "status": "completed"},
            {"id": "s", "type": "shell", "status": "running", "command": "npm run dev"},
            {"id": "d", "type": "shell", "status": "killed"},
            null,
        ],
    })));
    assert_eq!(event.background_agents, 2);
    assert_eq!(event.background_tasks, 1);
}

#[test]
fn parse_hook_sums_up_a_permission_request_for_a_command() {
    let event = event_of(&hook(json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": "npm run build", "description": "Builds the project"},
    })));
    assert_eq!(event.tool, owned("Bash"));
    assert_eq!(event.tool_detail, "npm run build");
}

#[test]
fn parse_hook_sums_up_a_permission_request_for_a_file_by_its_name() {
    let event = event_of(&hook(json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Edit",
        "tool_input": {"file_path": "/home/x/Dev/test/src/Invoice.php", "old_string": "a", "new_string": "b"},
    })));
    assert_eq!(event.tool_detail, "Invoice.php");
}

#[test]
fn parse_hook_reads_the_type_and_message_of_a_notification() {
    let event = event_of(&hook(json!({
        "hook_event_name": "Notification",
        "notification_type": "permission_prompt",
        "message": "Claude needs your permission to use Bash",
    })));
    assert_eq!(event.notification_type, owned("permission_prompt"));
    assert_eq!(
        event.message,
        owned("Claude needs your permission to use Bash")
    );
}

#[test]
fn parse_hook_reads_the_reason_of_a_stop_on_an_error() {
    let event = event_of(&hook(
        json!({"hook_event_name": "StopFailure", "error": "rate_limit", "error_details": "429"}),
    ));
    assert_eq!(event.error, owned("rate_limit"));
    assert_eq!(event.error_details, owned("429"));
}

#[test]
fn parse_hook_reads_the_session_title_when_it_is_given() {
    let event = event_of(&hook(
        json!({"hook_event_name": "UserPromptSubmit", "prompt": "fix it", "session_title": "Invoice migration"}),
    ));
    assert_eq!(event.title, owned("Invoice migration"));
}

#[test]
fn parse_hook_keeps_only_the_end_of_a_very_long_last_message() {
    let long = format!("{} End of the message?", "x".repeat(9000));
    let event = event_of(&hook(
        json!({"hook_event_name": "Stop", "last_assistant_message": long}),
    ));
    let last = event.last_message.unwrap();
    assert!(
        basics::utf16_len(&last) <= 4000,
        "length {}",
        basics::utf16_len(&last)
    );
    assert!(last.ends_with("End of the message?"));
}

#[test]
fn parse_hook_does_not_split_an_emoji_at_the_end_of_a_long_command() {
    let event = event_of(&hook(json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": format!("echo {}😀 and the rest", "a".repeat(394))},
    })));
    assert!(!event.tool_detail.contains('\u{fffd}'), "no half emoji");
    assert_eq!(event.tool_detail, format!("echo {}", "a".repeat(394)));
    assert_eq!(basics::utf16_len(&event.tool_detail), 399);
    assert!(event.tool_detail.starts_with("echo aaa") && event.tool_detail.ends_with("aaa"));
}

#[test]
fn parse_hook_does_not_split_an_emoji_at_the_end_of_a_long_field() {
    let event = event_of(&hook(
        json!({"hook_event_name": "Notification", "message": format!("{}😀 rest", "m".repeat(399))}),
    ));
    let message = event.message.unwrap();
    assert!(!message.contains('\u{fffd}'), "no half emoji");
    assert_eq!(basics::utf16_len(&message), 399);
    let Some(Hook::Command(command)) =
        parse_hook(&json!({"pacha": format!("{}😀", "c".repeat(39))}).to_string())
    else {
        panic!("a command")
    };
    assert_eq!(command.command, "c".repeat(39));
}

#[test]
fn parse_hook_does_not_split_an_emoji_at_the_start_of_the_kept_end_of_a_long_message() {
    let event = event_of(&hook(
        json!({"hook_event_name": "Stop", "last_assistant_message": format!("start 😀{}", "x".repeat(3999))}),
    ));
    let last = event.last_message.unwrap();
    assert!(!last.contains('\u{fffd}'), "no half emoji");
    assert_eq!(basics::utf16_len(&last), 3999);
}

#[test]
fn parse_hook_salvages_the_essentials_of_a_json_cut_off_midway() {
    let whole =
        hook(json!({"hook_event_name": "Stop", "last_assistant_message": "A long message that"}));
    let event = event_of(&whole[..whole.len() - 12]);
    assert_eq!(event.event, "Stop");
    assert_eq!(event.session_id, SESSION);
    assert_eq!(event.cwd, owned("/home/x/Dev/test"));
    assert!(event.partial);
}

#[test]
fn parse_hook_returns_null_for_empty_content_or_content_without_a_session_id() {
    assert_eq!(parse_hook(""), None);
    assert_eq!(parse_hook("not json"), None);
    assert_eq!(
        parse_hook(&json!({"hook_event_name": "Stop"}).to_string()),
        None
    );
}

#[test]
fn parse_hook_accepts_an_unknown_event_and_keeps_its_name_right() {
    let event = event_of(&hook(
        json!({"hook_event_name": "FutureEvent", "unknown": 1}),
    ));
    assert_eq!(event.event, "FutureEvent");
}

#[test]
fn parse_hook_reads_an_internal_cat_command() {
    let Some(Hook::Command(command)) = parse_hook(&json!({"pacha": "test"}).to_string()) else {
        panic!("a command")
    };
    assert_eq!(command.command, "test");
}

#[test]
fn parse_registry_reads_the_useful_fields_and_nothing_else() {
    let record = parse_registry(
        &json!({
            "pid": 11533, "sessionId": SESSION, "cwd": "/home/x/Dev/test", "name": "test-71",
            "nameSource": "derived", "status": "waiting", "waitingFor": "dialog open",
            "statusUpdatedAt": 1_795_432_512_549_u64, "procStart": "9655", "kind": "interactive",
            "messagingSocketPath": "/run/user/1000/secret.sock",
        })
        .to_string(),
    );
    assert_eq!(
        record,
        Some(RegistryEntry {
            pid: 11533,
            session_id: SESSION.into(),
            cwd: owned("/home/x/Dev/test"),
            name: owned("test-71"),
            name_source: owned("derived"),
            status: owned("waiting"),
            waiting_for: owned("dialog open"),
            status_updated_at: Some(1_795_432_512_549.0),
            proc_start: owned("9655"),
            kind: owned("interactive"),
        })
    );
}

#[test]
fn parse_registry_returns_null_without_a_process_id_or_without_a_session() {
    assert_eq!(
        parse_registry(&json!({"sessionId": SESSION}).to_string()),
        None
    );
    assert_eq!(parse_registry(&json!({"pid": 12}).to_string()), None);
    assert_eq!(parse_registry("{"), None);
}

#[test]
fn parse_status_reads_the_context_quota_name_and_cost() {
    let info = parse_status(
        &json!({
            "session_id": SESSION, "session_name": "Invoice migration",
            "context_window": {"used_percentage": 43.2, "context_window_size": 200_000},
            "rate_limits": {
                "five_hour": {"used_percentage": 20, "resets_at": 1_795_542_600_u64},
                "seven_day": {"used_percentage": 56, "resets_at": 1_795_557_600_u64},
            },
            "cost": {"total_cost_usd": 1.25},
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(info.session_id, SESSION);
    assert_eq!(info.session_name, owned("Invoice migration"));
    assert_eq!(info.context_pct, Some(43.2));
    assert_eq!(
        info.five_hour,
        Some(Limit {
            pct: 20.0,
            resets_at: Some(1_795_542_600_000.0)
        })
    );
    assert_eq!(
        info.seven_day,
        Some(Limit {
            pct: 56.0,
            resets_at: Some(1_795_557_600_000.0)
        })
    );
    assert_eq!(info.cost, Some(1.25));
}

#[test]
fn parse_status_tolerates_missing_quota_and_context() {
    let info = parse_status(&json!({"session_id": SESSION}).to_string()).unwrap();
    assert_eq!(info.context_pct, None);
    assert_eq!(info.five_hour, None);
    assert_eq!(info.seven_day, None);
}

fn real(name: &str) -> HookEvent {
    event_of(match name {
        "SessionStart" => {
            include_str!("../../../../tests/fixtures/claude-2.1.331/SessionStart.json")
        }
        "UserPromptSubmit" => {
            include_str!("../../../../tests/fixtures/claude-2.1.331/UserPromptSubmit.json")
        }
        "Stop" => include_str!("../../../../tests/fixtures/claude-2.1.331/Stop.json"),
        "SessionEnd" => include_str!("../../../../tests/fixtures/claude-2.1.331/SessionEnd.json"),
        _ => "",
    })
}

#[test]
fn real_event_session_start() {
    let event = real("SessionStart");
    assert_eq!(event.event, "SessionStart");
    assert_eq!(event.source, owned("startup"));
    assert_eq!(event.cwd, owned("/home/x/Dev/project"));
    assert!(!event.partial);
}

#[test]
fn real_event_prompt_submitted() {
    assert_eq!(real("UserPromptSubmit").event, "UserPromptSubmit");
}

#[test]
fn real_event_the_end_of_turn_carries_the_last_message_and_background_tasks() {
    let event = real("Stop");
    assert_eq!(event.event, "Stop");
    assert_eq!(event.last_message, owned("ok"));
    assert_eq!(event.background_tasks, 0);
}

#[test]
fn real_event_session_end() {
    let event = real("SessionEnd");
    assert_eq!(event.event, "SessionEnd");
    assert_eq!(event.reason, owned("other"));
}

#[test]
fn a_permission_request_keeps_its_request_id() {
    let event = event_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}, "pacha_request": "r123-456"}),
    ));
    assert_eq!(event.request_id, Some("r123-456".into()));
}

#[test]
fn an_event_without_pacha_request_has_no_request_id() {
    let event = event_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}}),
    ));
    assert_eq!(event.request_id, None);
    assert_eq!(event.request.unwrap().kind, RequestKind::Command);
    let empty = event_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "pacha_request": ""}),
    ));
    assert_eq!(empty.request_id, None);
    let cut = event_of(r#"{"session_id":"s","pacha_request":"","tool_input":{"#);
    assert!(cut.partial);
    assert_eq!(cut.request_id, None);
}

#[test]
fn a_request_says_whether_an_agent_asks() {
    let asks = |field: Value| {
        let mut fields = json!({
            "hook_event_name": "PermissionRequest", "tool_name": "Bash",
            "tool_input": {"command": "ls", "agent_id": "inside"}
        });
        fields["agent_id"] = field;
        event_of(&hook(fields)).from_agent
    };
    assert!(asks(json!("a1b2")));
    for none in [
        json!(""),
        json!(null),
        json!(5),
        json!(true),
        json!({"id": "a"}),
    ] {
        assert!(!asks(none.clone()), "{none}");
    }
}

#[test]
fn a_request_end_event_keeps_its_request_id() {
    let event = event_of(&hook(
        json!({"hook_event_name": "RequestEnd", "pacha_request": "r1-2"}),
    ));
    assert_eq!(event.event, "RequestEnd");
    assert_eq!(event.request_id, Some("r1-2".into()));
    assert_eq!(event.request, None);
}

#[test]
fn a_process_id_must_be_a_whole_number_above_zero() {
    for pid in [json!(0), json!(-4), json!(1.5), json!("12"), json!(null)] {
        let source = json!({"pid": pid, "sessionId": SESSION}).to_string();
        assert_eq!(parse_registry(&source), None, "{pid}");
    }
    let source = r#"{"pid": 1e3, "sessionId": "s"}"#;
    assert_eq!(parse_registry(source).map(|entry| entry.pid), Some(1000));
}

#[test]
fn an_array_reads_as_an_object_without_fields() {
    assert_eq!(parse_registry("[1, 2]"), None);
    assert_eq!(parse_status("[]"), None);
    assert_eq!(parse_status("  "), None);
    assert_eq!(parse_registry("null"), None);
}

#[test]
fn a_process_start_of_any_type_is_written_as_text_and_cut_at_forty_units() {
    let entry = |value: serde_json::Value| {
        parse_registry(&json!({"pid": 3, "sessionId": "s", "procStart": value}).to_string())
            .and_then(|entry| entry.proc_start)
    };
    assert_eq!(entry(json!(12.50)), owned("12.5"));
    assert_eq!(entry(json!([1, null, "a"])), owned("1,,a"));
    assert_eq!(entry(json!(true)), owned("true"));
    assert_eq!(entry(json!(null)), None);
    assert_eq!(
        entry(json!(format!("{}😀", "a".repeat(39)))),
        owned(&format!("{}\u{fffd}", "a".repeat(39)))
    );
}

#[test]
fn a_status_limit_without_a_percentage_is_left_out() {
    let info = parse_status(
        &json!({"session_id": "s", "rate_limits": {"five_hour": {"resets_at": 5}, "seven_day": {"used_percentage": 3}}}).to_string(),
    )
    .unwrap();
    assert_eq!(info.five_hour, None);
    assert_eq!(
        info.seven_day,
        Some(Limit {
            pct: 3.0,
            resets_at: None
        })
    );
}

#[test]
fn last_ai_title_keeps_the_last_title_on_one_line() {
    let text = "{\"aiTitle\":\"first\"}\n{\"aiTitle\" : \"Second\\n  title\"}\n";
    assert_eq!(last_ai_title(text), owned("Second title"));
    assert_eq!(last_ai_title("nothing here"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"\"}"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"\\u0020\"}"), None);
    assert_eq!(last_ai_title("{\"aiTitle\":\"bad\\q\"}"), None);
}

#[test]
fn last_ai_title_counts_an_emoji_as_two_units_up_to_four_hundred() {
    let long = |count: usize| format!("{{\"aiTitle\":\"{}\"}}", "a".repeat(count));
    assert_eq!(last_ai_title(&long(400)), Some("a".repeat(400)));
    assert_eq!(last_ai_title(&long(401)), None);
    let pairs = |count: usize| format!("{{\"aiTitle\":\"{}\"}}", "😀".repeat(count));
    assert_eq!(last_ai_title(&pairs(200)), Some("😀".repeat(200)));
    assert_eq!(last_ai_title(&pairs(201)), None);
    let straddle = |count: usize| format!("{{\"aiTitle\":\"{}😀\"}}", "a".repeat(count));
    assert_eq!(last_ai_title(&straddle(399)), None);
    assert_eq!(
        last_ai_title(&straddle(398)),
        Some(format!("{}😀", "a".repeat(398)))
    );
}

#[test]
fn an_event_with_a_lone_surrogate_escape_is_read_with_a_replacement_character() {
    let source =
        r#"{"session_id":"s1","hook_event_name":"Stop","last_assistant_message":"done \ud83d"}"#;
    let Some(Hook::Event(event)) = parse_hook(source) else {
        panic!("an event")
    };
    assert_eq!(event.last_message.as_deref(), Some("done \u{fffd}"));
    assert!(!event.partial);
}
