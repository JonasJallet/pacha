use pacha_core::js;
use pacha_core::reader::{
    Hook, HookEvent, Limit, Line, ProcStat, ProcState, Question, RegistryEntry, Request,
    RequestKind, Tone, last_ai_title, parse_hook, parse_proc_stat, parse_registry, parse_status,
};
use serde_json::{Map, Value, json};

const SESSION: &str = "3980c3b7-8b21-4be9-b8ca-0be6ced79e75";

#[expect(
    clippy::unnecessary_wraps,
    reason = "the helper stands for an expected optional field"
)]
fn owned(text: &str) -> Option<String> {
    Some(text.to_owned())
}

fn hook(fields: Value) -> String {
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
fn event_of(source: &str) -> HookEvent {
    match parse_hook(source) {
        Some(Hook::Event(event)) => event,
        other => panic!("an event, got {other:?}"),
    }
}

#[expect(
    clippy::panic,
    reason = "an event without a request fails the calling test"
)]
fn request_of(source: &str) -> Request {
    match event_of(source).request {
        Some(request) => request,
        None => panic!("a request"),
    }
}

fn line(text: &str, tone: Tone) -> Line {
    Line {
        text: text.to_owned(),
        tone,
    }
}

fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{0}'..='\u{8}'
            | '\u{b}'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
    )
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
        js::utf16_len(&last) <= 4000,
        "length {}",
        js::utf16_len(&last)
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
    assert_eq!(js::utf16_len(&event.tool_detail), 399);
    assert!(event.tool_detail.starts_with("echo aaa") && event.tool_detail.ends_with("aaa"));
}

#[test]
fn parse_hook_does_not_split_an_emoji_at_the_end_of_a_long_field() {
    let event = event_of(&hook(
        json!({"hook_event_name": "Notification", "message": format!("{}😀 rest", "m".repeat(399))}),
    ));
    let message = event.message.unwrap();
    assert!(!message.contains('\u{fffd}'), "no half emoji");
    assert_eq!(js::utf16_len(&message), 399);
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
    assert_eq!(js::utf16_len(&last), 3999);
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
            session_id: SESSION.to_owned(),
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

fn stat_fields() -> Vec<String> {
    (0..49).map(|i| (i + 4).to_string()).collect()
}

#[test]
fn parse_proc_stat_tells_a_suspended_process_from_a_running_one() {
    let mut fields = stat_fields();
    fields[18] = "9655".to_owned();
    let line = |state: &str| format!("11533 (claude) {state} {}", fields.join(" "));
    assert_eq!(
        parse_proc_stat(&line("T")),
        Some(ProcStat {
            state: ProcState::Stopped,
            start_time: "9655".to_owned(),
            ppid: Some(4.0)
        })
    );
    assert_eq!(
        parse_proc_stat(&line("S")).map(|stat| stat.state),
        Some(ProcState::Running)
    );
    assert_eq!(
        parse_proc_stat(&line("Z")).map(|stat| stat.state),
        Some(ProcState::Missing)
    );
}

#[test]
fn parse_proc_stat_copes_with_a_program_name_containing_parentheses() {
    let mut fields = vec!["1".to_owned(); 49];
    fields[18] = "777".to_owned();
    let line = format!("42 (my (odd) name) R {}", fields.join(" "));
    assert_eq!(
        parse_proc_stat(&line).map(|stat| stat.start_time),
        owned("777")
    );
}

#[test]
fn parse_proc_stat_returns_null_for_unreadable_content() {
    assert_eq!(parse_proc_stat(""), None);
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
    assert_eq!(event.request_id, owned("r123-456"));
}

#[test]
fn an_event_without_pacha_request_has_no_request_id() {
    let event = event_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}}),
    ));
    assert_eq!(event.request_id, None);
    assert_eq!(event.request.unwrap().kind, RequestKind::Command);
}

#[test]
fn a_bash_request_keeps_every_line_of_its_command() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "cd /tmp\nls -la\n\techo \"done\""}}),
    ));
    assert_eq!(
        request,
        Request {
            kind: RequestKind::Command,
            lines: vec![
                line("cd /tmp", Tone::Plain),
                line("ls -la", Tone::Plain),
                line("  echo \"done\"", Tone::Plain),
            ],
            questions: vec![],
            truncated: false,
        }
    );
}

