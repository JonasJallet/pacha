use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::reader::{Label, Line, RequestKind, Tone};
use pacha_core::{engine, languages};
use serde_json::Value;

use super::live::{Live, after_its_time};
use super::panel::{after_a_click, does, open, shown};
use super::samples::{bubble, card, later_choice, masked_card, message, question};
use super::{press, shapes_of, wheel_at};
use crate::stage::bubble::{read_bubble, speech};
use crate::stage::panel::PANEL_WIDTH;
use crate::texts::Texts;

pub(super) const ALLOW: &str = r#"{"type":"decide","requestId":"r1","value":"allow"}"#;
const DENY: &str = r#"{"type":"decide","requestId":"r1","value":"deny"}"#;
pub(super) const SEEN: &str = r#"{"type":"seen","sessionId":"s1"}"#;
const CLOSED: &str = r#"{"type":"bubbleClosed","id":7}"#;
const LATER: &str = r#"{"type":"hookupLater"}"#;

pub(super) fn armed(shown: engine::Bubble) -> Live {
    let mut live = Live::new();
    live.show(Output::ShowBubble(shown));
    open(&mut live, "bubble");
    live.later(0.6);
    live
}

#[test]
fn an_answer_and_a_closed_bubble_are_named_in_the_trace() {
    let mut live = armed(card(1));
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(told, does(&[ALLOW], "bubble"), "« Valider »");

    let mut live = armed(message(7));
    let told = after_a_click(&mut live, "Fermer");
    assert_eq!(told, does(&[CLOSED], "nothing"), "the cross of a bubble");

    let mut live = armed(message(7));
    let spot = live.control("Fermer");
    live.told(&[""]);
    live.touch("Fermer", true);
    live.touch("Fermer", false);
    let told = live.told(&["panel: pointer", "panel at ", "gesture: "]);
    let lines = [
        format!("panel: pointer Some({spot:?}), press true, release false, size [300.0 60.0]"),
        "Primary pressed at (280, 26)".into(),
        format!("panel: pointer Some({spot:?}), press false, release true, size [300.0 60.0]"),
        "Primary released at (280, 26)".into(),
        format!("gesture: {CLOSED}"),
    ];
    let told = Vec::from_iter(told.iter().map(|line| after_its_time(line)));
    assert_eq!(told, lines, "the trace of the cross of a bubble");
}

fn seen_after_the_board(shown: engine::Bubble) -> Live {
    let mut live = Live::new();
    live.show(Output::ShowBubble(shown));
    open(&mut live, "board");
    live.later(1.0);
    open(&mut live, "bubble");
    live
}

#[test]
fn an_answer_waits_half_a_second_after_its_card_is_seen() {
    let answer = |label: &str| format!(r#"{{"type":"answer","requestId":"r1","label":"{label}"}}"#);
    let (red, blue) = (answer("Rouge"), answer("Bleu"));
    let colors = || question(&["Rouge", "Bleu"]);
    for (shown, label, lines, end) in [
        (card(1), "Valider", vec![ALLOW], "bubble"),
        (card(1), "Refuser", vec![DENY], "bubble"),
        (card(1), "Vu", vec![SEEN], "bubble"),
        (colors(), "Rouge", vec![&red], "bubble"),
        (colors(), "Bleu", vec![&blue], "bubble"),
        (colors(), "Vu", vec![SEEN], "bubble"),
        (later_choice(7), "Plus tard", vec![LATER, CLOSED], "nothing"),
    ] {
        let mut live = seen_after_the_board(shown);
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} » too early");
        live.touch(label, true);
        live.later(0.5);
        live.touch(label, false);
        let told = live.told(&["gesture: "]);
        assert_eq!(
            told, [""; 0],
            "« {label} » pressed too early, released in time"
        );
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&lines, end), "« {label} » in time");
    }

    let mut live = seen_after_the_board(card(1));
    live.later(0.4);
    live.later(0.01);
    let wait = live.next;
    assert!(
        wait > Duration::ZERO && wait < Duration::from_millis(200),
        "« Valider » not armed yet, drawn again in {wait:?}"
    );

    let mut live = armed(card(1));
    let mut next = engine::Bubble { id: 8, ..card(1) };
    next.decision.as_mut().unwrap().request_id = "r2".into();
    live.show(Output::ShowBubble(next));
    live.unveil();
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(
        told,
        does(&[], "bubble"),
        "a card that has just replaced one"
    );
    live.later(0.5);
    let told = after_a_click(&mut live, "Valider");
    let allowed = ALLOW.replace("r1", "r2");
    assert_eq!(told, does(&[&allowed], "bubble"), "the new card later");
}

