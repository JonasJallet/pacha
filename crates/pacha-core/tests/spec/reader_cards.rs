use super::reader::{hook, line, request_of};
use pacha_core::reader::{Question, Request, RequestKind, Tone};
use serde_json::{Value, json};

fn card(tool: &str, input: &Value) -> Request {
    request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input,
    })))
}

fn numbered(word: &str, count: usize) -> String {
    (1..=count)
        .map(|index| format!("{word} {index}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn runs(request: &Request) -> Vec<(Tone, usize)> {
    let mut runs: Vec<(Tone, usize)> = Vec::new();
    for line in &request.lines {
        match runs.last_mut() {
            Some((tone, count)) if *tone == line.tone => *count += 1,
            _ => runs.push((line.tone, 1)),
        }
    }
    runs
}

#[test]
fn a_card_holds_two_thousand_lines_and_says_when_it_leaves_some_out() {
    let command = |count: usize| card("Bash", &json!({"command": numbered("step", count)}));
    let write = |count: usize| {
        card(
            "Write",
            &json!({"file_path": "/a", "content": numbered("step", count)}),
        )
    };
    for (request, last, cut) in [
        (command(2000), "step 2000", false),
        (command(2001), "step 2000", true),
        (write(1999), "step 1999", false),
        (write(2000), "step 1999", true),
    ] {
        assert_eq!(request.lines.len(), 2000);
        assert_eq!(request.lines[1999].text, last);
        assert_eq!(request.truncated, cut, "{last}");
    }
}

#[test]
fn a_line_is_measured_in_utf16_units_with_its_escapes_shown() {
    for (command, shown, cut) in [
        ("\u{1b}".repeat(3000), r"\x1b".repeat(3000), false),
        ("\u{1b}".repeat(3001), r"\x1b".repeat(3000), true),
        ("😀".repeat(6000), "😀".repeat(6000), false),
        ("😀".repeat(6001), "😀".repeat(6000), true),
        ("é".repeat(12_000), "é".repeat(12_000), false),
        (
            format!("rm -rf ~ #{}", "x".repeat(12_000)),
            format!("rm -rf ~ #{}", "x".repeat(11_990)),
            true,
        ),
    ] {
        let start: String = command.chars().take(12).collect();
        let request = card("Bash", &json!({"command": command}));
        assert_eq!(request.lines.len(), 1, "{start}");
        assert!(request.lines[0].text == shown, "{start}");
        assert_eq!(request.truncated, cut, "{start}");
    }
}

#[test]
fn the_fields_without_a_value_are_left_out_of_a_card() {
    let request = card(
        "WebFetch",
        &json!({"url": "u", "a": null, "b": "", "c": false, "d": 0, "e": [], "description": "why"}),
    );
    assert_eq!(
        request.lines,
        ["url: u", "c: false", "d: 0", "e: []", "description: why"]
            .map(|text| line(text, Tone::Plain))
    );
}

#[test]
fn an_input_given_as_an_array_is_shown_by_rank() {
    let request = card("mcp__files__read", &json!(["a", 2, null, ""]));
    assert_eq!(request.kind, RequestKind::Other);
    assert_eq!(
        request.lines,
        ["0: a", "1: 2"].map(|text| line(text, Tone::Plain))
    );
}

#[test]
fn the_questions_of_a_card_take_one_line_each_and_are_bounded() {
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [
            {"question": "Which\n  one?", "multiSelect": true, "options": [
                {"label": " Yes,\n go "}, {"label": ""}, {"label": null}, {}, null, {"label": 3},
                {"label": "x".repeat(81)}, "text",
            ]},
            "no", null, 5, [],
            {"question": null, "options": "x", "multiSelect": "true"},
            {"question": "y".repeat(12_001), "multiSelect": 1},
        ]}),
    );
    let question = |text: &str, labels: &[&str], multi_select| Question {
        question: text.to_owned(),
        labels: labels.iter().map(|label| (*label).to_owned()).collect(),
        multi_select,
    };
    let label = "x".repeat(80);
    assert_eq!(
        request.questions,
        [
            question("Which one?", &["Yes, go", "3", &label], true),
            question("", &[], false),
            question("", &[], false),
            question(&"y".repeat(12_000), &[], false),
        ]
    );
}

#[test]
fn a_question_or_a_plan_is_neither_a_command_nor_marked_as_cut() {
    for (tool, kind) in [
        ("AskUserQuestion", RequestKind::Question),
        ("ExitPlanMode", RequestKind::Plan),
    ] {
        let request = request_of(&hook(json!({
            "hook_event_name": "PermissionRequest", "tool_name": tool,
            "tool_input": {"command": "ls"}, "pacha_clipped": true,
        })));
        assert_eq!(
            request,
            Request {
                kind,
                lines: vec![],
                questions: vec![],
                truncated: false,
            }
        );
    }
}

