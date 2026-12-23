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
        (vec!["⚠\u{fe0f} abcdefghijk", "Non"], true),
        (vec!["⚠\u{fe0f} abcdefghijkl", "Non"], false),
        (vec!["✅ abcdefghijk", "Non"], true),
        (vec!["✅ abcdefghijkl", "Non"], false),
        (vec!["🆗 abcdefghijk", "Non"], true),
        (vec!["🆗 abcdefghijkl", "Non"], false),
        (vec!["\u{1f100} abcdefghijkl", "Non"], false),
        (vec!["🇿 abcdefghijkl", "Non"], false),
    ] {
        assert_eq!(buttons_fit(&labels(&list)), fits, "{list:?}");
    }
}

#[test]
fn a_button_with_an_emoji_sends_what_was_written() {
    for (sent, shown, fits) in [
        ("⚠\u{fe0f} Forcer", "⚠\u{fe0f} Forcer", true),
        ("❤\u{fe0f} Garder", "❤\u{fe0f} Garder", true),
        ("👨\u{200d}💻 Coder", "👨💻 Coder", true),
        ("👨🏽\u{200d}💻 Coder", "👨🏽💻 Coder", true),
        ("❤\u{fe0f}\u{200d}🔥 Oser", "❤\u{fe0f}🔥 Oser", true),
        ("1\u{fe0f}\u{20e3} Un", "1‹U+FE0F›‹U+20E3› Un", false),
        ("👨\u{200d}", "👨‹U+200D›", true),
        ("👨\u{200d}rm", "👨‹U+200D›rm", true),
        ("a\u{200d}💻", "a‹U+200D›💻", true),
        ("a\u{200d}b", "a‹U+200D›b", true),
        ("a\u{fe0f}\u{200d}💻", "a‹U+FE0F›‹U+200D›💻", false),
        ("👨\u{200d}\u{200d}💻", "👨‹U+200D›‹U+200D›💻", false),
    ] {
        let request = card(
            "AskUserQuestion",
            &json!({"questions": [{
                "question": "?", "options": [{"label": sent}, {"label": "Non"}],
            }]}),
        );
        let labels = &request.questions[0].labels;
        let first = Label {
            shown: shown.to_owned(),
            sent: sent.to_owned(),
        };
        assert_eq!(labels, &[first, label("Non")], "{sent:?}");
        assert_eq!(buttons_fit(labels), fits, "{sent:?}");
    }
}

#[test]
fn the_card_writes_the_joiner_that_a_button_leaves_out() {
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "?",
            "options": [{"label": "👨\u{200d}💻 Coder", "description": "x"}, {"label": "Non"}],
        }]}),
    );
    assert_eq!(request.lines, [line("👨‹U+200D›💻 Coder: x", Tone::Muted)]);
}
