use super::reader::{hook, label, line, request_of};
use super::reader_cards::{card, numbered};
use pacha_core::reader::{Label, Tone, buttons_fit};
use serde_json::{Value, json};

#[test]
fn a_long_question_is_written_whole_on_the_card() {
    let lines = |question: &str| {
        card(
            "AskUserQuestion",
            &json!({"questions": [{"question": question}]}),
        )
        .lines
    };
    assert_eq!(lines(&"x".repeat(240)), []);
    let long = "x".repeat(241);
    assert_eq!(lines(&long), [line(&long, Tone::Plain)]);
    let hidden = |count: usize, code: &str| format!("{}{code}", "x".repeat(count));
    assert_eq!(lines(&hidden(232, "\u{202e}")), [], "240 once written out");
    assert_eq!(
        lines(&hidden(234, "\u{202e}")),
        [line(&hidden(234, "‹U+202E›"), Tone::Plain)],
        "235 as given, 242 once written out"
    );
}

#[test]
fn a_long_question_is_shown_as_the_same_text_in_a_short_one() {
    for (asked, shown) in [
        (
            "https://github.com\u{2044}cli\u{2044}cli@v2.example/install",
            "https://github.com‹U+2044›cli‹U+2044›cli@v2.example/install",
        ),
        ("‹U+0041›", "‹U+2039›U+0041›"),
        ("p\u{430}ypal \u{202e}", "p‹U+0430›ypal ‹U+202E›"),
        ("L’outil – déjà prêt", "L’outil – déjà prêt"),
    ] {
        let asks = |question: &str| {
            card(
                "AskUserQuestion",
                &json!({"questions": [{"question": question}]}),
            )
        };
        assert_eq!(
            asks(&format!("{asked}.")).questions[0].question,
            format!("{shown}.")
        );
        let end = "x".repeat(241);
        assert_eq!(
            asks(&format!("{asked}\n{end}")).lines,
            [line(shown, Tone::Plain), line(&end, Tone::Plain)]
        );
    }
}

#[test]
fn a_question_of_many_lines_leaves_room_for_its_answers_and_its_fields() {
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
            line(&format!("A: {long}"), Tone::Muted),
            line("B: y", Tone::Muted),
            line("header: h", Tone::Muted),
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
            "Oui: Créer",
            "header: Fichier",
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
    let blank = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": " \n", "options": [{"label": "Oui"}, {"label": "Non"}],
        }]}),
    );
    assert_eq!(
        blank.lines,
        ["question:  ", "  "].map(|text| line(text, Tone::Muted))
    );
}

#[test]
fn what_each_answer_means_comes_before_the_other_fields() {
    let long = "x".repeat(300);
    let texts = |question: Value| {
        let input = json!({"questions": [question], "dangerouslyDisableSandbox": true});
        let lines = card("AskUserQuestion", &input).lines;
        lines.into_iter().map(|line| line.text).collect::<Vec<_>>()
    };
    let asked = texts(json!({
        "question": "Je nettoie ?", "header": "Ménage", "Oui": "Ne supprime rien.", "note": long,
        "options": [
            {"label": "Oui", "description": "Supprime la base.\n  Non: Supprime tout.\n", "preview": "p"},
            {"label": "Peut-être", "description": long},
            {"label": "Non", "description": "Ne touche\u{feff} à rien."},
        ],
    }));
    assert_eq!(
        asked,
        [
            "dangerouslyDisableSandbox: true",
            "Oui: Supprime la base. Non: Supprime tout.",
            &format!("Peut-être: {long}"),
            "Non: Ne touche‹U+FEFF› à rien.",
            "header: Ménage",
            "Oui: Ne supprime rien.",
            "Oui.preview: p",
            &format!("note: {long}"),
        ]
    );
    let without_buttons = texts(json!({
        "question": long, "header": "h",
        "options": [
            {"label": "Oui, et refais tous les essais depuis le début"}, {"label": "Non", "description": "n"}, {"label": "Autre"},
        ],
    }));
    assert_eq!(
        without_buttons,
        [
            "dangerouslyDisableSandbox: true",
            &long,
            "Oui, et refais tous les essais depuis le début",
            "Non: n",
            "Autre",
            "header: h",
        ]
    );
}

#[test]
fn an_answer_that_is_cut_before_another_field_says_so() {
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "?", "header": "h",
            "options": [
                {"label": "Oui", "description": "o"},
                {"label": "Non", "description": "x".repeat(12_000)},
            ],
        }]}),
    );
    let text = &request.lines[1].text;
    assert!(text.starts_with("Non: xxx") && text.ends_with("x …"));
    assert_eq!(request.lines[2], line("header: h", Tone::Muted));
    assert!(request.truncated);
}

