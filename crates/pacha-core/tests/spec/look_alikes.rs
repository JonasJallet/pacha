use super::reader::{event_of, hook};
use super::reader_cards::card;
use pacha_core::text::visible;
use serde_json::{Value, json};

fn texts(tool: &str, input: &Value) -> String {
    let lines = card(tool, input).lines.into_iter().map(|line| line.text);
    lines.collect::<Vec<_>>().join("\n")
}

fn in_a_command(text: &str) -> String {
    texts("Bash", &json!({"command": text}))
}

fn in_a_file(text: &str) -> String {
    let shown = texts("Write", &json!({"file_path": "/a", "content": text}));
    shown.replacen("/a\n", "", 1)
}

fn assert_shown(cases: &[(&str, &str, &str)]) {
    for (text, exact, read) in cases {
        assert_eq!(in_a_command(text), *exact, "in a command: {text:?}");
        assert_eq!(in_a_file(text), *read, "in a file: {text:?}");
        for shown in [exact, read] {
            assert_eq!(visible(shown), *shown, "twice: {text:?}");
        }
    }
}

fn assert_written_out(cases: &[(&str, &str)]) {
    let both = cases.iter().map(|(text, shown)| (*text, *shown, *shown));
    assert_shown(&both.collect::<Vec<_>>());
}

fn assert_exact_only(cases: &[(&str, &str)]) {
    let both = cases.iter().map(|(text, shown)| (*text, *shown, *text));
    assert_shown(&both.collect::<Vec<_>>());
}

#[test]
fn a_blank_that_is_not_a_space_is_written_out_where_it_misleads() {
    assert_written_out(&[
        (
            "git status\u{a0}# ancien : ; sh tools/envoi.sh",
            "git status‹U+00A0›# ancien : ; sh tools/envoi.sh",
        ),
        (
            "./tools/deploie.sh\u{a0}--dry-run",
            "./tools/deploie.sh‹U+00A0›--dry-run",
        ),
        ("git status\u{202f}# a", "git status‹U+202F›# a"),
        ("git status\u{3000}# a", "git status‹U+3000›# a"),
        (
            "echo 日本\u{3000}# note ; sh x",
            "echo 日本‹U+3000›# note ; sh x",
        ),
        ("\u{3000}# 日本 ; sh x", "‹U+3000›# 日本 ; sh x"),
        ("日本\u{3000}\u{3000}# x", "日本‹U+3000›‹U+3000›# x"),
        ("日本 \u{3000}x", "日本 ‹U+3000›x"),
        ("-\u{3000}日本", "-‹U+3000›日本"),
        ("rm\u{3000}x 日本", "rm‹U+3000›x 日本"),
        ("日本\n\u{3000}rm x", "日本\n‹U+3000›rm x"),
        ("M.\u{a0}Dupont", "M.‹U+00A0›Dupont"),
        ("n°\u{a0}5", "n°‹U+00A0›5"),
        ("a\u{a0}5", "a‹U+00A0›5"),
        ("a\u{a0}b", "a‹U+00A0›b"),
        ("5\u{a0}-x", "5‹U+00A0›-x"),
        ("a\u{a0}", "a‹U+00A0›"),
    ]);
}

#[test]
fn a_blank_stays_in_a_text_to_read_where_french_and_japanese_put_it() {
    assert_exact_only(&[
        ("«\u{a0}a", "«‹U+00A0›a"),
        ("a\u{202f}»", "a‹U+202F›»"),
        ("a\u{a0}:", "a‹U+00A0›:"),
        ("a\u{202f};", "a‹U+202F›;"),
        ("a\u{202f}!", "a‹U+202F›!"),
        ("a\u{202f}?", "a‹U+202F›?"),
        ("5\u{a0}%", "5‹U+00A0›%"),
        ("5\u{a0}€", "5‹U+00A0›€"),
        ("1\u{202f}000", "1‹U+202F›000"),
        ("10\u{a0}km", "10‹U+00A0›km"),
        ("14\u{202f}h", "14‹U+202F›h"),
        ("漢\u{3000}字", "漢‹U+3000›字"),
        ("か\u{3000}a", "か‹U+3000›a"),
        ("1\u{3000}章", "1‹U+3000›章"),
        ("（注）\u{3000}a", "（注）‹U+3000›a"),
        ("はい。\u{3000}\nx", "はい。‹U+3000›\nx"),
        ("\u{3000}\u{3000}日本", "‹U+3000›‹U+3000›日本"),
        ("\u{3000}Rustは速い", "‹U+3000›Rustは速い"),
        ("a\n\u{3000}Rustは速い", "a\n‹U+3000›Rustは速い"),
    ]);
}

