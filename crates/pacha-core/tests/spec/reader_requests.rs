use super::reader::{hook, line, request_of};
use super::reader_cards::numbered;
use pacha_core::js;
use pacha_core::reader::{Question, Request, RequestKind, Tone};
use serde_json::json;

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
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Edit",
        "tool_input": {"file_path": "/home/x/a.rs", "old_string": numbered("old", 2500), "new_string": "new line"},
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
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Write", "tool_input": {"file_path": "/home/demo/notes.txt", "content": numbered("line", 400)}}),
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
