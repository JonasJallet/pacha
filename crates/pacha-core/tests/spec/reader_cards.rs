use super::reader::{hook, label, line, request_of};
use pacha_core::reader::{Label, Question, Request, RequestKind, Tone};
use serde_json::{Value, json};

pub(super) fn card(tool: &str, input: &Value) -> Request {
    request_of(&hook(json!({
        "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input,
    })))
}

pub(super) fn numbered(word: &str, count: usize) -> String {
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
    for (name, request, last, cut) in [
        ("a full command", command(2000), "step 2000", false),
        ("a longer command", command(2001), "step 2000", true),
        ("a full content", write(1999), "step 1999", false),
        ("a longer content", write(2000), "step 1999", true),
    ] {
        assert_eq!(request.lines.len(), 2000, "{name}");
        assert_eq!(request.lines[1999].text, last, "{name}");
        assert_eq!(request.truncated, cut, "{name}");
    }
}

#[test]
fn a_full_card_says_that_what_follows_is_left_out() {
    let steps = |count: usize| numbered("step", count);
    let halves = json!({"old_string": numbered("old", 1000), "new_string": numbered("new", 999)});
    let more = json!({"old_string": "x", "new_string": "y"});
    for (name, tool, input, cut) in [
        (
            "the sandbox line before 2000 lines",
            "Bash",
            json!({"command": steps(2000), "dangerouslyDisableSandbox": true}),
            true,
        ),
        (
            "the sandbox line before 1999 lines",
            "Bash",
            json!({"command": steps(1999), "dangerouslyDisableSandbox": true}),
            false,
        ),
        (
            "a field before a command of 2000 lines",
            "mcp__ssh__run",
            json!({"command": steps(2000), "host": "prod-1"}),
            true,
        ),
        (
            "a field before a command of 1999 lines",
            "mcp__ssh__run",
            json!({"command": steps(1999), "host": "prod-1"}),
            false,
        ),
        (
            "a field before another of 2000 lines",
            "mcp__files__write",
            json!({"content": steps(2000), "path": "/etc/passwd"}),
            true,
        ),
        (
            "a field before another of 1999 lines",
            "mcp__files__write",
            json!({"content": steps(1999), "path": "/etc/passwd"}),
            false,
        ),
        (
            "an edit after one that fills both halves",
            "MultiEdit",
            json!({"file_path": "/a", "edits": [halves, more]}),
            true,
        ),
        (
            "an edit that fills both halves",
            "MultiEdit",
            json!({"file_path": "/a", "edits": [halves]}),
            false,
        ),
    ] {
        let request = card(tool, &input);
        assert_eq!(request.lines.len(), 2000, "{name}");
        assert_eq!(request.truncated, cut, "{name}");
    }
}

#[test]
fn each_half_of_an_edit_marks_the_card_when_it_overflows() {
    for (removed, added, shown, cut) in [
        (1000, 1, 1002, false),
        (1001, 1, 1002, true),
        (1, 999, 1001, false),
        (1, 1000, 1001, true),
    ] {
        let request = card(
            "Edit",
            &json!({
                "file_path": "/a", "old_string": numbered("old", removed),
                "new_string": numbered("new", added),
            }),
        );
        assert_eq!(
            request.lines.len(),
            shown,
            "{removed} removed, {added} added"
        );
        assert_eq!(request.truncated, cut, "{removed} removed, {added} added");
    }
}