#[test]
fn an_edit_request_shows_the_path_the_removed_lines_then_the_added_lines() {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Edit",
        "tool_input": {"file_path": "/home/x/a.rs", "old_string": "let a = 1;\nlet b = 2;", "new_string": "let a = 3;"},
    })));
    assert_eq!(request.kind, RequestKind::Edit);
    assert_eq!(
        request.lines,
        [
            line("/home/x/a.rs", Tone::Muted),
            line("let a = 1;", Tone::Removed),
            line("let b = 2;", Tone::Removed),
            line("let a = 3;", Tone::Added),
        ]
    );
    let multi = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "MultiEdit",
        "tool_input": {"file_path": "/home/x/a.rs", "edits": [{"old_string": "a", "new_string": "b"}, {"old_string": "c", "new_string": "d"}]},
    })));
    assert_eq!(
        multi.lines,
        [
            line("/home/x/a.rs", Tone::Muted),
            line("a", Tone::Removed),
            line("b", Tone::Added),
            line("c", Tone::Removed),
            line("d", Tone::Added),
        ]
    );
}

#[test]
fn a_write_request_shows_the_path_then_the_content() {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Write",
        "tool_input": {"file_path": "/home/x/hello.txt", "content": "hello\nworld"},
    })));
    assert_eq!(request.kind, RequestKind::Write);
    assert_eq!(
        request.lines,
        [
            line("/home/x/hello.txt", Tone::Muted),
            line("hello", Tone::Plain),
            line("world", Tone::Plain),
        ]
    );
}

#[test]
fn a_question_request_keeps_its_questions_and_labels() {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": {"questions": [
            {"question": "Je crée salut.txt ?", "header": "Fichier", "options": [{"label": "Oui", "description": "Créer"}, {"label": "Non"}], "multiSelect": false},
        ]},
    })));
    assert_eq!(
        request,
        Request {
            kind: RequestKind::Question,
            lines: vec![],
            questions: vec![Question {
                question: "Je crée salut.txt ?".to_owned(),
                labels: vec!["Oui".to_owned(), "Non".to_owned()],
                multi_select: false,
            }],
            truncated: false,
        }
    );
}

#[test]
fn a_plan_request_has_no_lines() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "ExitPlanMode", "tool_input": {"plan": "1. Do it"}}),
    ));
    assert_eq!(
        request,
        Request {
            kind: RequestKind::Plan,
            lines: vec![],
            questions: vec![],
            truncated: false,
        }
    );
}

#[test]
fn another_tool_shows_each_of_its_fields() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "WebFetch", "tool_input": {"url": "https://example.com", "prompt": "x", "depth": 2}}),
    ));
    assert_eq!(
        request,
        Request {
            kind: RequestKind::Other,
            lines: vec![
                line("url: https://example.com", Tone::Plain),
                line("prompt: x", Tone::Plain),
                line("depth: 2", Tone::Plain),
            ],
            questions: vec![],
            truncated: false,
        }
    );
}

#[test]
fn a_tool_with_a_command_shows_its_other_fields() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "mcp__ssh__run", "tool_input": {"command": "uptime", "host": "prod-1", "description": "Load"}}),
    ));
    assert_eq!(
        request.lines,
        [
            line("uptime", Tone::Plain),
            line("host: prod-1", Tone::Muted)
        ]
    );
}

#[test]
fn a_bash_request_shows_a_sandbox_escape() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls ~", "dangerouslyDisableSandbox": true}}),
    ));
    assert_eq!(
        request.lines,
        [
            line("ls ~", Tone::Plain),
            line("dangerouslyDisableSandbox: true", Tone::Removed),
        ]
    );
}

#[test]
fn an_edit_replacing_every_occurrence_says_so() {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Edit",
        "tool_input": {"file_path": "/home/x/a.rs", "old_string": "a", "new_string": "b", "replace_all": true},
    })));
    assert_eq!(
        request.lines,
        [
            line("/home/x/a.rs", Tone::Muted),
            line("replace_all: true", Tone::Muted),
            line("a", Tone::Removed),
            line("b", Tone::Added),
        ]
    );
}

#[test]
fn an_edit_keeps_its_added_lines_after_many_removed_ones() {
    let removed = (0..2500)
        .map(|index| format!("old {index}"))
        .collect::<Vec<_>>()
        .join("\n");
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Edit",
        "tool_input": {"file_path": "/home/x/a.rs", "old_string": removed, "new_string": "new line"},
    })));
    assert!(
        request
            .lines
            .iter()
            .any(|line| line.tone == Tone::Added && line.text == "new line"),
        "the added line is shown"
    );
    assert!(request.truncated);
}

#[test]
fn a_short_command_is_not_marked_as_cut_a_long_line_is() {
    let short = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "git push"}}),
    ));
    assert!(!short.truncated);
    let long = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "x".repeat(12001)}}),
    ));
    assert!(long.truncated);
    assert_eq!(js::utf16_len(&long.lines[0].text), 12000);
}