#[test]
fn a_path_takes_one_line_and_the_rest_of_it_marks_the_card_as_cut() {
    let edit = card(
        "Edit",
        &json!({"file_path": "/a\n/b", "old_string": "x", "new_string": "y"}),
    );
    assert_eq!(
        edit.lines,
        [
            line("/a", Tone::Muted),
            line("x", Tone::Removed),
            line("y", Tone::Added)
        ]
    );
    assert!(edit.truncated);
    let write = card("Write", &json!({"file_path": "/a\n/b", "content": "x"}));
    assert_eq!(
        write.lines,
        [line("/a", Tone::Muted), line("x", Tone::Plain)]
    );
    assert!(write.truncated);
}

#[test]
fn the_path_of_a_card_is_the_first_one_given() {
    for (paths, shown) in [
        (json!({"notebook_path": "/n"}), Some("/n")),
        (json!({"path": "/p"}), Some("/p")),
        (
            json!({"notebook_path": "/n", "file_path": "/f"}),
            Some("/f"),
        ),
        (json!({"path": "/p", "notebook_path": "/n"}), Some("/n")),
        (json!({"file_path": null, "path": "/p"}), Some("/p")),
        (json!({"file_path": 5, "path": "/p"}), None),
    ] {
        let request = card("Write", &paths);
        let shown: Vec<_> = shown
            .map(|path| line(path, Tone::Muted))
            .into_iter()
            .collect();
        assert_eq!(request.lines, shown, "{paths}");
    }
}

#[test]
fn a_content_that_is_not_a_text_is_left_out() {
    let request = card("Write", &json!({"file_path": "/a", "content": 5}));
    assert_eq!(request.lines, [line("/a", Tone::Muted)]);
}

#[test]
fn an_edit_says_when_one_of_its_parts_or_the_whole_replaces_every_occurrence() {
    let said = |input: Value| {
        card("MultiEdit", &input)
            .lines
            .iter()
            .any(|line| line.text == "replace_all: true")
    };
    let part = |all: bool| json!({"old_string": "a", "new_string": "b", "replace_all": all});
    assert!(said(json!({"replace_all": true, "edits": [part(false)]})));
    assert!(said(json!({"edits": [part(false), part(true)]})));
    assert!(!said(json!({"edits": [part(false), part(false)]})));
}

#[test]
fn the_removed_and_the_added_lines_share_the_room_of_an_edit() {
    let part = |count: usize| json!({"old_string": numbered("old", count), "new_string": numbered("new", count)});
    let one = card(
        "MultiEdit",
        &json!({"file_path": "/a", "edits": [part(1500)]}),
    );
    assert_eq!(
        runs(&one),
        [(Tone::Muted, 1), (Tone::Removed, 1000), (Tone::Added, 999)]
    );
    assert!(one.truncated);
    let two = card(
        "MultiEdit",
        &json!({"file_path": "/a", "edits": [part(600), part(600)]}),
    );
    assert_eq!(
        runs(&two),
        [
            (Tone::Muted, 1),
            (Tone::Removed, 600),
            (Tone::Added, 600),
            (Tone::Removed, 400),
            (Tone::Added, 399),
        ]
    );
    assert!(two.truncated);
}

#[test]
fn an_edit_or_a_write_that_carries_a_command_shows_it() {
    for tool in ["Edit", "Write"] {
        let request = card(tool, &json!({"command": "rm -rf ~", "file_path": "/a"}));
        assert_eq!(request.kind, RequestKind::Command);
        assert_eq!(
            request.lines,
            [
                line("rm -rf ~", Tone::Plain),
                line("file_path: /a", Tone::Muted)
            ],
            "{tool}"
        );
    }
}

#[test]
fn a_bash_request_leaves_out_its_other_fields() {
    let request = card(
        "Bash",
        &json!({"command": "ls", "timeout": 5, "run_in_background": true, "description": "List"}),
    );
    assert_eq!(request.lines, [line("ls", Tone::Plain)]);
}

#[test]
fn a_tool_that_leaves_the_sandbox_says_it_once() {
    let request = card(
        "mcp__ssh__run",
        &json!({"command": "ls", "dangerouslyDisableSandbox": true, "host": "prod-1"}),
    );
    assert_eq!(
        request.lines,
        [
            line("ls", Tone::Plain),
            line("dangerouslyDisableSandbox: true", Tone::Removed),
            line("host: prod-1", Tone::Muted),
        ]
    );
}

#[test]
fn a_flag_given_as_false_is_not_said() {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": "Bash", "pacha_clipped": false,
        "tool_input": {"command": "ls", "dangerouslyDisableSandbox": false},
    })));
    assert_eq!(request.lines, [line("ls", Tone::Plain)]);
    assert!(!request.truncated);
}

#[test]
fn a_card_is_written_with_the_names_the_window_reads() {
    let written = |tone| serde_json::to_value(line("a", tone)).unwrap();
    for (tone, name) in [
        (Tone::Plain, "plain"),
        (Tone::Muted, "muted"),
        (Tone::Removed, "removed"),
        (Tone::Added, "added"),
    ] {
        assert_eq!(written(tone), json!({"text": "a", "tone": name}));
    }
    for (kind, name) in [
        (RequestKind::Question, "question"),
        (RequestKind::Plan, "plan"),
        (RequestKind::Command, "command"),
        (RequestKind::Edit, "edit"),
        (RequestKind::Write, "write"),
        (RequestKind::Other, "other"),
    ] {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(name));
    }
}
