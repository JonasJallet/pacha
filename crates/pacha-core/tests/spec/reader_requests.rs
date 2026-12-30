use super::reader::{hook, label, line, request_of};
use super::reader_cards::numbered;
use pacha_core::basics;
use pacha_core::reader::{Question, Request, RequestKind, Tone};
use serde_json::json;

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
            text_at: Some(0..3),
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
            line("- let a = 1;", Tone::Removed),
            line("- let b = 2;", Tone::Removed),
            line("+ let a = 3;", Tone::Added),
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
            line("- a", Tone::Removed),
            line("+ b", Tone::Added),
            line("- c", Tone::Removed),
            line("+ d", Tone::Added),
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
            lines: vec![
                line("Oui: Créer", Tone::Muted),
                line("header: Fichier", Tone::Muted),
            ],
            questions: vec![Question {
                question: "Je crée salut.txt ?".to_owned(),
                labels: vec![label("Oui"), label("Non")],
                multi_select: false,
            }],
            truncated: false,
            text_at: None,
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
            text_at: None,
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
            text_at: None,
        }
    );
}

#[test]
fn a_tool_with_a_command_shows_its_other_fields() {
    let request = request_of(&hook(
        json!({"hook_event_name": "PermissionRequest", "tool_name": "mcp__ssh__run", "tool_input": {"command": "uptime", "host": "prod-1", "description": "Load"}}),
    ));
    assert_eq!(request.kind, RequestKind::Other);
    assert_eq!(
        request.lines,
        ["command: uptime", "host: prod-1", "description: Load"]
            .map(|text| line(text, Tone::Plain))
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
            line("dangerouslyDisableSandbox: true", Tone::Removed),
            line("ls ~", Tone::Plain),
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
            line("- a", Tone::Removed),
            line("+ b", Tone::Added),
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
            .any(|line| line.tone == Tone::Added && line.text == "+ new line"),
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
    assert_eq!(basics::utf16_len(&long.lines[0].text), 12000);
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
            .all(|entry| basics::utf16_len(&entry.text) <= 12000),
        "every line is clipped"
    );
    assert!(
        lines.iter().all(|entry| entry
            .text
            .chars()
            .all(|c| matches!(c, ' '..='~' | '‹' | '›'))),
        "no raw control character"
    );
    assert_eq!(lines[0].text, "‹U+001B›[31mrm -rf build‹U+001B›[0m‹U+000D›");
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
        ["echo ‹U+001B›]title", "rm -rf ~"],
        "nothing is swallowed"
    );
}

#[test]
fn control_and_bidi_characters_are_escaped_and_their_neighbours_are_not() {
    let cases: &[(char, &str)] = &[
        ('\u{0}', "a‹U+0000›b"),
        ('\u{8}', "a‹U+0008›b"),
        ('\u{9}', "a  b"),
        ('\u{b}', "a‹U+000B›b"),
        ('\u{c}', "a‹U+000C›b"),
        ('\u{d}', "a‹U+000D›b"),
        ('\u{1f}', "a‹U+001F›b"),
        ('\u{20}', "a b"),
        ('\u{7e}', "a~b"),
        ('\u{7f}', "a‹U+007F›b"),
        ('\u{85}', "a‹U+0085›b"),
        ('\u{9f}', "a‹U+009F›b"),
        ('\u{a0}', "a‹U+00A0›b"),
        ('\u{2028}', "a\u{2028}b"),
        ('\u{2029}', "a\u{2029}b"),
        ('\u{202a}', "a‹U+202A›b"),
        ('\u{202b}', "a‹U+202B›b"),
        ('\u{202c}', "a‹U+202C›b"),
        ('\u{202d}', "a‹U+202D›b"),
        ('\u{202e}', "a‹U+202E›b"),
        ('\u{202f}', "a‹U+202F›b"),
        ('\u{2065}', "a‹U+2065›b"),
        ('\u{2066}', "a‹U+2066›b"),
        ('\u{2067}', "a‹U+2067›b"),
        ('\u{2068}', "a‹U+2068›b"),
        ('\u{2069}', "a‹U+2069›b"),
        ('\u{206a}', "a‹U+206A›b"),
    ];
    assert_each_shown(cases);
    assert_eq!(content_shown("1\u{9f}b"), ["1‹U+009F›b"]);
    assert_eq!(content_shown("1\u{a0}b"), ["1\u{a0}b"]);
    assert_eq!(content_shown("1\u{202e}b"), ["1‹U+202E›b"]);
    assert_eq!(content_shown("1\u{202f}b"), ["1\u{202f}b"]);
}