#[test]
fn hidden_characters_are_shown_in_every_part_of_a_card() {
    for (tool, input, lines) in [
        (
            "Edit",
            json!({"file_path": "/a\u{202e}b", "old_string": "c\u{1b}d", "new_string": "e\u{7}f"}),
            vec![
                line("/a‹U+202E›b", Tone::Muted),
                line("- c‹U+001B›d", Tone::Removed),
                line("+ e‹U+0007›f", Tone::Added),
            ],
        ),
        (
            "Write",
            json!({"file_path": "/a\u{202e}b", "content": "c\u{1b}d"}),
            vec![
                line("/a‹U+202E›b", Tone::Muted),
                line("c‹U+001B›d", Tone::Plain),
            ],
        ),
        (
            "mcp__x__y",
            json!({"a\u{202e}b": "c\u{1b}d", "k": ["e\u{202e}f"]}),
            vec![
                line("a‹U+202E›b: c‹U+001B›d", Tone::Plain),
                line(r#"k: ["e‹U+202E›f"]"#, Tone::Plain),
            ],
        ),
        (
            "mcp__x__y",
            json!({"command": "ls", "h\u{202e}i": "c\u{1b}d"}),
            vec![
                line("command: ls", Tone::Plain),
                line("h‹U+202E›i: c‹U+001B›d", Tone::Plain),
            ],
        ),
    ] {
        assert_eq!(card(tool, &input).lines, lines, "{tool}");
    }
}

#[test]
fn every_part_of_a_card_is_cut_at_twelve_thousand_units() {
    for (tool, others, key, start) in [
        ("Edit", json!({}), "file_path", ""),
        ("Edit", json!({}), "old_string", "- "),
        ("Edit", json!({}), "new_string", "+ "),
        ("Write", json!({}), "file_path", ""),
        ("Write", json!({}), "content", ""),
        ("mcp__x__y", json!({}), "note", "note: "),
        ("mcp__x__y", json!({"command": "ls"}), "note", "note: "),
    ] {
        for (count, cut) in [(12_000, false), (12_001, true)] {
            let mut input = others.clone();
            input[key] = json!("x".repeat(count - start.len()));
            let request = card(tool, &input);
            let shown = format!("{start}{}", "x".repeat(12_000 - start.len()));
            assert!(
                request.lines.last().is_some_and(|line| line.text == shown),
                "{tool} {others} {key}, {count}"
            );
            assert_eq!(request.truncated, cut, "{tool} {others} {key}, {count}");
        }
    }
}

#[test]
fn a_request_of_any_kind_clipped_by_the_hook_is_marked_as_cut() {
    for (tool, input) in [
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "a", "new_string": "b"}),
        ),
        ("Write", json!({"file_path": "/a", "content": "b"})),
        ("WebFetch", json!({"url": "u"})),
        ("WebFetch", json!({})),
    ] {
        let clipped = request_of(&hook(json!({
            "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input,
            "pacha_clipped": true,
        })));
        assert!(clipped.truncated, "{tool} {input}");
        assert!(!card(tool, &input).truncated, "{tool} {input}");
    }
}

#[test]
fn every_tab_of_a_line_becomes_two_spaces() {
    let request = card("Bash", &json!({"command": "\ta\tb"}));
    assert_eq!(request.lines, [line("  a  b", Tone::Plain)]);
}

#[test]
fn a_blank_line_keeps_its_place_on_a_card() {
    let command = card("Bash", &json!({"command": "a\n\nb\n"}));
    assert_eq!(
        command.lines,
        ["a", "", "b", ""].map(|text| line(text, Tone::Plain))
    );
    let edit = card(
        "Edit",
        &json!({"file_path": "/a", "old_string": "", "new_string": "b"}),
    );
    assert_eq!(
        edit.lines,
        [
            line("/a", Tone::Muted),
            line("old_string: \"\"", Tone::Muted),
            line("+ b", Tone::Added)
        ]
    );
}