#[test]
fn a_long_command_is_kept_whole_every_line_and_every_character() {
    let mut steps: Vec<String> = (0..130)
        .map(|index| format!("echo \"step {} of a long deployment script\"", index + 1))
        .collect();
    steps.push(format!("curl {}", "a".repeat(600)));
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": steps.join("\n")}}),
    ));
    assert!(!request.truncated);
    assert_eq!(
        request
            .lines
            .iter()
            .map(|line| line.text.clone())
            .collect::<Vec<_>>(),
        steps
    );
}

#[test]
fn a_long_file_is_kept_whole_in_a_write_request() {
    let content = (0..400)
        .map(|index| format!("line {}", index + 1))
        .collect::<Vec<_>>()
        .join("\n");
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Write", "tool_input": {"file_path": "/home/demo/notes.txt", "content": content}}),
    ));
    assert!(!request.truncated);
    assert_eq!(request.lines.len(), 401);
    assert_eq!(request.lines[400].text, "line 400");
}

#[test]
fn a_request_clipped_by_the_hook_is_marked_as_cut() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}, "pacha_clipped": true}),
    ));
    assert!(request.truncated);
}

#[test]
fn a_request_end_event_keeps_its_request_id() {
    let event = event_of(&hook(
        json!({"hook_event_name": "RequestEnd", "pacha_request": "r1-2"}),
    ));
    assert_eq!(event.event, "RequestEnd");
    assert_eq!(event.request_id, owned("r1-2"));
    assert_eq!(event.request, None);
}

#[test]
fn a_huge_or_escaped_command_stays_bounded_its_escapes_shown() {
    let line = format!(
        "\u{1b}[31mrm -rf build\u{1b}[0m\r\n{}\u{202e}\n",
        "x".repeat(600)
    );
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": line.repeat(1500)}}),
    ));
    let lines = &request.lines;
    assert!(lines.len() <= 2000, "{} lines", lines.len());
    assert!(
        lines
            .iter()
            .all(|entry| js::utf16_len(&entry.text) <= 12000),
        "every line is clipped"
    );
    assert!(
        lines.iter().all(|entry| !entry.text.chars().any(is_hidden)),
        "no raw control character"
    );
    assert_eq!(lines[0].text, "\\x1b[31mrm -rf build\\x1b[0m\\x0d");
    assert!(request.truncated);
    let unterminated = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "echo \u{1b}]title\nrm -rf ~"}}),
    ));
    assert_eq!(
        unterminated
            .lines
            .iter()
            .map(|entry| entry.text.as_str())
            .collect::<Vec<_>>(),
        ["echo \\x1b]title", "rm -rf ~"],
        "nothing is swallowed"
    );
}

#[test]
fn control_and_bidi_characters_are_escaped_and_their_neighbours_are_not() {
    let cases: &[(char, &str)] = &[
        ('\u{0}', "a\\x00b"),
        ('\u{8}', "a\\x08b"),
        ('\u{9}', "a  b"),
        ('\u{b}', "a\\x0bb"),
        ('\u{c}', "a\\x0cb"),
        ('\u{d}', "a\\x0db"),
        ('\u{1f}', "a\\x1fb"),
        ('\u{20}', "a b"),
        ('\u{7e}', "a~b"),
        ('\u{7f}', "a\\x7fb"),
        ('\u{85}', "a\\x85b"),
        ('\u{9f}', "a\\x9fb"),
        ('\u{a0}', "a\u{a0}b"),
        ('\u{2028}', "a\u{2028}b"),
        ('\u{2029}', "a\u{2029}b"),
        ('\u{202a}', "a\\u202ab"),
        ('\u{202b}', "a\\u202bb"),
        ('\u{202c}', "a\\u202cb"),
        ('\u{202d}', "a\\u202db"),
        ('\u{202e}', "a\\u202eb"),
        ('\u{202f}', "a\u{202f}b"),
        ('\u{2065}', "a\u{2065}b"),
        ('\u{2066}', "a\\u2066b"),
        ('\u{2067}', "a\\u2067b"),
        ('\u{2068}', "a\\u2068b"),
        ('\u{2069}', "a\\u2069b"),
        ('\u{206a}', "a\u{206a}b"),
    ];
    for (letter, shown) in cases {
        let request = request_of(&hook(json!({
            "hook_event_name": "PermissionRequest",
            "tool_name": "Bash",
            "tool_input": {"command": format!("a{letter}b")},
        })));
        let texts: Vec<&str> = request
            .lines
            .iter()
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(texts, [*shown], "U+{:04x}", u32::from(*letter));
    }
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