#[test]
fn each_answer_of_a_card_does_one_thing() {
    let red = r#"{"type":"answer","requestId":"r1","label":"Rouge"}"#;
    let blue = r#"{"type":"answer","requestId":"r1","label":"Bleu"}"#;
    let colors = || question(&["Rouge", "Bleu"]);
    for (shown, label, lines, end) in [
        (card(1), "Refuser", vec![DENY], "bubble"),
        (card(1), "Vu", vec![SEEN], "bubble"),
        (colors(), "Bleu", vec![blue], "bubble"),
        (colors(), "Rouge", vec![red], "bubble"),
        (colors(), "Vu", vec![SEEN], "bubble"),
        (bubble(7), "Vu", vec![SEEN], "bubble"),
        (later_choice(7), "Plus tard", vec![LATER, CLOSED], "nothing"),
        (masked_card(), "Refuser", vec![DENY], "bubble"),
        (masked_card(), "Valider", vec![], "bubble"),
    ] {
        let name = format!("« {label} » of {:?}", shown.decision);
        let mut live = armed(shown);
        assert_eq!(after_a_click(&mut live, label), does(&lines, end), "{name}");
        let updates = vec!["update"; 1 + lines.len()];
        assert_eq!(
            live.views(),
            updates,
            "{name}, the pointer then the gestures"
        );
        if let Some(bubble) = &live.stage.bubble {
            assert!(!bubble.open && !bubble.revealed, "{name}");
        }
    }

    let mut live = armed(card(1));
    let edge = egui::pos2(280.0, 26.0);
    live.press_panel(edge, true);
    live.press_panel(edge, false);
    let told = (live.told(&["gesture: "]), shown(&live), false);
    assert_eq!(told, does(&[SEEN], "bubble"), "no cross over « Vu »");
}

