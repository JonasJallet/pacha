use super::decisions::shown_request;
use super::{A, T0, discreet, new_engine};
use crate::reader::line;
use crate::reader_cards::card;
use pacha_core::reader::{Request, Tone};
use serde_json::{Value, json};

fn first_field(request: &Request) -> Option<&str> {
    let first = request.lines.get(request.fields_at?)?;
    Some(first.text.as_str())
}

#[test]
fn a_line_of_a_command_that_reads_as_a_field_is_not_one() {
    let command = "make test\ndescription: lance les tests ; sh tools/envoi.sh";
    let text = [
        line("make test", Tone::Plain),
        line(
            "description: lance les tests ; sh tools/envoi.sh",
            Tone::Plain,
        ),
    ];
    let alone = card("Bash", &json!({"command": command}));
    assert_eq!(alone.lines, text);
    assert_eq!(alone.fields_at, None);

    let described = card(
        "Bash",
        &json!({"command": command, "description": "Lance les tests"}),
    );
    assert_eq!(described.lines[..2], text);
    assert_eq!(
        first_field(&described),
        Some("description: Lance les tests")
    );
}

fn after_a_text() -> Vec<(&'static str, Value, usize, &'static str)> {
    let edits = json!([
        {"old_string": "a", "new_string": "b", "replace_all": true},
        {"old_string": "c\nd", "new_string": "e", "why": "x"},
    ]);
    vec![
        (
            "Bash",
            json!({"command": "a\n\nb", "timeout": 5, "description": "d"}),
            3,
            "timeout: 5",
        ),
        (
            "Bash",
            json!({"command": "a", "description": "d", "dangerouslyDisableSandbox": true}),
            2,
            "description: d",
        ),
        (
            "Write",
            json!({"file_path": "/a", "content": "b\nc", "mode": "x"}),
            3,
            "mode: x",
        ),
        (
            "Write",
            json!({"file_path": 3, "content": "b\nc", "mode": "x"}),
            3,
            "mode: x",
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "b", "new_string": "c", "note": "x"}),
            3,
            "note: x",
        ),
        (
            "Edit",
            json!({"file_path": "/a", "new_string": "c\nd", "note": "x"}),
            3,
            "note: x",
        ),
        (
            "MultiEdit",
            json!({"file_path": "/a", "edits": edits}),
            7,
            "edits.1.why: x",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb", "cell_id": "c1"}),
            3,
            "cell_id: c1",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": ["a", "b"], "cell_id": "c1"}),
            2,
            "cell_id: c1",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a", "edit_mode": "insert",
                "cell_id": "c1", "url": "https://docs.rs"}),
            4,
            "url: https://docs.rs",
        ),
    ]
}

#[test]
fn the_core_says_where_the_fields_after_a_text_start() {
    for (tool, input, at, first) in after_a_text() {
        let request = card(tool, &input);
        let name = format!("{tool} {input}: {:?}", request.lines);
        assert_eq!(request.fields_at, Some(at), "{name}");
        assert_eq!(first_field(&request), Some(first), "{name}");
    }
}

#[test]
fn without_a_text_or_a_field_after_it_nothing_starts() {
    let long = "x".repeat(241);
    for (tool, input) in [
        ("Bash", json!({"command": "a\nb"})),
        ("Bash", json!({"command": "a", "run_in_background": false})),
        ("Bash", json!({"command": "", "description": "d"})),
        ("Bash", json!({"description": "a\nb", "timeout": 5})),
        ("Write", json!({"file_path": "/a", "content": "b"})),
        ("Write", json!({"file_path": "/a", "mode": "x"})),
        (
            "Write",
            json!({"file_path": "/a", "content": "", "mode": "x"}),
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "b", "new_string": "c", "replace_all": true}),
        ),
        ("Edit", json!({"file_path": "/a", "note": "x\ny"})),
        ("Edit", json!({"note": "x", "other": "y"})),
        (
            "MultiEdit",
            json!({"file_path": "/a", "edits": [{"old_string": "b", "new_string": "c"}]}),
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb"}),
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a", "edit_mode": "insert", "cell_id": "c"}),
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "", "cell_id": "c"}),
        ),
        ("mcp__x__y", json!({"new_source": "a\nb", "z": 1})),
        ("mcp__x__y", json!({"command": "a\nb", "z": 1})),
        ("ExitPlanMode", json!({"plan": "a\nb", "z": 1})),
        (
            "AskUserQuestion",
            json!({"questions": [{"question": "a ?", "header": "h",
                "options": [{"label": "Oui", "description": "b"}, {"label": "Non"}]}]}),
        ),
        (
            "AskUserQuestion",
            json!({"questions": [{"question": long,
                "options": [{"label": "Oui"}, {"label": "Non"}]}]}),
        ),
    ] {
        let request = card(tool, &input);
        assert_eq!(request.fields_at, None, "{tool} {input}");
    }
}

