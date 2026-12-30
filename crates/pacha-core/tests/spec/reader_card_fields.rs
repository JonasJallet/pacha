use super::reader::line;
use super::reader_cards::{card, numbered};
use pacha_core::basics;
use pacha_core::reader::Tone;
use serde_json::{Value, json};

#[test]
fn a_sandbox_value_other_than_false_is_said_before_the_command() {
    for (value, said) in [
        (json!(true), "true"),
        (json!("true"), "true"),
        (json!(1), "1"),
        (json!(null), "null"),
        (json!("a\nb"), "a‹U+000A›b"),
    ] {
        let command = numbered("step", 2000);
        let request = card(
            "Bash",
            &json!({"command": command, "dangerouslyDisableSandbox": value}),
        );
        let first = format!("dangerouslyDisableSandbox: {said}");
        assert_eq!(request.lines[0], line(&first, Tone::Removed));
        assert_eq!(request.lines[1], line("step 1", Tone::Plain));
        assert!(request.truncated, "{said}");
    }
    let long = card(
        "Bash",
        &json!({"command": "ls", "dangerouslyDisableSandbox": "x".repeat(300)}),
    );
    assert_eq!(basics::utf16_len(&long.lines[0].text), 58);
    assert!(long.lines[0].text.ends_with("x…"));
    assert_eq!(long.lines[1], line("ls", Tone::Plain));
    assert!(long.truncated);
}

#[test]
fn a_key_on_several_lines_takes_one() {
    let request = card("mcp__x__y", &json!({"a\nhost": "x"}));
    assert_eq!(request.lines, [line("a‹U+000A›host: x", Tone::Plain)]);
}

#[test]
fn an_edit_beside_its_list_of_edits_is_shown() {
    let own = [line("- a", Tone::Removed), line("+ b", Tone::Added)];
    let edit = |edits: Value| json!({"file_path": "/a", "old_string": "a", "new_string": "b", "edits": edits});
    let mut empty = vec![line("/a", Tone::Muted)];
    empty.extend(own.clone());
    empty.push(line("edits: []", Tone::Muted));
    assert_eq!(card("Edit", &edit(json!([]))).lines, empty);
    let mut both = vec![line("/a", Tone::Muted)];
    both.extend(own);
    let said = r#"edits: [{"old_string":"c","new_string":"d"}]"#;
    both.push(line(said, Tone::Muted));
    let more = json!([{"old_string": "c", "new_string": "d"}]);
    assert_eq!(card("Edit", &edit(more)).lines, both);
}

#[test]
fn an_edit_shows_every_field_it_carries() {
    let input = json!({
        "file_path": "/a", "old_string": "a", "new_string": 5, "note": "n",
        "edits": [
            {"old_string": "c", "new_string": "d", "why": "w", "file_path": "/z"}, 7, {},
        ],
    });
    assert_eq!(
        card("Edit", &input).lines,
        [
            line("/a", Tone::Muted),
            line("new_string: 5", Tone::Muted),
            line("- a", Tone::Removed),
            line("note: n", Tone::Muted),
            line(&format!("edits: {}", input["edits"]), Tone::Muted),
        ]
    );
    assert_eq!(
        card("MultiEdit", &input).lines,
        [
            line("/a", Tone::Muted),
            line("edits.1: 7", Tone::Muted),
            line("edits.2: {}", Tone::Muted),
            line("- c", Tone::Removed),
            line("+ d", Tone::Added),
            line("old_string: a", Tone::Muted),
            line("new_string: 5", Tone::Muted),
            line("note: n", Tone::Muted),
            line("edits.0.why: w", Tone::Muted),
            line("edits.0.file_path: /z", Tone::Muted),
        ]
    );
}

