use super::reader::{hook, label, line, request_of};
use super::reader_cards::{card, numbered};
use pacha_core::reader::{Label, Tone, buttons_fit};
use serde_json::json;

#[test]
fn a_long_question_is_written_whole_on_the_card() {
    let lines = |count: usize| {
        let question = "x".repeat(count);
        card(
            "AskUserQuestion",
            &json!({"questions": [{"question": question}]}),
        )
        .lines
    };
    assert_eq!(lines(240), []);
    assert_eq!(lines(241), [line(&"x".repeat(241), Tone::Plain)]);
}

#[test]
fn a_question_of_many_lines_leaves_room_for_its_fields_the_short_ones_first() {
    let long = "x".repeat(300);
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": numbered("step", 3000), "header": "h",
            "options": [{"label": "A", "description": long}, {"label": "B", "description": "y"}],
        }]}),
    );
    assert_eq!(request.lines.len(), 2000);
    assert_eq!(request.lines[0], line("step 1", Tone::Plain));
    assert_eq!(
        request.lines[1996..],
        [
            line("step 1997 …", Tone::Plain),
            line("header: h", Tone::Muted),
            line("B: y", Tone::Muted),
            line(&format!("A: {long}"), Tone::Muted),
        ]
    );
    assert!(request.truncated);
}

#[test]
fn the_options_of_a_question_are_described_on_the_card() {
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "Je crée salut.txt ?", "header": "Fichier", "multiSelect": false,
            "options": [
                {"label": "Oui", "description": "Créer", "preview": "p"}, {"label": "Non"}, {"label": 3},
            ],
        }]}),
    );
    assert_eq!(
        request.lines,
        [
            "header: Fichier",
            "Oui: Créer",
            "Oui.preview: p",
            r#"options.2: {"label":3}"#
        ]
        .map(|text| line(text, Tone::Muted))
    );
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "?", "options": [{"label": "Option A: rapide", "description": "x"}],
        }]}),
    );
    assert_eq!(request.lines, [line("Option A: rapide: x", Tone::Muted)]);
}

#[test]
fn a_label_without_a_button_is_written_on_the_card() {
    let long = "x".repeat(81);
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "?", "options": [{"label": long}, {"label": "N\u{feff}on"}],
        }]}),
    );
    assert_eq!(
        request.lines,
        [line(&long, Tone::Muted), line("N‹U+FEFF›on", Tone::Muted)]
    );
}

#[test]
fn what_a_question_carries_besides_its_text_is_on_its_card() {
    let request = card(
        "AskUserQuestion",
        &json!({
            "questions": ["no", {"question": "", "options": "x", "multiSelect": true}],
            "metadata": {"source": "m"}, "dangerouslyDisableSandbox": true,
        }),
    );
    let mut wanted = vec![line("dangerouslyDisableSandbox: true", Tone::Removed)];
    wanted.extend(
        [
            r#"metadata: {"source":"m"}"#,
            "questions.0: no",
            r#"question: """#,
            "options: x",
            "multiSelect: true",
        ]
        .map(|text| line(text, Tone::Muted)),
    );
    assert_eq!(request.lines, wanted);
}

#[test]
fn a_question_that_is_cut_says_so() {
    let request = |count: usize, clipped: bool| {
        request_of(&hook(json!({
            "hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion",
            "tool_input": {"questions": [{"question": "x".repeat(count)}]}, "pacha_clipped": clipped,
        })))
        .truncated
    };
    assert!(!request(12_000, false));
    assert!(request(12_001, false));
    assert!(request(3, true));
}

#[test]
fn three_short_labels_at_most_have_buttons() {
    let labels = |list: &[&str]| list.iter().map(|text| label(text)).collect::<Vec<Label>>();
    for (list, fits) in [
        (vec!["Oui", "Non"], true),
        (vec!["Oui", "Non", "Peut-être"], true),
        (vec!["Oui"], false),
        (vec!["A", "B", "C", "D"], false),
        (vec!["Oui, et refais tous les essais", "Non"], false),
        (vec!["はい", "いいえ"], true),
        (vec!["はい、すべての試験をやり直す", "いいえ"], false),
        (vec!["abcdefghijklmn", "Non"], true),
        (vec!["abcdefghijklmno", "Non"], false),
        (vec!["漢漢漢漢漢漢漢", "Non"], true),
        (vec!["漢漢漢漢漢漢漢漢", "Non"], false),
    ] {
        assert_eq!(buttons_fit(&labels(&list)), fits, "{list:?}");
    }
}