#[test]
fn a_question_that_the_hook_cannot_answer_has_no_buttons() {
    let options = json!([{"label": "Oui"}, {"label": "Non"}]);
    let asked = |question: Value| json!({"question": question, "options": options});
    for (questions, offered) in [
        (json!([asked(json!("Je continue ?"))]), true),
        (json!([asked(json!(""))]), true),
        (json!([asked(json!("Je continue ?")), "no"]), true),
        (json!(["no", asked(json!("Je continue ?"))]), false),
        (json!([asked(json!(3))]), false),
        (json!([asked(json!(null))]), false),
        (json!([asked(json!(["Je continue ?"]))]), false),
        (json!([{"options": options}]), false),
    ] {
        let request = card("AskUserQuestion", &json!({"questions": questions}));
        let [only] = request.questions.as_slice() else {
            panic!("one question: {questions}");
        };
        let labels = [label("Oui"), label("Non")];
        let wanted: &[Label] = if offered { &labels } else { &[] };
        assert_eq!(only.labels, wanted, "{questions}");
        let written = |text: &str| request.lines.contains(&line(text, Tone::Muted));
        assert_eq!(written("Oui") && written("Non"), !offered, "{questions}");
    }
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
        (
            vec!["Oui, et refais tous les essais depuis le début", "Non"],
            false,
        ),
        (vec!["はい", "いいえ"], true),
        (
            vec!["はい、そしてすべての試験をもう一度やり直す", "いいえ"],
            false,
        ),
        (vec!["abcdefghijklmnopqrstuvwxyzabcdef", "Non"], true),
        (vec!["abcdefghijklmnopqrstuvwxyzabcdefg", "Non"], false),
        (vec!["漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢", "Non"], true),
        (vec!["漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢漢", "Non"], false),
        (vec!["⚠\u{fe0f} abcdefghijklmnopqrstuvwxyzabc", "Non"], true),
        (
            vec!["⚠\u{fe0f} abcdefghijklmnopqrstuvwxyzabcd", "Non"],
            false,
        ),
        (vec!["✅ abcdefghijklmnopqrstuvwxyzabc", "Non"], true),
        (vec!["✅ abcdefghijklmnopqrstuvwxyzabcd", "Non"], false),
        (vec!["🆗 abcdefghijklmnopqrstuvwxyzabc", "Non"], true),
        (vec!["🆗 abcdefghijklmnopqrstuvwxyzabcd", "Non"], false),
        (
            vec!["\u{1f100} abcdefghijklmnopqrstuvwxyzabcd", "Non"],
            false,
        ),
        (vec!["🇿 abcdefghijklmnopqrstuvwxyzabcd", "Non"], false),
        (vec!["\u{2e3b}\u{2e3b}abcdefghijklmnopqrst", "Non"], true),
        (vec!["\u{2e3b}\u{2e3b}abcdefghijklmnopqrstu", "Non"], false),
        (
            vec!["\u{2e3a}\u{2e3a}\u{2e3a}abcdefghijklmnopqrst", "Non"],
            true,
        ),
        (
            vec!["\u{2e3a}\u{2e3a}\u{2e3a}abcdefghijklmnopqrstu", "Non"],
            false,
        ),
        (vec!["ᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪᾪ", "Non"], true),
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
        ("👨🏽\u{200d}💻 Coder", "👨💻 Coder", true),
        ("👩\u{1f3fb}\u{200d}💻 Coder", "👩💻 Coder", true),
        ("👩\u{1f3fb}\u{200d}👩\u{1f3ff} Oui", "👩👩 Oui", true),
        ("❤\u{fe0f}\u{200d}🔥 Oser", "❤\u{fe0f}🔥 Oser", true),
        (
            "👍\u{1f3fb} abcdefghijklmnopqrstuvwxyzabc",
            "👍 abcdefghijklmnopqrstuvwxyzabc",
            true,
        ),
        (
            "👍\u{1f3fb} abcdefghijklmnopqrstuvwxyzabcd",
            "👍 abcdefghijklmnopqrstuvwxyzabcd",
            false,
        ),
        ("👍\u{1f3fb}\u{1f3fc}", "👍‹U+1F3FC›", true),
        ("👍\u{1f3ff}👍\u{1f3fb}", "👍👍", true),
        ("☝\u{fe0f}\u{1f3fb}", "☝\u{fe0f}‹U+1F3FB›", true),
        ("☝\u{1f3fb}\u{fe0f}", "☝\u{fe0f}", true),
        ("👍 \u{1f3fb}", "👍 ‹U+1F3FB›", true),
        ("Oui\u{1f3fb}", "Oui‹U+1F3FB›", true),
        ("👨\u{200d}\u{1f3fb}", "👨‹U+200D›‹U+1F3FB›", true),
        (
            "👨\u{1f3fb}\u{1f3fc}\u{200d}💻",
            "👨‹U+1F3FC›‹U+200D›💻",
            true,
        ),
        ("1\u{fe0f}\u{20e3} Un", "1 Un", true),
        ("0\u{fe0f}\u{20e3}9\u{fe0f}\u{20e3}", "09", true),
        ("#\u{fe0f}\u{20e3} Un", "# Un", true),
        ("*\u{fe0f}\u{20e3} Un", "* Un", true),
        ("1\u{20e3} Un", "1 Un", true),
        ("1\u{fe0f} Un", "1 Un", true),
        ("1\u{fe0f}\u{fe0f}", "1‹U+FE0F›", true),
        ("1\u{20e3}\u{20e3}", "1‹U+20E3›", true),
        ("1\u{20e3}\u{fe0f}", "1‹U+FE0F›", true),
        ("/\u{fe0f}", "/‹U+FE0F›", true),
        (":\u{20e3}", ":‹U+20E3›", true),
        ("a\u{20e3}", "a‹U+20E3›", true),
        ("1\u{fe0f}\u{20e3}\u{200d}💻", "1‹U+200D›💻", true),
        ("👨\u{200d}", "👨‹U+200D›", true),
        ("👨\u{200d}rm", "👨‹U+200D›rm", true),
        ("a\u{200d}💻", "a‹U+200D›💻", true),
        ("a\u{200d}b", "a‹U+200D›b", true),
        ("a\u{fe0f}\u{200d}💻", "a‹U+FE0F›‹U+200D›💻", true),
        ("👨\u{200d}\u{200d}💻", "👨‹U+200D›‹U+200D›💻", true),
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
fn the_card_writes_what_a_button_leaves_out() {
    let request = card(
        "AskUserQuestion",
        &json!({"questions": [{
            "question": "?",
            "options": [
                {"label": "👨\u{200d}💻 Coder", "description": "x"},
                {"label": "1\u{fe0f}\u{20e3} Un", "description": "y"},
            ],
        }]}),
    );
    assert_eq!(
        request.lines,
        [
            line("👨‹U+200D›💻 Coder: x", Tone::Muted),
            line("1‹U+FE0F›‹U+20E3› Un: y", Tone::Muted),
        ]
    );
}

#[test]
fn a_label_that_its_button_shortens_is_written_without_a_description_too() {
    for (sent, written) in [
        ("👨\u{200d}💻 Coder", Some("👨‹U+200D›💻 Coder")),
        ("👨💻 Coder", None),
        ("👍\u{1f3fb} Oui", Some("👍‹U+1F3FB› Oui")),
        ("1\u{fe0f}\u{20e3} Un", Some("1‹U+FE0F›‹U+20E3› Un")),
        ("⚠\u{fe0f} Forcer", None),
        ("Oui\u{200b}", None),
        (" Oui\n vite ", None),
        ("Non: 👍\u{1f3fb}", Some("Non‹U+003A› 👍‹U+1F3FB›")),
        ("👍\u{1f3fb}:", Some("👍‹U+1F3FB›‹U+003A›")),
        ("a:👍\u{1f3fb}", Some("a:👍‹U+1F3FB›")),
        ("Non: tout", None),
        (
            "Non: supprime tout ce qui reste sur le disque",
            Some("Non‹U+003A› supprime tout ce qui reste sur le disque"),
        ),
    ] {
        let lines = |option: Value| {
            let asked =
                json!({"question": "?", "header": "h", "options": [option, {"label": "Non"}]});
            let request = card("AskUserQuestion", &json!({"questions": [asked]}));
            let lines = request.lines.into_iter().map(|line| line.text);
            lines.filter(|text| text != "Non").collect::<Vec<_>>()
        };
        let mut wanted: Vec<&str> = written.into_iter().collect();
        wanted.push("header: h");
        assert_eq!(lines(json!({"label": sent})), wanted, "{sent:?}");
    }
}

#[test]
fn the_other_fields_of_an_answer_never_read_like_its_neighbour() {
    for (option, wanted) in [
        (
            json!({"label": "Non: rien", "x": 1}),
            vec!["Non‹U+003A› rien.x: 1"],
        ),
        (
            json!({"label": "Non: 👍\u{1f3fb}", "x": 1}),
            vec!["Non‹U+003A› 👍‹U+1F3FB›", "Non‹U+003A› 👍‹U+1F3FB›.x: 1"],
        ),
        (json!({"label": "Non:", "x": 1}), vec!["Non‹U+003A›.x: 1"]),
        (json!({"label": "a:b", "x": 1}), vec!["a:b.x: 1"]),
        (
            json!({"label": "Non: rien", "description": "d", "x": 1}),
            vec!["Non: rien: d", "Non: rien.x: 1"],
        ),
    ] {
        let asked = json!({"question": "?", "options": [option, {"label": "Oui"}]});
        let lines = card("AskUserQuestion", &json!({"questions": [asked]})).lines;
        let texts: Vec<String> = lines.into_iter().map(|line| line.text).collect();
        assert_eq!(texts, wanted, "{option}");
    }
}