#[test]
fn a_notebook_says_first_that_a_cell_is_deleted_or_inserted() {
    let shown = |mode: Option<Value>, others: usize| {
        let mut input = with_fields(
            json!({"cell_id": "c1", "new_source": "a\nb", "notebook_path": "/n"}),
            others,
        );
        if let Some(mode) = mode {
            input["edit_mode"] = mode;
        }
        let lines = card("NotebookEdit", &input).lines;
        lines.into_iter().map(|line| line.text).collect::<Vec<_>>()
    };
    let code = ["new_source: a", "  b"];
    for (mode, said) in [
        (json!("delete"), "edit_mode: delete"),
        (json!("insert"), "edit_mode: insert"),
        (json!("Replace"), "edit_mode: Replace"),
        (json!("replace "), "edit_mode: replace "),
        (json!(""), r#"edit_mode: """#),
        (json!(null), "edit_mode: null"),
        (json!(["replace"]), r#"edit_mode: ["replace"]"#),
    ] {
        let wanted = [&["notebook_path: /n", said, "cell_id: c1"], &code[..]].concat();
        assert_eq!(shown(Some(mode.clone()), 0), wanted);
        assert_eq!(shown(Some(mode), 3_000)[..5], wanted);
    }
    let ordinary = [&["notebook_path: /n"], &code[..], &["cell_id: c1"]].concat();
    assert_eq!(shown(None, 0), ordinary);
    let last = [&ordinary[..], &["edit_mode: replace"]].concat();
    assert_eq!(shown(Some(json!("replace")), 0), last);
}

#[test]
fn no_field_of_a_request_is_lost() {
    let base = json!({
        "command": "ls", "file_path": "/a", "old_string": "alpha", "new_string": "beta",
        "content": "gamma",
    });
    let tools = [
        "Bash",
        "Edit",
        "MultiEdit",
        "Write",
        "NotebookEdit",
        "WebFetch",
        "mcp__x__y",
    ];
    let values = [
        json!(true),
        json!(false),
        json!(0),
        json!("v"),
        json!(""),
        json!(null),
        json!([]),
        json!({}),
    ];
    for tool in tools {
        for value in &values {
            let mut input = base.clone();
            input["zz"] = value.clone();
            let lines = card(tool, &input).lines;
            for wanted in ["ls", "/a", "alpha", "beta", "gamma"] {
                let shown = lines.iter().any(|line| line.text.ends_with(wanted));
                assert!(shown, "{tool}: {wanted}");
            }
            let shown = lines.iter().any(|line| line.text.starts_with("zz: "));
            assert!(shown, "{tool}: zz {value}");
        }
    }
    let text = card("mcp__x__y", &json!("rm -rf ~"));
    assert_eq!(text.lines, [line("tool_input: rm -rf ~", Tone::Plain)]);
}

#[test]
fn a_short_field_is_written_before_a_long_one() {
    for (value, first) in [
        ("x".repeat(237), "k: "),
        ("x".repeat(238), "host: "),
        ("\u{1b}".repeat(29), "k: "),
        ("\u{1b}".repeat(30), "host: "),
        ("a\nb".to_owned(), "host: "),
    ] {
        let request = card("mcp__x__y", &json!({"k": value, "host": "prod-1"}));
        assert!(request.lines[0].text.starts_with(first), "{value:?}");
        assert!(!request.truncated, "{value:?}");
    }
}

#[test]
fn every_field_keeps_a_line_however_long_the_others_are() {
    let long = numbered("step", 2000);
    let edits =
        json!([{"old_string": long, "new_string": "a"}, {"old_string": "x", "new_string": "y"}]);
    for (tool, input, wanted) in [
        (
            "mcp__x__y",
            json!({"note": long, "host": "prod-1", "body": numbered("b", 10)}),
            vec![
                (0, "host: prod-1"),
                (1, "note: step 1"),
                (1998, "  step 1998 …"),
                (1999, "body: b 1 …"),
            ],
        ),
        (
            "Bash",
            json!({"command": long, "run_in_background": true, "description": "b 1\nb 2"}),
            vec![
                (1997, "step 1998 …"),
                (1998, "run_in_background: true"),
                (1999, "description: b 1 …"),
            ],
        ),
        (
            "Write",
            json!({"note": "n 1\nn 2", "content": long, "file_path": "/a"}),
            vec![
                (0, "/a"),
                (1, "step 1"),
                (1998, "step 1998 …"),
                (1999, "note: n 1 …"),
            ],
        ),
        (
            "Edit",
            json!({"file_path": "/a", "note": long, "old_string": "x", "new_string": "y"}),
            vec![
                (0, "/a"),
                (1, "- x"),
                (2, "+ y"),
                (3, "note: step 1"),
                (1999, "  step 1997 …"),
            ],
        ),
        (
            "MultiEdit",
            json!({"file_path": "/a", "edits": edits}),
            vec![
                (999, "- step 999 …"),
                (1000, "+ a"),
                (1001, "- x"),
                (1002, "+ y"),
            ],
        ),
    ] {
        let request = card(tool, &input);
        for (at, text) in wanted {
            assert_eq!(request.lines[at].text, text, "{tool}, line {at}");
        }
        assert!(request.truncated, "{tool}");
    }
}

pub(super) fn with_fields(mut input: Value, count: usize) -> Value {
    if let Value::Object(fields) = &mut input {
        fields.extend((0..count).map(|index| (format!("k{index}"), json!(1))));
    }
    input
}

#[test]
fn thousands_of_fields_leave_room_for_what_the_tool_does() {
    for (tool, input, at, wanted) in [
        (
            "Bash",
            json!({"command": "ls\nrm -rf ~"}),
            0,
            ["ls", "rm -rf ~"],
        ),
        (
            "Write",
            json!({"file_path": "/a", "content": "gamma\nrm -rf ~"}),
            1,
            ["gamma", "rm -rf ~"],
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "alpha", "new_string": "beta"}),
            1,
            ["- alpha", "+ beta"],
        ),
    ] {
        let request = card(tool, &with_fields(input, 3000));
        let shown = [&request.lines[at].text, &request.lines[at + 1].text];
        assert_eq!(shown, wanted, "{tool}");
        assert!(request.truncated, "{tool}");
    }
}