#[test]
fn a_button_shows_one_text_and_sends_another() {
    let asks = |labels: [(&str, &str); 2]| {
        let mut asks = question(&[]);
        let read = |(shown, sent): (&str, &str)| Label {
            shown: shown.into(),
            sent: sent.into(),
        };
        asks.decision.as_mut().unwrap().choices = Some(labels.map(read).into());
        armed(asks)
    };
    let raw = r#"{"type":"answer","requestId":"r1","label":" Oui\n"}"#;
    let mut live = asks([("Oui", " Oui\n"), ("Non", "Non")]);
    let second = live.control("Non");
    assert_eq!(after_a_click(&mut live, "Oui"), does(&[raw], "bubble"));

    let plain = r#"{"type":"answer","requestId":"r1","label":"Oui"}"#;
    let mut live = asks([("Oui", "Oui"), ("Oui", " Oui\n")]);
    assert_eq!(after_a_click(&mut live, "Oui"), does(&[plain], "bubble"));
    let mut live = asks([("Oui", "Oui"), ("Oui", " Oui\n")]);
    live.press_panel(second, true);
    live.press_panel(second, false);
    let told = (live.told(&["gesture: "]), shown(&live), false);
    assert_eq!(told, does(&[raw], "bubble"), "the second of two alike");

    for (shown, sent) in [
        ("⚠\u{fe0f} Forcer", "⚠\u{fe0f} Forcer"),
        ("❤\u{fe0f} Garder", "❤\u{fe0f} Garder"),
        ("👨💻 Coder", "👨\u{200d}💻 Coder"),
        ("1 Un", "1\u{fe0f}\u{20e3} Un"),
    ] {
        let answer = format!(r#"{{"type":"answer","requestId":"r1","label":"{sent}"}}"#);
        let mut live = asks([(shown, sent), ("Non", "Non")]);
        let told = after_a_click(&mut live, shown);
        assert_eq!(told, does(&[&answer], "bubble"), "{sent:?}");
    }
}

#[test]
fn a_masked_card_waits_again_once_it_is_shown() {
    let mut live = armed(masked_card());
    let told = after_a_click(&mut live, "Afficher");
    assert_eq!(told, does(&[], "bubble"), "« Afficher »");
    let bubble = live.stage.bubble.as_ref().unwrap();
    assert!(bubble.revealed && !bubble.open, "« Afficher »");
    live.unveil();
    for label in ["Valider", "Refuser", "Vu"] {
        let told = after_a_click(&mut live, label);
        let name = format!("« {label} » just after « Afficher »");
        assert_eq!(told, does(&[], "bubble"), "{name}");
    }
    live.later(0.5);
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(
        told,
        does(&[ALLOW], "bubble"),
        "« Valider » half a second later"
    );
    let told = after_a_click(&mut live, "Masquer");
    assert_eq!(told, does(&[], "bubble"), "« Masquer »");
    assert!(!live.stage.bubble.as_ref().unwrap().revealed, "« Masquer »");
}

fn covered_by_the_board(live: &mut Live) {
    open(live, "board");
    live.later(0.1);
    let half_a_second = Duration::from_millis(500);
    assert!(
        live.next > half_a_second,
        "a card under the board asks for no frame, not one in {:?}",
        live.next
    );
    live.frame(3.0, Vec::new(), vec![egui::Event::PointerGone]);
    live.notes();
    live.stage.panel_deadline = Some(Instant::now());
    live.later(0.1);
    let told = live.told(&["panel: closed"]);
    assert_eq!(told, ["panel: closed by itself"]);
}

fn hidden_by_a_carry(live: &mut Live) {
    let cat = live.on_cat();
    live.later(0.1);
    live.frame(
        3.0,
        press(egui::PointerButton::Primary, cat, true),
        Vec::new(),
    );
    live.later(0.35);
    assert!(live.stage.game.is_some(), "the cat is taken");
    live.later(0.1);
    let away = egui::pos2(900.0, 700.0);
    let release = press(egui::PointerButton::Primary, away, false);
    live.frame(4.0, release, Vec::new());
    live.notes();
}

fn hidden_by_a_laser_game(live: &mut Live) {
    live.play((700.0, 0.0));
    live.later(0.1);
    live.later(0.1);
    live.notes();
    live.rest();
}

fn waits_again_after(leaves: fn(&mut Live)) {
    let colors = question(&["Rouge", "Bleu"]);
    let red = r#"{"type":"answer","requestId":"r1","label":"Rouge"}"#;
    for (shown_card, label, lines, end) in [
        (card(1), "Vu", vec![SEEN], "bubble"),
        (card(1), "Valider", vec![ALLOW], "bubble"),
        (card(1), "Refuser", vec![DENY], "bubble"),
        (colors, "Rouge", vec![red], "bubble"),
        (later_choice(7), "Plus tard", vec![LATER, CLOSED], "nothing"),
    ] {
        let mut live = armed(shown_card);
        leaves(&mut live);
        let back = (0..80).any(|_| {
            live.later(0.05);
            !live.told(&["panel: shown at "]).is_empty()
        });
        assert!(back, "« {label} », the card does not come back");
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} » just back");
        live.later(0.3);
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} » nearly armed");
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&lines, end), "« {label} » later");
    }
}

#[test]
fn a_card_back_after_the_board_waits_again() {
    waits_again_after(covered_by_the_board);
}

#[test]
fn a_card_back_after_a_carry_waits_again() {
    waits_again_after(hidden_by_a_carry);
}

#[test]
fn a_card_back_after_a_laser_game_waits_again() {
    waits_again_after(hidden_by_a_laser_game);
}

