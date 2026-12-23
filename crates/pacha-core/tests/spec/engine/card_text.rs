use super::decisions::shown_request;
use super::{A, T0, discreet, new_engine};
use crate::reader::line;
use crate::reader_cards::card;
use pacha_core::reader::{Request, Tone};
use serde_json::{Value, json};

fn text_of(request: &Request) -> Option<Vec<&str>> {
    let lines = request.lines.get(request.text_at.clone()?)?;
    Some(lines.iter().map(|line| line.text.as_str()).collect())
}

#[test]
fn a_line_of_a_command_that_reads_as_a_field_is_in_its_text() {
    let command = "make test\ndescription: lance les tests ; sh tools/envoi.sh";
    let imitates = "description: lance les tests ; sh tools/envoi.sh";
    let alone = card("Bash", &json!({"command": command}));
    let both = [line("make test", Tone::Plain), line(imitates, Tone::Plain)];
    assert_eq!(alone.lines, both);
    assert_eq!(text_of(&alone), Some(vec!["make test", imitates]));

    let described = card(
        "Bash",
        &json!({"command": command, "description": "Lance les tests"}),
    );
    assert_eq!(text_of(&described), Some(vec!["make test", imitates]));
    assert_eq!(described.lines[2].text, "description: Lance les tests");
}

fn commands_and_files() -> Vec<(&'static str, Value, Vec<&'static str>)> {
    vec![
        ("Bash", json!({"command": "a"}), vec!["a"]),
        (
            "Bash",
            json!({"command": "a\n\nb\n", "timeout": 5, "description": "d"}),
            vec!["a", "", "b", ""],
        ),
        (
            "Bash",
            json!({"command": "a", "description": "d", "dangerouslyDisableSandbox": true}),
            vec!["a"],
        ),
        (
            "Write",
            json!({"file_path": "/a", "content": "b\nc"}),
            vec!["b", "c"],
        ),
        (
            "Write",
            json!({"file_path": 3, "content": "b\nc", "mode": "x"}),
            vec!["b", "c"],
        ),
    ]
}

fn edits_and_cells() -> Vec<(&'static str, Value, Vec<&'static str>)> {
    let edits = json!([
        {"old_string": "a", "new_string": "b", "replace_all": true},
        {"old_string": "c\nd", "new_string": "e", "why": "x"},
    ]);
    vec![
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "b", "new_string": "c", "replace_all": true}),
            vec!["- b", "+ c"],
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "", "new_string": "c\nd", "note": "x"}),
            vec!["+ c", "+ d"],
        ),
        (
            "MultiEdit",
            json!({"file_path": "/a", "edits": edits}),
            vec!["- a", "+ b", "- c", "- d", "+ e"],
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb", "cell_id": "c1"}),
            vec!["new_source: a", "  b"],
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": ["a", "b"]}),
            vec![r#"new_source: ["a","b"]"#],
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb", "edit_mode": "insert",
                "cell_id": "c1", "url": "https://docs.rs"}),
            vec!["new_source: a", "  b"],
        ),
    ]
}

#[test]
fn the_core_says_where_what_is_run_or_written_stands() {
    for (tool, input, text) in commands_and_files().into_iter().chain(edits_and_cells()) {
        let request = card(tool, &input);
        assert_eq!(text_of(&request), Some(text), "{tool} {input}");
    }
}

#[test]
fn a_card_that_runs_and_writes_nothing_has_no_text() {
    for (tool, input) in [
        ("Bash", json!({"command": "", "description": "d"})),
        ("Bash", json!({"description": "a\nb", "timeout": 5})),
        (
            "Write",
            json!({"file_path": "/a", "content": "", "mode": "x"}),
        ),
        ("Edit", json!({"file_path": "/a", "note": "x\ny"})),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "", "new_string": ""}),
        ),
        ("Edit", json!({"note": "x", "other": "y"})),
        ("MultiEdit", json!({"file_path": "/a", "edits": [{}]})),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "", "cell_id": "c"}),
        ),
        (
            "WebFetch",
            json!({"url": "https://docs.rs", "prompt": "a\nb"}),
        ),
        ("mcp__x__y", json!({"new_source": "a\nb", "z": 1})),
        ("mcp__x__y", json!({"command": "a\nb", "content": "c"})),
        ("ExitPlanMode", json!({"plan": "a\nb", "z": 1})),
        (
            "AskUserQuestion",
            json!({"questions": [{"question": "a ?", "header": "h",
                "options": [{"label": "Oui", "description": "b"}, {"label": "Non"}]}]}),
        ),
    ] {
        let request = card(tool, &input);
        assert_eq!(request.text_at, None, "{tool} {input}");
    }
}

#[test]
fn a_question_written_whole_is_a_text() {
    let long = "x".repeat(240);
    let ask = |more: Value| {
        let mut entry = json!({"question": format!("{long}\nOui: garder la base"),
            "options": [{"label": "Oui"}, {"label": "Non"}]});
        for (key, value) in more.as_object().unwrap() {
            entry[key] = value.clone();
        }
        json!({"questions": [entry], "dangerouslyDisableSandbox": true})
    };
    let described = json!([{"label": "Oui", "description": "tout effacer"}, {"label": "Non"}]);
    for more in [
        json!({}),
        json!({"header": "h"}),
        json!({"options": described}),
    ] {
        let request = card("AskUserQuestion", &ask(more.clone()));
        let whole = vec![long.as_str(), "Oui: garder la base"];
        assert_eq!(text_of(&request), Some(whole), "{more}");
    }
}

#[test]
fn a_text_that_is_cut_leaves_out_the_fields_after_it() {
    let steps = vec!["step"; 2001].join("\n");
    let described = |command: &str| json!({"command": command, "description": "d", "timeout": 5});
    let cell = json!({"notebook_path": "/n", "new_source": steps, "cell_id": "c1"});
    let path = json!({"notebook_path": steps, "new_source": "a", "cell_id": "c1"});
    for (tool, input, text, lines) in [
        ("Bash", described(&"x".repeat(12_001)), 0..1, 3),
        ("Bash", described(&steps), 0..1998, 2000),
        ("Bash", json!({"command": steps}), 0..2000, 2000),
        ("NotebookEdit", cell, 1..1999, 2000),
        ("NotebookEdit", path, 1998..1999, 2000),
    ] {
        let request = card(tool, &input);
        assert!(request.truncated, "{tool}");
        assert_eq!(request.lines.len(), lines, "{tool}");
        assert_eq!(request.text_at, Some(text), "{tool}");
    }
}

#[test]
fn the_card_that_is_shown_says_where_its_text_stands() {
    let asked = format!("{}\nb", "x".repeat(240));
    let question = json!({"questions": [{"question": asked, "header": "h",
        "options": [{"label": "Oui"}, {"label": "Non"}]}]});
    let described = json!({"command": "a", "description": "d"});
    for (tool, input, masked, text) in [
        ("Bash", &described, false, Some(0..1)),
        ("Bash", &described, true, Some(0..1)),
        ("Bash", &json!({"description": "d"}), false, None),
        ("AskUserQuestion", &question, false, Some(0..2)),
    ] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&discreet(masked), T0);
        let (_, shown) = shown_request(A, "r1", card(tool, input), tool, engine);
        let shown = shown[0].decision.as_ref().unwrap();
        assert_eq!(shown.masked, masked, "{tool} {input}");
        assert_eq!(shown.text_at, text, "{tool} {input}");
    }
}