fn command_shown(command: &str) -> Vec<String> {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": {"command": command},
    })));
    request.lines.into_iter().map(|entry| entry.text).collect()
}

fn content_shown(content: &str) -> Vec<String> {
    let request = request_of(&hook(json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Write",
        "tool_input": {"content": content},
    })));
    request.lines.into_iter().map(|entry| entry.text).collect()
}

fn assert_each_shown(cases: &[(char, &str)]) {
    for (letter, shown) in cases {
        let text = format!("a{letter}b");
        assert_eq!(
            content_shown(&text),
            [*shown],
            "U+{:04x}",
            u32::from(*letter)
        );
        if shown.contains("‹U+") {
            assert_eq!(
                command_shown(&text),
                [*shown],
                "U+{:04x}",
                u32::from(*letter)
            );
        }
    }
}

#[test]
fn a_right_to_left_script_is_written_out_up_to_its_bounds() {
    assert_each_shown(&[
        ('\u{58f}', "a\u{58f}b"),
        ('\u{590}', "a‹U+0590›b"),
        ('\u{61c}', "a‹U+061C›b"),
        ('\u{8ff}', "a‹U+08FF›b"),
        ('\u{900}', "a\u{900}b"),
        ('\u{fb1c}', "a\u{fb1c}b"),
        ('\u{fb1d}', "a‹U+FB1D›b"),
        ('\u{fdff}', "a‹U+FDFF›b"),
        ('\u{fe6f}', "a\u{fe6f}b"),
        ('\u{fe70}', "a‹U+FE70›b"),
        ('\u{feff}', "a‹U+FEFF›b"),
        ('\u{ff00}', "a\u{ff00}b"),
        ('\u{107ff}', "a\u{107ff}b"),
        ('\u{10800}', "a‹U+10800›b"),
        ('\u{10fff}', "a‹U+10FFF›b"),
        ('\u{11000}', "a\u{11000}b"),
        ('\u{1e7ff}', "a\u{1e7ff}b"),
        ('\u{1e800}', "a‹U+1E800›b"),
        ('\u{1efff}', "a‹U+1EFFF›b"),
        ('\u{1f000}', "a\u{1f000}b"),
    ]);
}