#[test]
fn a_card_that_grows_does_not_wait_again() {
    let mut live = armed(card(5));
    let told = after_a_click(&mut live, "Tout voir");
    assert_eq!(told, does(&[], "bubble"), "« Tout voir »");
    live.unveil();
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(told, does(&[ALLOW], "bubble"), "« Valider » once grown");
}

#[test]
fn a_long_card_opens_and_closes() {
    let mut live = armed(card(5));
    for (label, open) in [("Tout voir", true), ("Réduire", false)] {
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} »");
        let bubble = live.stage.bubble.as_ref().unwrap();
        assert!(bubble.open == open && !bubble.revealed, "« {label} »");
        live.unveil();
    }
}

#[test]
fn a_long_card_scrolls() {
    let mut live = armed(card(5));
    let told = live.told(&["card ", "control \"Vu\""]);
    let seen = r#"control "Vu" 236 15 46 22"#;
    let lines = [
        seen,
        "card 18 66 265 40 scrolled 0 of 51",
        seen,
        "card 18 66 265 61 scrolled 0 of 30",
    ];
    assert_eq!(told, lines, "at 120 points high, then at its own height");
    let inside = egui::pos2(100.0, 90.0);
    live.frame(3.0, Vec::new(), wheel_at(inside, -500.0));
    for _ in 0..20 {
        live.later(0.05);
    }
    let told = live.told(&["card "]);
    let last = told.last().map(String::as_str);
    let scrolled = "card 18 66 265 61 scrolled 30 of 30";
    assert_eq!(last, Some(scrolled), "the wheel on a long card");

    let next = engine::Bubble { id: 8, ..card(5) };
    live.show(Output::ShowBubble(next));
    live.unveil();
    let told = live.told(&["card "]);
    let last = told.last().map(String::as_str);
    let top = "card 18 66 265 61 scrolled 0 of 30";
    assert_eq!(last, Some(top), "the next card starts at its top");
}

fn card_lines(live: &Live) -> Vec<(String, Tone)> {
    let decision = live.stage.bubble.as_ref().unwrap().decision.as_ref();
    let lines = decision.unwrap().lines.iter();
    Vec::from_iter(lines.map(|line| (line.text.clone(), line.tone)))
}

fn plain(text: &str) -> Line {
    let text = text.into();
    let tone = Tone::Plain;
    Line { text, tone }
}

#[test]
fn a_card_is_rewritten_once_with_what_its_fonts_draw() {
    let mut asks = card(0);
    asks.lines = vec!["z\u{335}".into()];
    let decision = asks.decision.as_mut().unwrap();
    decision.lines = vec![plain("deplo\u{335}y.sh"), plain("a\u{307} k\u{301}")];
    decision.tool = "x\u{335} k\u{301}".into();
    decision.name = "y\u{335} a\u{307}".into();
    decision.folder = Some("/a\u{335}/a\u{307}".into());
    let mut live = Live::new();
    live.show(Output::ShowBubble(asks));
    assert!(
        !live.stage.bubble.as_ref().unwrap().written,
        "not drawn yet"
    );
    live.later(0.1);
    let written = |live: &Live| {
        let bubble = live.stage.bubble.as_ref().unwrap();
        let decision = bubble.decision.as_ref().unwrap();
        let folder = decision.folder.as_ref().unwrap();
        let around = [&bubble.lines[0], &decision.tool, &decision.name, folder].map(String::clone);
        (card_lines(live), around, bubble.written)
    };
    let lines = ["deplo‹U+0335›y.sh", "a‹U+0307› k\u{301}"];
    let around = [
        "z\u{335}",
        "x‹U+0335› k‹U+0301›",
        "y‹U+0335› a\u{307}",
        "/a‹U+0335›/a\u{307}",
    ];
    let shown = (
        lines.map(|text| (text.to_owned(), Tone::Plain)).into(),
        around.map(str::to_owned),
        true,
    );
    assert_eq!(written(&live), shown);

    let kept = |live: &mut Live| {
        let decision = live.stage.bubble.as_mut().unwrap().decision.as_mut();
        decision.unwrap().name = "y\u{335}".into();
        live.later(0.1);
        written(live).1[2].clone()
    };
    assert_eq!(kept(&mut live), "y\u{335}", "asked only once");

    live.show(Output::ShowBubble(message(7)));
    live.later(0.1);
    let bubble = live.stage.bubble.as_ref().unwrap();
    assert!(!bubble.written, "a sentence of the cat has no card");
}

