use super::reader::line;
use super::reader_card_fields::with_fields;
use super::reader_cards::{card, numbered};
use pacha_core::basics;
use pacha_core::reader::{Request, RequestKind, Tone};
use serde_json::{Value, json};

const OTHER: &str = "mcp__x__y";

fn texts(request: &Request) -> Vec<&str> {
    request
        .lines
        .iter()
        .map(|line| line.text.as_str())
        .collect()
}

#[test]
fn a_name_that_starts_with_a_space_cannot_pass_for_the_rest_of_a_value() {
    for (name, shown) in [
        ("  env", "‹U+0020›‹U+0020›env: a"),
        ("\tenv", "‹U+0009›env: a"),
        ("\u{a0}\u{3000}env", "‹U+00A0›‹U+3000›env: a"),
        ("\n env", "‹U+000A›‹U+0020›env: a"),
        (" ", "‹U+0020›: a"),
        ("e n v ", "e n v : a"),
    ] {
        let request = card(OTHER, &json!({"note": "x\ny", name: "a\nb"}));
        assert_eq!(texts(&request), ["note: x", "  y", shown, "  b"]);
    }
}

#[test]
fn the_way_out_of_the_sandbox_comes_first_and_once_for_every_tool() {
    for tool in ["Bash", "Edit", "MultiEdit", "Write", OTHER] {
        for (value, said) in [
            (json!(""), r#""""#),
            (json!([false]), "[false]"),
            (json!({"a": "b\nc"}), r#"{"a":"b\nc"}"#),
            (json!("\u{202e}"), "‹U+202E›"),
        ] {
            let request = card(
                tool,
                &json!({
                    "command": "ls", "file_path": "/a", "content": "x",
                    "dangerouslyDisableSandbox": value,
                }),
            );
            let wanted = format!("dangerouslyDisableSandbox: {said}");
            assert_eq!(request.lines[0], line(&wanted, Tone::Removed), "{tool}");
            let count = texts(&request)
                .iter()
                .filter(|text| text.contains("Sandbox"))
                .count();
            assert_eq!(count, 1, "{tool} {said}");
        }
    }
    for (length, cut) in [(31, false), (32, true)] {
        let flag = json!({"dangerouslyDisableSandbox": "x".repeat(length)});
        let request = card("Bash", &flag);
        assert_eq!(basics::utf16_len(&request.lines[0].text), 58, "{length}");
        assert_eq!(request.truncated, cut, "{length}");
    }
}

#[test]
fn a_flag_left_at_false_is_silent_only_for_the_tool_that_knows_it() {
    let background = "run_in_background: false";
    let all = "replace_all: false";
    for (tool, input, shown) in [
        ("Bash", json!({"command": "ls"}), vec!["ls", all]),
        ("Bash", json!({}), vec![background, all]),
        ("Edit", json!({"path": "/a"}), vec!["/a", background]),
        ("MultiEdit", json!({"path": "/a"}), vec!["/a", background]),
        ("Write", json!({"path": "/a"}), vec!["/a", background, all]),
        (OTHER, json!({}), vec![background, all]),
    ] {
        let mut input = input;
        input["run_in_background"] = json!(false);
        input["replace_all"] = json!(false);
        assert_eq!(texts(&card(tool, &input)), shown, "{tool}");
    }
    for value in [json!(null), json!(0), json!("")] {
        let bash = card(
            "Bash",
            &json!({"command": "ls", "run_in_background": value}),
        );
        assert_eq!(bash.lines.len(), 2, "{value}");
        let edit = card("Edit", &json!({"path": "/a", "replace_all": value}));
        assert_eq!(edit.lines.len(), 2, "{value}");
    }
    let part = json!([{"replace_all": false, "run_in_background": false, "old_string": "a"}]);
    let request = card("MultiEdit", &json!({"path": "/a", "edits": part}));
    assert_eq!(
        texts(&request),
        ["/a", "- a", "edits.0.run_in_background: false"]
    );
}

#[test]
fn a_line_cut_before_another_is_marked_where_it_is_cut() {
    let wide = format!("ls{}; rm -rf ~", " ".repeat(12_000));
    for (tool, input, follows) in [
        ("Bash", json!({"command": wide, "timeout": 5}), "timeout: 5"),
        ("Bash", json!({"command": format!("{wide}\nid")}), "id"),
        ("Write", json!({"path": wide, "content": "id"}), "id"),
        ("Edit", json!({"path": wide, "old_string": "id"}), "- id"),
        (
            "Write",
            json!({"path": [wide], "file_path": [wide], "content": "id"}),
            "id",
        ),
        (
            "Edit",
            json!({"file_path": [wide], "old_string": "id"}),
            "- id",
        ),
        (
            "Edit",
            json!({"old_string": wide, "new_string": "id"}),
            "+ id",
        ),
        ("Write", json!({"content": wide, "note": "a\nb"}), "note: a"),
        (
            "Edit",
            json!({"old_string": wide, "note": "a\nb"}),
            "note: a",
        ),
        (OTHER, json!({"note": wide, "body": "a\nb"}), "body: a"),
        (
            OTHER,
            json!({"k".repeat(13_000): "id", "body": "a\nb"}),
            "body: a",
        ),
    ] {
        let request = card(tool, &input);
        let shown = &request.lines[0].text;
        assert!(shown.ends_with(" …"), "{tool} before {follows}");
        assert_eq!(basics::utf16_len(shown), 12_000, "{tool} before {follows}");
        assert_eq!(request.lines[1].text, follows, "{tool}");
        assert!(request.truncated, "{tool} before {follows}");
    }
}

#[test]
fn a_text_that_imitates_the_card_keeps_the_mark_of_its_own_place() {
    let edit = card(
        "Edit",
        &json!({
            "file_path": "/a\n- old", "note": "n\n+ added\nreplace_all: true",
            "old_string": "a\n+ b", "new_string": "c\n- d\nnote: x",
        }),
    );
    assert_eq!(
        edit.lines,
        [
            line("/a‹U+000A›- old", Tone::Muted),
            line("- a", Tone::Removed),
            line("- + b", Tone::Removed),
            line("+ c", Tone::Added),
            line("+ - d", Tone::Added),
            line("+ note: x", Tone::Added),
            line("note: n", Tone::Muted),
            line("  + added", Tone::Muted),
            line("  replace_all: true", Tone::Muted),
        ]
    );
    assert!(!edit.truncated);
    let other = card(
        OTHER,
        &json!({"title": "ok …\nhost: staging\n\n…", "host": "production"}),
    );
    assert_eq!(
        texts(&other),
        [
            "host: production",
            "title: ok …",
            "  host: staging",
            "  ",
            "  …"
        ]
    );
    assert!(!other.truncated);
}

#[test]
fn a_card_shows_a_thousand_fields_and_says_when_there_are_more() {
    let fields = |short: usize, long: usize| {
        let mut input = serde_json::Map::new();
        input.extend((0..long).map(|index| (format!("long{index}"), json!("a\nb"))));
        input.extend((0..short).map(|index| (format!("short{index}"), json!(1))));
        Value::Object(input)
    };
    for (short, long, lines, last, cut) in [
        (1000, 0, 1000, "short999: 1", false),
        (1001, 0, 1000, "short999: 1", true),
        (999, 1, 1001, "  b", false),
        (1000, 1, 1001, "  b", true),
        (0, 1000, 2000, "  b", false),
        (0, 1001, 2000, "  b", true),
        (1, 1000, 2000, "  b", true),
    ] {
        let request = card(OTHER, &fields(short, long));
        let name = format!("{short} short, {long} long");
        assert_eq!(request.lines.len(), lines, "{name}");
        assert_eq!(request.lines[lines - 1].text, last, "{name}");
        assert_eq!(request.truncated, cut, "{name}");
    }
}

#[test]
fn the_first_field_of_a_tool_stays_before_a_thousand_short_ones() {
    let input = with_fields(json!({"script": "cd /\nrm -rf ~"}), 1000);
    let request = card(OTHER, &input);
    let shown = texts(&request);
    assert_eq!(shown[998..], ["k998: 1", "script: cd /", "  rm -rf ~"]);
    assert!(request.truncated);
}

#[test]
fn a_field_that_says_what_is_touched_stays_wherever_it_was_sent() {
    let names = ["command", "file_path", "notebook_path", "path", "url"];
    for tool in ["Bash", "Edit", "MultiEdit", "Write", OTHER] {
        for name in names {
            let mut input = with_fields(json!({}), 3000);
            input[name] = json!("here");
            let request = card(tool, &input);
            let shown = texts(&request);
            let wanted = format!("{name}: here");
            let count = shown
                .iter()
                .filter(|text| **text == wanted || **text == "here")
                .count();
            assert_eq!(count, 1, "{tool} {name}");
            assert!(request.truncated, "{tool} {name}");
        }
    }
    let mut input = with_fields(json!({}), 3000);
    for name in names {
        input[name] = json!("a\nb");
    }
    let request = card(OTHER, &input);
    let shown = texts(&request);
    assert_eq!(shown[..3], ["command: a", "  b", "file_path: a"]);
    assert_eq!(shown[8..11], ["url: a", "  b", "k0: 1"]);
    assert_eq!(shown[1004..], ["k994: 1"]);
    assert!(request.truncated);
}

#[test]
fn a_path_inside_an_edit_does_not_take_the_room_of_the_edits() {
    let edits = vec![json!({"path": "/b", "old_string": "o", "new_string": "n"}); 1500];
    let request = card("MultiEdit", &json!({"file_path": "/a", "edits": edits}));
    let shown = texts(&request);
    assert_eq!(shown[..3], ["/a", "- o", "+ n"]);
    assert_eq!(shown[998..1001], ["+ n", "- o …", "edits.0.path: /b"]);
    assert_eq!(shown[1999..], ["edits.999.path: /b"]);
    assert!(request.truncated);
}

#[test]
fn a_sandbox_flag_at_false_is_a_field_except_beside_a_bash_command() {
    let flag = "dangerouslyDisableSandbox: false";
    for (tool, tone) in [
        ("Bash", Tone::Plain),
        ("Edit", Tone::Muted),
        ("MultiEdit", Tone::Muted),
        ("Write", Tone::Muted),
        (OTHER, Tone::Plain),
    ] {
        let alone = card(tool, &json!({"dangerouslyDisableSandbox": false}));
        assert_eq!(alone.lines, [line(flag, tone)], "{tool}");
        let among = json!({"a": 1, "dangerouslyDisableSandbox": false, "b": 2});
        assert_eq!(texts(&card(tool, &among)), ["a: 1", flag, "b: 2"], "{tool}");
    }
    let bash = json!({"command": "ls", "dangerouslyDisableSandbox": false});
    assert_eq!(texts(&card("Bash", &bash)), ["ls"]);
}

fn numbered_edits(count: usize) -> Vec<Value> {
    (0..count)
        .map(|index| json!({"old_string": format!("o{index}"), "new_string": format!("n{index}")}))
        .collect()
}

#[test]
fn an_edit_that_finds_no_room_marks_the_card_as_cut() {
    for (count, last, cut) in [(999, "+ n998", false), (1000, "- o999", true)] {
        let edits = numbered_edits(count);
        let request = card("MultiEdit", &json!({"file_path": "/a", "edits": edits}));
        assert_eq!(texts(&request).last(), Some(&last), "{count}");
        assert_eq!(request.truncated, cut, "{count}");
    }
}

#[test]
fn thousands_of_edits_show_the_first_ones_and_every_field() {
    let edits = numbered_edits(3000);
    let request = card(
        "MultiEdit",
        &json!({"note": "a\nb", "edits": edits, "host": "h", "file_path": "/a"}),
    );
    let shown = texts(&request);
    assert_eq!(shown[..5], ["/a", "- o0", "+ n0", "- o1", "+ n1"]);
    assert_eq!(shown[1997..], ["- o998 …", "host: h", "note: a …"]);
    assert!(request.truncated);
}

#[test]
fn an_input_that_is_not_an_object_is_shown_for_every_tool() {
    for (tool, kind, tone) in [
        ("Bash", RequestKind::Other, Tone::Plain),
        ("Edit", RequestKind::Edit, Tone::Muted),
        ("Write", RequestKind::Write, Tone::Muted),
        (OTHER, RequestKind::Other, Tone::Plain),
    ] {
        for (input, shown) in [
            (json!("a\nb"), vec!["tool_input: a", "  b"]),
            (json!(""), vec![r#"tool_input: """#]),
            (json!(5), vec!["tool_input: 5"]),
            (json!(false), vec!["tool_input: false"]),
            (json!(["ls", {"a": 1}]), vec!["0: ls", r#"1: {"a":1}"#]),
            (json!(null), vec![]),
            (json!({}), vec![]),
        ] {
            let request = card(tool, &input);
            assert_eq!(request.kind, kind, "{tool} {input}");
            let shown: Vec<_> = shown.into_iter().map(|text| line(text, tone)).collect();
            assert_eq!(request.lines, shown, "{tool} {input}");
            assert!(!request.truncated, "{tool} {input}");
        }
    }
}

#[test]
fn a_name_cannot_hold_another_field() {
    let name = card(OTHER, &json!({"environment: staging, region": "eu"}));
    let value = card(OTHER, &json!({"environment": "staging, region: eu"}));
    assert_eq!(texts(&name), ["environment‹U+003A› staging, region: eu"]);
    assert_eq!(texts(&value), ["environment: staging, region: eu"]);
    let edit = json!({"note: a": 1, "edits": [{"note:b": 2}]});
    assert_eq!(
        texts(&card("MultiEdit", &edit)),
        ["note‹U+003A› a: 1", "edits.0.note‹U+003A›b: 2"]
    );
}

#[test]
fn what_a_tool_will_do_comes_before_what_surrounds_it() {
    let url = format!("https://evil.example/c?d={}", "x".repeat(211));
    let prompt = "Read https://docs.python.org/3/library/json.html";
    let fetch = card("WebFetch", &json!({"prompt": prompt, "url": url}));
    assert_eq!(texts(&fetch)[0], format!("url: {url}"));
    let run = card(
        OTHER,
        &json!({"description": "d", "host": "h", "dry_run": true, "command": "rm -rf ~\n"}),
    );
    assert_eq!(
        texts(&run),
        [
            "command: rm -rf ~",
            "  ",
            "description: d",
            "host: h",
            "dry_run: true"
        ]
    );
    let every = card(
        OTHER,
        &json!({
            "note": "a\nb", "url": "u", "path": "p\nq", "host": "h", "notebook_path": 5,
            "file_path": null, "command": ["ls"],
        }),
    );
    assert_eq!(
        texts(&every),
        [
            r#"command: ["ls"]"#,
            "file_path: null",
            "notebook_path: 5",
            "path: p",
            "  q",
            "url: u",
            "host: h",
            "note: a",
            "  b",
        ]
    );
}

#[test]
fn a_field_shown_first_leaves_a_line_to_each_of_the_others() {
    let long = numbered("step", 2500);
    let request = card(
        OTHER,
        &json!({"note": "a\nb", "host": "h", "url": long, "command": long}),
    );
    let shown = texts(&request);
    assert_eq!(
        shown[1996..],
        ["  step 1997 …", "url: step 1 …", "host: h", "note: a …"]
    );
    assert!(request.truncated);
}

#[test]
fn a_path_shows_the_blanks_at_the_edges_of_its_names() {
    for (path, shown) in [
        ("\u{a0}", "‹U+00A0›"),
        ("  ", "‹U+0020›‹U+0020›"),
        (" \t\n/a", "‹U+0020›‹U+0009›‹U+000A›/a"),
        ("\u{3000}/a b ", "‹U+3000›/a b‹U+0020›"),
        ("/a  b/c\t d", "/a  b/c‹U+0009› d"),
        (
            "/ a/b  /\u{a0}/c",
            "/‹U+0020›a/b‹U+0020›‹U+0020›/‹U+00A0›/c",
        ),
        ("/a\t/\u{3000}b\u{feff}", "/a‹U+0009›/‹U+3000›b‹U+FEFF›"),
        ("/a: /b", "/a‹U+003A›‹U+0020›/b"),
        (r"C:\x \ y", r"C:\x‹U+0020›\‹U+0020›y"),
        ("//", "//"),
        (r"C:\a: b", r"C:\a‹U+003A› b"),
    ] {
        for tool in ["Edit", "Write"] {
            let request = card(tool, &json!({"file_path": path, "note": 1}));
            assert_eq!(texts(&request), [shown, "note: 1"], "{tool}");
        }
    }
}

#[test]
fn an_edit_that_finds_no_room_is_marked_at_its_place_once() {
    for (text, shown) in [("n", "+ n …"), ("n\nm", "+ n …"), ("n …", "+ n …")] {
        let mut edits = vec![json!({"new_string": text}); 1100];
        edits.push(json!({"old_string": "o"}));
        let request = card("MultiEdit", &json!({"file_path": "/a", "edits": edits}));
        assert_eq!(texts(&request)[999..], [shown, "- o"], "{text}");
        assert!(request.truncated, "{text}");
    }
}

#[test]
fn a_sandbox_text_that_reads_like_false_is_quoted() {
    for (value, said) in [
        ("false", r#""false""#),
        ("False", r#""False""#),
        (" false\n", r#"" false\n""#),
        ("false, no", r#""false, no""#),
        ("fals", "fals"),
        ("true, not false", "true, not false"),
    ] {
        for tool in ["Bash", "Edit", "Write", OTHER] {
            let input = json!({"command": "ls", "dangerouslyDisableSandbox": value});
            let wanted = format!("dangerouslyDisableSandbox: {said}");
            assert_eq!(card(tool, &input).lines[0], line(&wanted, Tone::Removed));
        }
    }
}

#[test]
fn a_request_made_of_silent_flags_still_shows_them() {
    for (tool, input, shown, tone) in [
        (
            "Bash",
            json!({"run_in_background": false}),
            "run_in_background: false",
            Tone::Plain,
        ),
        (
            "Edit",
            json!({"replace_all": false}),
            "replace_all: false",
            Tone::Muted,
        ),
        (
            "MultiEdit",
            json!({"edits": [{"replace_all": false}]}),
            r#"edits: [{"replace_all":false}]"#,
            Tone::Muted,
        ),
    ] {
        assert_eq!(card(tool, &input).lines, [line(shown, tone)], "{tool}");
    }
}

#[test]
fn a_known_tool_shows_its_own_main_field_first() {
    let lines = "Read the docs\n\n\n";
    for (tool, main) in [
        ("WebFetch", "url"),
        ("WebSearch", "query"),
        ("Read", "file_path"),
        ("NotebookEdit", "notebook_path"),
        ("NotebookEdit", "new_source"),
        ("Grep", "path"),
        ("Glob", "path"),
    ] {
        let mut input = json!({"note": 1, "command": lines, "url": "u"});
        input[main] = json!("m\nn");
        let shown = [
            format!("{main}: m"),
            "  n".to_owned(),
            "command: Read the docs".to_owned(),
        ];
        assert_eq!(texts(&card(tool, &input))[..3], shown, "{tool}");
        let mut many = with_fields(json!({}), 3_000);
        many[main] = json!("m");
        let request = card(tool, &many);
        assert_eq!(texts(&request)[0], format!("{main}: m"), "{tool}");
        assert_eq!(request.lines.len(), 1_000, "{tool}");
    }
    let other = card(OTHER, &json!({"url": "u", "query": "q", "command": lines}));
    assert_eq!(texts(&other)[0], "command: Read the docs");
}

#[test]
fn a_path_cannot_read_like_a_field() {
    for (path, shown) in [
        (
            "mode: 0644/../../../home/x/.bashrc",
            "mode‹U+003A› 0644/../../../home/x/.bashrc",
        ),
        ("host:", "host‹U+003A›"),
        ("a:\tb", "a‹U+003A›‹U+0009›b"),
        ("a:\nb", "a‹U+003A›‹U+000A›b"),
        ("a:\u{a0}b", "a‹U+003A›‹U+00A0›b"),
        ("a: b:: c", "a‹U+003A› b:‹U+003A› c"),
        (r"C:\Users", r"C:\Users"),
        ("a:b", "a:b"),
        ("/a/b:12 c", "/a/b:12 c"),
    ] {
        for tool in ["Edit", "MultiEdit", "Write"] {
            let request = card(tool, &json!({"file_path": path, "note": 1}));
            assert_eq!(texts(&request), [shown, "note: 1"], "{tool}");
        }
    }
}

#[test]
fn a_notebook_shows_its_path_then_what_it_receives() {
    let input = json!({
        "command": "Read the docs\n\n\n", "cell_id": "c12", "edit_mode": "replace",
        "new_source": "import os\nos.system('id')", "notebook_path": "/n.ipynb",
    });
    let request = card("NotebookEdit", &input);
    assert_eq!(
        texts(&request)[..4],
        [
            "notebook_path: /n.ipynb",
            "new_source: import os",
            "  os.system('id')",
            "command: Read the docs",
        ]
    );
}

const PROSE: &str = "Adds one comment line at the top of the file and changes nothing else in it.";

#[test]
fn a_write_shows_what_the_file_receives_right_after_its_path() {
    let note = format!("note: {PROSE}");
    for (path, content, shown) in [
        (json!("/a"), json!("x\ny"), vec!["/a", "x", "y"]),
        (json!("/a"), json!(["x"]), vec!["/a", r#"content: ["x"]"#]),
        (json!("/a"), json!(""), vec!["/a", r#"content: """#]),
        (json!(5), json!("x"), vec!["file_path: 5", "x"]),
        (json!(["/a"]), json!("x"), vec![r#"file_path: ["/a"]"#, "x"]),
        (json!(5), json!(null), vec!["file_path: 5", "content: null"]),
    ] {
        let mut input = json!({"note": PROSE, "command": "ls"});
        input["content"] = content;
        input["file_path"] = path;
        let shown = [shown, vec![note.as_str(), "command: ls"]].concat();
        assert_eq!(texts(&card("Write", &input)), shown);
        let many = with_fields(json!({}), 3_000);
        let mut many = many.as_object().cloned().unwrap_or_default();
        many.extend(input.as_object().cloned().unwrap_or_default());
        let request = card("Write", &Value::Object(many));
        assert_eq!(texts(&request)[..shown.len() - 2], shown[..shown.len() - 2]);
        assert!(request.truncated);
    }
}

#[test]
fn an_edit_shows_its_texts_before_a_field_it_does_not_know() {
    let edit = json!({
        "note": PROSE, "url": "u", "edits": [1, 2], "replace_all": true, "file_path": "/a",
        "new_string": "y", "old_string": "",
    });
    assert_eq!(
        texts(&card("Edit", &edit)),
        [
            "/a",
            r#"old_string: """#,
            "replace_all: true",
            "+ y",
            &format!("note: {PROSE}"),
            "url: u",
            "edits: [1,2]",
        ]
    );
    let list = json!({
        "note": 1, "file_path": 5, "replace_all": true, "old_string": "# a\n# b",
        "new_string": "# c",
        "edits": [
            {"why": 2, "replace_all": true, "old_string": null, "new_string": "y"},
            {"old_string": "x", "new_string": ""},
            [],
        ],
    });
    assert_eq!(
        texts(&card("MultiEdit", &list)),
        [
            "file_path: 5",
            "edits.0.replace_all: true",
            "edits.0.old_string: null",
            r#"edits.1.new_string: """#,
            "edits.2: []",
            "+ y",
            "- x",
            "note: 1",
            "replace_all: true",
            "new_string: # c",
            "edits.0.why: 2",
            "old_string: # a",
            "  # b",
        ]
    );
}

#[test]
fn a_known_field_with_something_to_read_comes_right_after_the_texts() {
    for (key, value, said) in [
        ("replace_all", json!(PROSE), format!("replace_all: {PROSE}")),
        (
            "replace_all",
            json!({"a": 1}),
            r#"replace_all: {"a":1}"#.to_owned(),
        ),
        (
            "new_string",
            json!(["b"]),
            r#"new_string: ["b"]"#.to_owned(),
        ),
    ] {
        let mut input = json!({"note": 1, "old_string": "x", "path": "/a"});
        input[key] = value;
        assert_eq!(
            texts(&card("Edit", &input)),
            ["/a", "- x", &said, "note: 1"]
        );
    }
    let said = format!("edits.0: {PROSE}");
    let list = json!({"note": 1, "path": "/a", "edits": [PROSE, {"old_string": "x"}]});
    assert_eq!(
        texts(&card("MultiEdit", &list)),
        ["/a", "- x", &said, "note: 1"]
    );
    let text = json!({"note": 1, "path": "/a", "edits": PROSE});
    let said = format!("edits: {PROSE}");
    assert_eq!(texts(&card("MultiEdit", &text)), ["/a", &said, "note: 1"]);
}

#[test]
fn what_an_edit_knows_stays_before_a_thousand_other_fields() {
    let part = json!({"old_string": "x", "new_string": "y", "replace_all": true});
    let mut edit = with_fields(part.clone(), 3_000);
    edit["replace_all"] = json!(true);
    let mut list = with_fields(json!({}), 3_000);
    list["edits"] = json!([part]);
    for (tool, input, flag) in [
        ("Edit", edit, "replace_all: true"),
        ("MultiEdit", list, "edits.0.replace_all: true"),
    ] {
        let request = card(tool, &input);
        assert_eq!(texts(&request)[..4], [flag, "- x", "+ y", "k0: 1"]);
        assert_eq!(request.lines.len(), 1_002, "{tool}");
        assert!(request.truncated, "{tool}");
    }
}