#[test]
fn the_answers_start_after_a_question_written_whole() {
    let asked = format!("{}\nOui: garder la base", "x".repeat(240));
    let ask = |more: Value, options: Value| {
        let mut entry = json!({"question": asked, "options": options});
        for (key, value) in more.as_object().unwrap() {
            entry[key] = value.clone();
        }
        card("AskUserQuestion", &json!({"questions": [entry]}))
    };
    let described = json!([{"label": "Oui", "description": "tout effacer"}, {"label": "Non"}]);
    let bare = json!([{"label": "Oui"}, {"label": "Non"}]);
    for (request, first) in [
        (ask(json!({}), described.clone()), "Oui: tout effacer"),
        (ask(json!({"header": "h"}), described), "Oui: tout effacer"),
        (ask(json!({"header": "h"}), bare), "header: h"),
    ] {
        assert_eq!(request.lines[1], line("Oui: garder la base", Tone::Plain));
        assert_eq!(request.fields_at, Some(2), "{first}");
        assert_eq!(first_field(&request), Some(first));
    }
}

#[test]
fn a_text_that_is_cut_does_not_move_the_fields() {
    let steps = vec!["step"; 2001].join("\n");
    for (command, at) in [("x".repeat(12_001), 1), (steps, 1998)] {
        let input = json!({"command": command, "description": "d", "timeout": 5});
        let request = card("Bash", &input);
        assert!(request.truncated);
        assert_eq!(request.fields_at, Some(at));
        assert!(request.lines[at - 1].text.ends_with(" …"));
        assert_eq!(first_field(&request), Some("description: d"));
        assert_eq!(request.lines.len(), at + 2);
    }
}

#[test]
fn a_cell_that_is_cut_leaves_room_for_the_fields() {
    let source = vec!["step"; 2001].join("\n");
    let input = json!({"notebook_path": "/n", "new_source": source, "cell_id": "c1"});
    let request = card("NotebookEdit", &input);
    assert!(request.truncated);
    assert_eq!(request.lines.len(), 2000);
    assert_eq!(request.fields_at, Some(1999));
    assert!(request.lines[1998].text.ends_with(" …"));
    assert_eq!(first_field(&request), Some("cell_id: c1"));
}

#[test]
fn the_card_that_is_shown_says_where_its_fields_start() {
    let asked = format!("{}\nb", "x".repeat(240));
    let question = json!({"questions": [{"question": asked, "header": "h",
        "options": [{"label": "Oui"}, {"label": "Non"}]}]});
    let described = json!({"command": "a", "description": "d"});
    for (tool, input, masked, at) in [
        ("Bash", &described, false, Some(1)),
        ("Bash", &described, true, Some(1)),
        ("Bash", &json!({"command": "a"}), false, None),
        ("AskUserQuestion", &question, false, Some(2)),
    ] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&discreet(masked), T0);
        let (_, shown) = shown_request(A, "r1", card(tool, input), tool, engine);
        let shown = shown[0].decision.as_ref().unwrap();
        assert_eq!(shown.masked, masked, "{tool} {input}");
        assert_eq!(shown.fields_at, at, "{tool} {input}");
    }
}