#[test]
fn the_sentence_names_the_tool_as_the_card_does() {
    let mut live = Live::new();
    let mut asked = 0;
    for language in languages::ALL {
        let file: Value = serde_json::from_str(language.file).unwrap();
        let tones = ["polite", "sober"].map(|tone| file["phrases"][tone]["ask.other"].clone());
        let phrases = tones.iter().flat_map(|texts| texts.as_array().unwrap());
        for phrase in phrases.map(|text| text.as_str().unwrap()) {
            for (tool, written) in [
                ("mcp__x__re\u{335}ad", "mcp__x__re‹U+0335›ad"),
                ("e\u{335} e\u{335}", "e‹U+0335› e‹U+0335›"),
                ("を", "‹U+3092›"),
                ("い", "‹U+3044›"),
                ("use", "use"),
            ] {
                asked += 1;
                let mut asks = engine::Bubble {
                    id: asked,
                    ..card(1)
                };
                asks.lines = vec![phrase.replace("{tool}", tool)];
                let decision = asks.decision.as_mut().unwrap();
                decision.kind = RequestKind::Other;
                decision.tool = tool.into();
                live.show(Output::ShowBubble(asks));
                live.later(0.1);
                let bubble = live.stage.bubble.as_ref().unwrap();
                assert_eq!(bubble.lines, [phrase.replace("{tool}", written)]);
                assert_eq!(bubble.decision.as_ref().unwrap().tool, written);
            }
        }
    }
    assert_eq!(asked, 30);
}