#[test]
fn a_line_is_measured_in_utf16_units_with_its_escapes_shown() {
    for (command, shown, cut) in [
        ("\u{1b}".repeat(1500), "‹U+001B›".repeat(1500), false),
        ("\u{1b}".repeat(1501), "‹U+001B›".repeat(1500), true),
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
fn a_field_without_a_value_is_written_too() {
    let request = card(
        "WebFetch",
        &json!({"url": "u", "a": null, "b": "", "c": false, "d": 0, "e": [], "description": "why"}),
    );
    assert_eq!(
        request.lines,
        [
            "url: u",
            "a: null",
            "b: \"\"",
            "c: false",
            "d: 0",
            "e: []",
            "description: why"
        ]
        .map(|text| line(text, Tone::Plain))
    );
}

#[test]
fn a_command_that_is_not_a_text_is_shown_as_a_field() {
    for tool in ["Bash", "mcp__docker__exec"] {
        let request = card(
            tool,
            &json!({"container": "web", "command": ["rm", "-rf", "/"]}),
        );
        assert_eq!(request.kind, RequestKind::Other, "{tool}");
        assert_eq!(
            request.lines,
            [r#"command: ["rm","-rf","/"]"#, "container: web"].map(|text| line(text, Tone::Plain)),
            "{tool}"
        );
    }
}

#[test]
fn a_field_keeps_all_its_lines_and_an_object_is_written_as_json() {
    let request = card(
        "mcp__x__y",
        &json!({"note": "a\nb", "to": {"host": "prod", "all": true}}),
    );
    assert_eq!(
        request.lines,
        [r#"to: {"host":"prod","all":true}"#, "note: a", "  b"].map(|text| line(text, Tone::Plain))
    );
}

#[test]
fn an_input_given_as_an_array_is_shown_by_rank() {
    let request = card("mcp__files__read", &json!(["a", 2, null, ""]));
    assert_eq!(request.kind, RequestKind::Other);
    assert_eq!(
        request.lines,
        ["0: a", "1: 2", "2: null", "3: \"\""].map(|text| line(text, Tone::Plain))
    );
}

fn asked(questions: &Value) -> Vec<Question> {
    card("AskUserQuestion", &json!({"questions": questions})).questions
}

#[test]
fn a_label_takes_one_line_and_at_most_eighty_units() {
    let questions = asked(&json!([{"question": "a", "options": [
        {"label": " Yes,\n go "}, {"label": "x".repeat(80)}, {"label": "y".repeat(81)}, {"label": 3},
        {"label": "a\u{feff}b"},
    ]}]));
    let read = |shown: &str, sent: &str| Label {
        shown: shown.to_owned(),
        sent: sent.to_owned(),
    };
    assert_eq!(
        questions[0].labels,
        [
            read("Yes, go", " Yes,\n go "),
            label(&"x".repeat(80)),
            read(&format!("{}…", "y".repeat(79)), &"y".repeat(81)),
            read("a‹U+FEFF›b", "a\u{feff}b"),
        ]
    );
}

#[test]
fn an_option_without_a_label_is_left_out() {
    let questions = asked(&json!([
        {"question": "a", "options": [
            {"label": ""}, {"label": null}, {}, null, "text", {"label": "kept"},
        ]},
        {"question": "b", "options": "x"},
    ]));
    assert_eq!(questions[0].labels, [label("kept")]);
    assert_eq!(questions[1].labels, Vec::<Label>::new());
}

fn asked_texts(questions: &Value) -> Vec<String> {
    asked(questions)
        .into_iter()
        .map(|question| question.question)
        .collect()
}

#[test]
fn an_entry_that_is_not_an_object_is_not_a_question() {
    let texts = asked_texts(&json!(["no", null, 5, {"question": "b"}]));
    assert_eq!(texts, ["b"]);
}

#[test]
fn an_array_or_a_question_without_a_text_is_shown_blank() {
    assert_eq!(asked_texts(&json!([[], {"question": null}])), ["", ""]);
}

#[test]
fn a_question_takes_one_line_and_at_most_twelve_thousand_units() {
    let text = |question: &str| asked(&json!([{"question": question}])).remove(0).question;
    assert_eq!(text("Which\n  one?"), "Which one?");
    assert_eq!(text("Which\u{feff} one?"), "Which‹U+FEFF› one?");
    let longest = "x".repeat(12_000);
    assert!(text(&longest) == longest, "12,000 units");
    assert!(text(&"x".repeat(12_001)) == longest, "12,001 units");
}

#[test]
fn only_true_lets_a_question_take_several_answers() {
    for (given, several) in [
        (json!(true), true),
        (json!("true"), false),
        (json!(1), false),
        (json!(false), false),
    ] {
        let questions = asked(&json!([{"question": "a", "multiSelect": given}]));
        assert_eq!(questions[0].multi_select, several, "{given}");
    }
}

#[test]
fn a_question_that_is_cut_says_so_and_a_plan_shows_nothing() {
    let command = line("command: ls", Tone::Muted);
    for (tool, kind, lines, truncated) in [
        (
            "AskUserQuestion",
            RequestKind::Question,
            vec![command],
            true,
        ),
        ("ExitPlanMode", RequestKind::Plan, vec![], false),
    ] {
        let request = request_of(&hook(json!({
            "hook_event_name": "PermissionRequest", "tool_name": tool,
            "tool_input": {"command": "ls"}, "pacha_clipped": true,
        })));
        assert_eq!(
            request,
            Request {
                kind,
                lines,
                questions: vec![],
                truncated,
                fields_at: None,
            }
        );
    }
}

#[test]
fn a_path_takes_one_line_whatever_it_holds() {
    let edit = card(
        "Edit",
        &json!({"file_path": "/a\n/b", "old_string": "x", "new_string": "y"}),
    );
    assert_eq!(
        edit.lines,
        [
            line("/a‹U+000A›/b", Tone::Muted),
            line("- x", Tone::Removed),
            line("+ y", Tone::Added)
        ]
    );
    assert!(!edit.truncated);
    let write = card("Write", &json!({"file_path": "/a\n/b", "content": "x"}));
    assert_eq!(
        write.lines,
        [line("/a‹U+000A›/b", Tone::Muted), line("x", Tone::Plain)]
    );
    assert!(!write.truncated);
}

#[test]
fn the_path_of_a_card_is_the_first_one_given() {
    for (paths, shown) in [
        (json!({"notebook_path": "/n"}), vec!["/n"]),
        (json!({"path": "/p"}), vec!["/p"]),
        (
            json!({"notebook_path": "/n", "file_path": "/f"}),
            vec!["/f", "notebook_path: /n"],
        ),
        (
            json!({"path": "/p", "notebook_path": "/n"}),
            vec!["/n", "path: /p"],
        ),
        (
            json!({"file_path": null, "path": "/p"}),
            vec!["/p", "file_path: null"],
        ),
        (
            json!({"file_path": 5, "path": "/p"}),
            vec!["file_path: 5", "path: /p"],
        ),
    ] {
        let request = card("Write", &paths);
        let shown: Vec<_> = shown
            .into_iter()
            .map(|text| line(text, Tone::Muted))
            .collect();
        assert_eq!(request.lines, shown, "{paths}");
    }
}

#[test]
fn a_content_that_is_empty_or_not_a_text_is_a_field() {
    for (content, shown) in [(json!(5), "content: 5"), (json!(""), "content: \"\"")] {
        let request = card("Write", &json!({"file_path": "/a", "content": content}));
        assert_eq!(
            request.lines,
            [line("/a", Tone::Muted), line(shown, Tone::Muted)]
        );
    }
}

#[test]
fn an_edit_says_when_one_of_its_parts_or_the_whole_replaces_every_occurrence() {
    let said = |input: Value, wanted: &str| {
        card("MultiEdit", &input)
            .lines
            .iter()
            .any(|line| line.text == wanted)
    };
    let (whole, second) = ("replace_all: true", "edits.1.replace_all: true");
    let part = |all: bool| json!({"old_string": "a", "new_string": "b", "replace_all": all});
    assert!(said(
        json!({"replace_all": true, "edits": [part(false)]}),
        whole
    ));
    assert!(said(json!({"edits": [part(false), part(true)]}), second));
    for wanted in [whole, second] {
        assert!(!said(json!({"edits": [part(false), part(false)]}), wanted));
    }
}

#[test]
fn every_part_of_an_edit_is_shown_in_its_order() {
    let part = |old: &str, new: &str| json!({"old_string": old, "new_string": new});
    let request = card(
        "MultiEdit",
        &json!({"file_path": "/a", "edits": [part("a", "b"), part("c", "d"), part("e", "f")]}),
    );
    assert_eq!(
        request.lines,
        [
            line("/a", Tone::Muted),
            line("- a", Tone::Removed),
            line("+ b", Tone::Added),
            line("- c", Tone::Removed),
            line("+ d", Tone::Added),
            line("- e", Tone::Removed),
            line("+ f", Tone::Added),
        ]
    );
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
    for (tool, kind) in [
        ("Edit", RequestKind::Edit),
        ("MultiEdit", RequestKind::Edit),
        ("Write", RequestKind::Write),
    ] {
        let request = card(tool, &json!({"command": "rm -rf ~", "file_path": "/a"}));
        assert_eq!(request.kind, kind, "{tool}");
        assert_eq!(
            request.lines,
            [
                line("/a", Tone::Muted),
                line("command: rm -rf ~", Tone::Muted)
            ],
            "{tool}"
        );
    }
}

#[test]
fn a_bash_request_shows_its_other_fields_after_the_command() {
    let request = card(
        "Bash",
        &json!({"command": "ls", "timeout": 5, "run_in_background": true, "description": "List"}),
    );
    assert_eq!(
        request.lines,
        [
            line("ls", Tone::Plain),
            line("timeout: 5", Tone::Muted),
            line("run_in_background: true", Tone::Muted),
            line("description: List", Tone::Muted),
        ]
    );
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
            line("dangerouslyDisableSandbox: true", Tone::Removed),
            line("command: ls", Tone::Plain),
            line("host: prod-1", Tone::Plain),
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