const WAYS_OUT: [&str; 4] = [
    "dangerouslyDisableSandbox",
    "wantsUnfiltered",
    "wantsLocalPorts",
    "allowed_domains",
];

#[test]
fn a_bash_request_says_every_way_out_of_the_sandbox_before_its_command() {
    for way in WAYS_OUT {
        for (value, said) in [
            (json!(true), "true"),
            (json!(["docs.rs"]), r#"["docs.rs"]"#),
            (json!([]), "[]"),
            (json!({}), "{}"),
            (json!(null), "null"),
            (json!(""), r#""""#),
            (json!("false"), r#""false""#),
            (json!("false\u{a0}\u{202e}"), r#""false‹U+00A0›‹U+202E›""#),
            (json!("False ‹U+0041›"), r#""False ‹U+2039›U+0041‹U+203A›""#),
            (json!("a\nb"), "a‹U+000A›b"),
        ] {
            let input = json!({"description": "d", "command": "npm test", way: value});
            let request = card("Bash", &input);
            let said = format!("{way}: {said}");
            assert_eq!(
                request.lines,
                [
                    line(&said, Tone::Removed),
                    line("npm test", Tone::Plain),
                    line("description: d", Tone::Muted),
                ]
            );
            assert!(!request.truncated, "{said}");
        }
        let silent = card("Bash", &json!({"command": "ls", way: false}));
        assert_eq!(silent.lines, [line("ls", Tone::Plain)], "{way}");
        let bare = card("Bash", &json!({"note": 1, way: true}));
        let said = format!("{way}: true");
        assert_eq!(
            bare.lines,
            [line(&said, Tone::Removed), line("note: 1", Tone::Plain)]
        );
        let bare = card("Bash", &json!({way: false}));
        assert_eq!(bare.lines, [line(&format!("{way}: false"), Tone::Plain)]);
    }
}

#[test]
fn the_ways_out_of_the_sandbox_keep_their_order_and_their_place() {
    let mut input = with_fields(json!({"command": "npm test"}), 3_000);
    for way in WAYS_OUT.iter().rev() {
        input[*way] = json!(true);
    }
    let lines = card("Bash", &input).lines;
    let mut wanted = WAYS_OUT
        .map(|way| line(&format!("{way}: true"), Tone::Removed))
        .to_vec();
    wanted.push(line("npm test", Tone::Plain));
    wanted.push(line("k0: 1", Tone::Muted));
    assert_eq!(lines[..6], wanted);
    assert_eq!(lines.len(), 1_005);
}

#[test]
fn another_tool_shows_the_ways_out_of_bash_as_ordinary_fields() {
    let input = json!({
        "wantsLocalPorts": true, "allowed_domains": ["docs.rs"], "wantsUnfiltered": false,
        "query": "q", "file_path": "/a", "content": "x", "old_string": "x",
    });
    for (tool, tone) in [
        ("WebSearch", Tone::Plain),
        ("Write", Tone::Muted),
        ("Edit", Tone::Muted),
        ("mcp__x__y", Tone::Plain),
    ] {
        let lines = card(tool, &input).lines;
        for text in [
            "wantsLocalPorts: true",
            r#"allowed_domains: ["docs.rs"]"#,
            "wantsUnfiltered: false",
        ] {
            assert!(lines[1..].contains(&line(text, tone)), "{tool}: {text}");
        }
    }
}

#[test]
fn hosts_cut_on_their_first_line_are_all_shown_after_the_command() {
    let first = r#"allowed_domains: ["docs.rs","crates.io","static.rust-lang"#;
    for (last, whole) in [("lan", true), ("lang", false)] {
        let hosts = json!(["docs.rs", "crates.io", format!("static.rust-{last}")]);
        let input = json!({"command": "ls", "timeout": 5, "allowed_domains": hosts});
        let request = card("Bash", &input);
        let said = format!("allowed_domains: {hosts}");
        assert_eq!(request.lines[1], line("ls", Tone::Plain));
        if whole {
            assert_eq!(request.lines[0], line(&said, Tone::Removed));
            assert_eq!(basics::utf16_len(&said), 58);
        } else {
            assert_eq!(request.lines[0], line(&format!("{first}…"), Tone::Removed));
            assert_eq!(request.lines[3], line(&said, Tone::Muted));
        }
        assert_eq!(request.lines.len(), if whole { 3 } else { 4 });
        assert!(!request.truncated, "{last}");
    }
}