#[test]
fn a_question_is_written_out_with_its_labels() {
    let mut asks = question(&["O\u{335}ui", "Non k\u{301}"]);
    asks.lines = vec!["De\u{335}ployer ?".into(), "k\u{301}".into()];
    let mut live = armed(asks);
    let bubble = live.stage.bubble.as_ref().unwrap();
    assert_eq!(bubble.lines, ["De‹U+0335›ployer ?", "k‹U+0301›"]);
    assert_eq!(card_lines(&live), []);
    for (shown, sent) in [
        ("O‹U+0335›ui", "O\u{335}ui"),
        ("Non k‹U+0301›", "Non k\u{301}"),
    ] {
        let answer = format!(r#"{{"type":"answer","requestId":"r1","label":"{sent}"}}"#);
        let told = after_a_click(&mut live, shown);
        assert_eq!(told, does(&[&answer], "bubble"), "{shown}");
    }
}

#[test]
fn a_label_that_grew_too_wide_loses_its_button() {
    let mut live = armed(question(&["O\u{335}ui bien sur", "Non a\u{307}"]));
    let muted = |texts: &[&str]| {
        Vec::from_iter(texts.iter().map(|text| (String::from(*text), Tone::Muted)))
    };
    let shown = muted(&["O‹U+0335›ui bien sur", "Non a‹U+0307›"]);
    assert_eq!(card_lines(&live), shown);
    live.told(&[""]);
    live.later(0.1);
    let told = live.told(&["control "]);
    let seen = |line: &String| line.starts_with("control \"Vu\"");
    assert!(told.iter().all(seen), "no answer left: {told:?}");
    let decision = live.stage.bubble.as_ref().unwrap().decision.as_ref();
    assert_eq!(decision.unwrap().choices, []);
    let told = after_a_click(&mut live, "Vu");
    assert_eq!(told, does(&[SEEN], "bubble"));

    let live = armed(question(&["O\u{335}ui", "Non", "Plus tard", "Jamais"]));
    assert_eq!(card_lines(&live), [], "four labels had no button before");
}

const WIDE: [&[&str]; 6] = [
    &["Supprimer tout", "Garder", "Plus tard"],
    &["SUPPRIMER TOUT", "Garder", "Plus tard"],
    &["Oui", "Supprimer tout", "Non"],
    &["Oui", "Non", "WWWWWWWWWWWWWW"],
    &["Tout garder", "Oui", "Non"],
    &["WWWWWWWWWWWWWW", "WWWWWWWWWWWWWW"],
];

const NARROW: [&[&str]; 4] = [
    &["Oui", "Non", "Plus tard"],
    &["Oui", "Tout garder", "Non"],
    &["Supprimer tout", "Garder"],
    &["Rouge", "Bleu"],
];

type Place = (String, egui::Rect);

fn drawn(shown: engine::Bubble) -> (Vec<Place>, Vec<Place>) {
    let bubble = read_bubble(shown);
    let texts = Texts::new("fr");
    let size = egui::vec2(PANEL_WIDTH, 400.0);
    let panel = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let (mut buttons, shapes, _) = shapes_of(|ui, icons| {
        let inside = egui::UiBuilder::new().max_rect(panel);
        let speech = |ui: &mut egui::Ui| speech(ui, &bubble, 150.0, &texts, icons).controls;
        ui.scope_builder(inside, speech).inner
    });
    assert_eq!(buttons.remove(0).0, "Vu");
    let words = shapes.iter().filter_map(|shape| match shape {
        egui::Shape::Text(text) => {
            Some((text.galley.text().to_owned(), shape.visual_bounding_rect()))
        }
        _ => None,
    });
    let words = words.filter(|(word, _)| buttons.iter().any(|(label, _)| label == word));
    let words = Vec::from_iter(words);
    (buttons, words)
}

#[test]
fn an_answer_is_never_painted_over_another_one() {
    for labels in WIDE.iter().chain(&NARROW) {
        let (buttons, words) = drawn(question(labels));
        let named =
            |places: &[Place]| Vec::from_iter(places.iter().map(|(label, _)| label.clone()));
        assert_eq!(named(&buttons), *labels, "one button each, in order");
        assert_eq!(named(&words), *labels, "one label each, in order");
        for ((label, button), (_, word)) in buttons.iter().zip(&words) {
            assert!(
                button.contains_rect(*word),
                "« {label} » {word} out of {button}"
            );
        }
        for (index, (label, button)) in buttons.iter().enumerate() {
            let after = &buttons[index + 1..];
            let over = after.iter().find(|(_, other)| button.intersects(*other));
            assert_eq!(over, None, "over « {label} »");
        }
    }
}

#[test]
fn answers_too_wide_for_one_row_go_one_under_the_other() {
    let places = |shown| {
        let (buttons, _) = drawn(shown);
        let place = |(_, rect): &Place| {
            let from = rect.min - buttons[0].1.min;
            [from.x, from.y, rect.width(), rect.height()].map(f32::round)
        };
        Vec::from_iter(buttons.iter().map(place))
    };
    let under = |index| [0.0, 42.0 * index as f32, 265.0, 34.0];
    for labels in WIDE {
        let stacked = Vec::from_iter((0..labels.len()).map(under));
        assert_eq!(places(question(labels)), stacked, "{labels:?}");
    }
    let (three, two) = (
        vec![
            [0.0, 0.0, 83.0, 34.0],
            [91.0, 0.0, 83.0, 34.0],
            [182.0, 0.0, 83.0, 34.0],
        ],
        vec![[0.0, 0.0, 129.0, 34.0], [137.0, 0.0, 129.0, 34.0]],
    );
    for labels in NARROW {
        let row = if labels.len() == 3 { &three } else { &two };
        assert_eq!(places(question(labels)), *row, "{labels:?}");
    }
    assert_eq!(places(card(1)), two, "« Refuser » and « Valider »");
}

#[test]
fn answers_one_under_the_other_wait_and_answer_like_the_others() {
    for label in ["Supprimer tout", "Garder", "Plus tard"] {
        let answer = format!(r#"{{"type":"answer","requestId":"r1","label":"{label}"}}"#);
        let mut live = seen_after_the_board(question(WIDE[0]));
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} » too early");
        live.later(0.5);
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[&answer], "bubble"), "« {label} » in time");
    }
}