#[test]
fn a_character_without_width_is_written_out() {
    assert_each_shown(&[
        ('\u{ac}', "a\u{ac}b"),
        ('\u{ad}', "a‹U+00AD›b"),
        ('\u{ae}', "a\u{ae}b"),
        ('\u{34e}', "a\u{34e}b"),
        ('\u{34f}', "a‹U+034F›b"),
        ('\u{350}', "a\u{350}b"),
        ('\u{115e}', "a\u{115e}b"),
        ('\u{115f}', "a‹U+115F›b"),
        ('\u{1160}', "a‹U+1160›b"),
        ('\u{1161}', "a\u{1161}b"),
        ('\u{17b3}', "a\u{17b3}b"),
        ('\u{17b4}', "a‹U+17B4›b"),
        ('\u{17b5}', "a‹U+17B5›b"),
        ('\u{17b6}', "a\u{17b6}b"),
        ('\u{180a}', "a\u{180a}b"),
        ('\u{180b}', "a‹U+180B›b"),
        ('\u{180d}', "a‹U+180D›b"),
        ('\u{180e}', "a‹U+180E›b"),
        ('\u{180f}', "a‹U+180F›b"),
        ('\u{1810}', "a\u{1810}b"),
        ('\u{200b}', "a‹U+200B›b"),
        ('\u{200d}', "a‹U+200D›b"),
        ('\u{200f}', "a‹U+200F›b"),
        ('\u{2060}', "a‹U+2060›b"),
        ('\u{2068}', "a‹U+2068›b"),
        ('\u{206f}', "a‹U+206F›b"),
        ('\u{2070}', "a\u{2070}b"),
        ('\u{20dc}', "a\u{20dc}b"),
        ('\u{20dd}', "a‹U+20DD›b"),
        ('\u{20de}', "a‹U+20DE›b"),
        ('\u{20df}', "a\u{20df}b"),
        ('\u{20e2}', "a\u{20e2}b"),
        ('\u{20e3}', "a‹U+20E3›b"),
        ('\u{20e4}', "a\u{20e4}b"),
        ('\u{fe00}', "a‹U+FE00›b"),
        ('\u{fe07}', "a‹U+FE07›b"),
        ('\u{fe0f}', "a‹U+FE0F›b"),
        ('\u{fe10}', "a\u{fe10}b"),
        ('\u{3029}', "a\u{3029}b"),
        ('\u{302a}', "a‹U+302A›b"),
        ('\u{302f}', "a‹U+302F›b"),
        ('\u{3030}', "a\u{3030}b"),
        ('\u{3098}', "a\u{3098}b"),
        ('\u{3099}', "a‹U+3099›b"),
        ('\u{309a}', "a‹U+309A›b"),
        ('\u{309b}', "a\u{309b}b"),
        ('\u{3163}', "a\u{3163}b"),
        ('\u{3164}', "a‹U+3164›b"),
        ('\u{3165}', "a\u{3165}b"),
        ('\u{ff9d}', "a\u{ff9d}b"),
        ('\u{ff9e}', "a‹U+FF9E›b"),
        ('\u{ff9f}', "a‹U+FF9F›b"),
        ('\u{ffa0}', "a‹U+FFA0›b"),
        ('\u{ffa1}', "a\u{ffa1}b"),
        ('\u{ffef}', "a\u{ffef}b"),
        ('\u{fff0}', "a‹U+FFF0›b"),
        ('\u{fff4}', "a‹U+FFF4›b"),
        ('\u{fff8}', "a‹U+FFF8›b"),
        ('\u{fff9}', "a\u{fff9}b"),
        ('\u{1d172}', "a\u{1d172}b"),
        ('\u{1d173}', "a‹U+1D173›b"),
        ('\u{1d176}', "a‹U+1D176›b"),
        ('\u{1d17a}', "a‹U+1D17A›b"),
        ('\u{1d17b}', "a\u{1d17b}b"),
        ('\u{dffff}', "a\u{dffff}b"),
        ('\u{e0000}', "a‹U+E0000›b"),
        ('\u{e0800}', "a‹U+E0800›b"),
        ('\u{e0fff}', "a‹U+E0FFF›b"),
        ('\u{e1000}', "a\u{e1000}b"),
    ]);
    assert_eq!(content_shown("a\u{200f}b"), ["a‹U+200F›b"]);
    assert_eq!(content_shown("a\u{2010}b"), ["a\u{2010}b"]);
    assert_eq!(command_shown("ﾊ\u{ff9f}"), ["ﾊ\u{ff9f}"]);
    assert_eq!(command_shown("ﾊ\u{ffa0}"), ["ﾊ‹U+FFA0›"]);
}

#[test]
fn a_rare_blank_space_is_written_out_and_a_common_one_is_not() {
    assert_each_shown(&[
        ('\u{a0}', "a‹U+00A0›b"),
        ('\u{1fff}', "a\u{1fff}b"),
        ('\u{2000}', "a‹U+2000›b"),
        ('\u{2005}', "a‹U+2005›b"),
        ('\u{200a}', "a‹U+200A›b"),
        ('\u{202f}', "a‹U+202F›b"),
        ('\u{205e}', "a\u{205e}b"),
        ('\u{205f}', "a‹U+205F›b"),
        ('\u{27ff}', "a\u{27ff}b"),
        ('\u{2800}', "a‹U+2800›b"),
        ('\u{2801}', "a\u{2801}b"),
        ('\u{3000}', "a‹U+3000›b"),
    ]);
    for text in ["5\u{a0}a", "5\u{202f}a", "字\u{3000}a"] {
        assert_eq!(content_shown(text), [text]);
    }
}

#[test]
fn a_right_to_left_letter_cannot_reverse_a_line_of_the_card() {
    for (letter, escape) in [('\u{61c}', "‹U+061C›"), ('\u{5d0}', "‹U+05D0›")] {
        let sent = format!(": '{letter}'; sh x # txt.eton tac");
        let shown = format!(": '{escape}'; sh x # txt.eton tac");
        let path = format!("‹U+003A› '{escape}'; sh x # txt.eton tac");
        for (tool, input, expected) in [
            ("Bash", json!({"command": sent}), shown.clone()),
            ("Edit", json!({"file_path": sent}), path.clone()),
            ("Write", json!({"file_path": sent}), path),
            ("mcp__x__y", json!({"note": sent}), format!("note: {shown}")),
        ] {
            let request = request_of(&hook(json!({
                "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input,
            })));
            assert_eq!(request.lines[0].text, expected, "{tool}");
        }
    }
}