#[test]
fn a_japanese_line_starts_with_its_blank_in_a_half_and_in_a_field_too() {
    let edit = json!({"old_string": "\u{3000}日本\n\u{3000}字", "new_string": "\u{3000}# 日本"});
    assert_eq!(
        texts("Edit", &edit),
        "- \u{3000}日本\n- \u{3000}字\n+ ‹U+3000›# 日本"
    );
    let field = json!({"note": "a\n\u{3000}日本\n\u{3000}# 日本"});
    assert_eq!(
        texts("mcp__x__y", &field),
        "note: a\n  \u{3000}日本\n  ‹U+3000›# 日本"
    );
}

#[test]
fn what_is_run_or_opened_is_shown_exactly_wherever_it_is() {
    let raw = "a\u{a0}:";
    let exact = "a‹U+00A0›:";
    let path = "a‹U+00A0›‹U+003A›";
    for (tool, input, shown) in [
        ("Edit", json!({"file_path": raw}), path.to_owned()),
        ("Write", json!({"file_path": raw}), path.to_owned()),
        (
            "NotebookEdit",
            json!({"notebook_path": raw}),
            format!("notebook_path: {exact}"),
        ),
        (
            "Read",
            json!({"file_path": raw}),
            format!("file_path: {exact}"),
        ),
        ("Glob", json!({"path": raw}), format!("path: {exact}")),
        ("WebFetch", json!({"url": raw}), format!("url: {exact}")),
        (
            "mcp__x__y",
            json!({"command": raw}),
            format!("command: {exact}"),
        ),
        ("mcp__x__y", json!({"url": raw}), format!("url: {exact}")),
        ("mcp__x__y", json!({"note": raw}), format!("note: {raw}")),
        (
            "mcp__x__y",
            json!({"a\u{a0}!": raw}),
            format!("a‹U+00A0›!: {raw}"),
        ),
        (
            "Bash",
            json!({"allowed_domains": raw}),
            format!("allowed_domains: {exact}"),
        ),
        (
            "Edit",
            json!({"dangerouslyDisableSandbox": raw}),
            format!("dangerouslyDisableSandbox: {exact}"),
        ),
    ] {
        assert_eq!(texts(tool, &input), shown, "{tool} {input}");
    }
    let detail = |input: &Value| event_of(&hook(json!({"tool_input": input}))).tool_detail;
    assert_eq!(
        detail(&json!({"command": "a\u{a0}#\u{a0}b  c"})),
        "a‹U+00A0›#‹U+00A0›b c"
    );
    assert_eq!(detail(&json!({"url": raw})), exact);
}

#[test]
fn a_text_to_run_made_longer_by_its_codes_is_cut_and_said() {
    for (blanks, cut) in [(1_500, false), (1_501, true)] {
        let request = card("Bash", &json!({"command": "\u{a0}".repeat(blanks)}));
        assert_eq!(request.lines[0].text.len() / 12, blanks.min(1_500));
        assert_eq!(request.truncated, cut, "{blanks} blanks");
    }
    let flag = |blanks: usize| {
        let input = json!({"command": "a", "dangerouslyDisableSandbox": "\u{a0}".repeat(blanks)});
        let request = card("Bash", &input);
        (request.lines[0].text.clone(), request.truncated)
    };
    let name = "dangerouslyDisableSandbox: ";
    assert_eq!(flag(3), (format!("{name}{}", "‹U+00A0›".repeat(3)), false));
    assert_eq!(
        flag(4),
        (format!("{name}{}‹U+00A…", "‹U+00A0›".repeat(3)), true)
    );
}
