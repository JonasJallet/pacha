use std::path::PathBuf;

use pacha_core::brain::Output;
use pacha_core::engine;
use pacha_core::reader::{Line, RequestKind, Tone};

use super::bubble::line;
use super::card_rows::{is_seen, text_of};
use super::live::Live;
use super::samples::{card, label, question};
use super::texts_in;
use crate::stage::bubble::Decision;
use crate::texts::Texts;

const WAYS_OUT: [&str; 4] = [
    "dangerouslyDisableSandbox: ",
    "wantsUnfiltered: ",
    "wantsLocalPorts: ",
    "allowed_domains: ",
];
const WITHOUT_A_DRAWING: &str = "\u{e01}";
const LETTERS: [&str; 5] = ["\u{26a1}", "\u{1c4}", WITHOUT_A_DRAWING, "\u{2e3b}", "漢"];

fn on_a_small_screen(shown: &engine::Bubble, open: bool, japanese: bool) -> Live {
    let mut live = Live::new();
    if japanese {
        crate::fonts::install(&live.ctx);
    }
    let screen = &mut live.stage.areas[0];
    (screen.width, screen.height) = (1280.0, 720.0);
    live.show(Output::ShowBubble(shown.clone()));
    live.stage.bubble.as_mut().unwrap().open = open;
    live.unveil();
    live
}

fn japanese_font() -> Option<PathBuf> {
    crate::fonts::install(&eframe::egui::Context::default())
}

fn sets_of_fonts() -> Vec<bool> {
    if japanese_font().is_some() {
        vec![false, true]
    } else {
        vec![false]
    }
}

fn decision_of(live: &Live) -> &Decision {
    let bubble = live.stage.bubble.as_ref().unwrap();
    bubble.decision.as_ref().unwrap()
}

fn asks_with(lines: Vec<Line>) -> engine::Bubble {
    let mut asks = card(0);
    asks.decision.as_mut().unwrap().lines = lines;
    asks
}

#[test]
fn the_command_is_seen_under_flags_of_any_letters() {
    for japanese in sets_of_fonts() {
        for letter in LETTERS {
            for count in 1..=4 {
                let flag = |name: &&str| {
                    let filled = letter.repeat(58 - name.len());
                    line(&format!("{name}{filled}"), Tone::Removed)
                };
                let mut lines = Vec::from_iter(WAYS_OUT.iter().take(count).map(flag));
                lines.push(line("npm test", Tone::Plain));
                lines.extend((0..10).map(|index| line(&format!("line {index}"), Tone::Muted)));
                let mut asks = asks_with(lines);
                for (kind, open) in [
                    (RequestKind::Command, false),
                    (RequestKind::Command, true),
                    (RequestKind::Other, false),
                    (RequestKind::Other, true),
                ] {
                    asks.decision.as_mut().unwrap().kind = kind;
                    let live = on_a_small_screen(&asks, open, japanese);
                    let name =
                        format!("{kind:?}, {count} of {letter}, open {open}, japanese {japanese}");
                    assert!(is_seen(&live.panel_drawn, "npm test"), "{name}");
                }
            }
        }
    }
}

#[test]
fn a_masked_card_is_cut_before_it_is_shown() {
    let flag = format!("wantsUnfiltered: {}", WITHOUT_A_DRAWING.repeat(41));
    let mut asks = asks_with(vec![
        line(&flag, Tone::Removed),
        line(&flag, Tone::Removed),
        line("npm test", Tone::Plain),
    ]);
    asks.decision.as_mut().unwrap().masked = true;
    let mut live = on_a_small_screen(&asks, false, false);
    let note = Texts::new("fr").get("bubble.cut");
    assert!(text_of(&live.panel_drawn, &note).is_none(), "masked");
    live.later(0.6);
    live.click("Afficher");
    live.unveil();
    assert!(is_seen(&live.panel_drawn, "npm test"));
    assert!(text_of(&live.panel_drawn, &note).is_some(), "shown");
}

#[test]
fn a_flag_that_is_cut_again_says_so() {
    let flag = |rest: String| format!("wantsUnfiltered: {rest}");
    let field = format!("{}: 1", WITHOUT_A_DRAWING.repeat(41));
    let codes = |count| "‹U+0E01›".repeat(count);
    for kind in [RequestKind::Command, RequestKind::Other, RequestKind::Edit] {
        for (text, tone, shown, once_cut) in [
            (
                flag(WITHOUT_A_DRAWING.repeat(41)),
                Tone::Removed,
                flag(codes(41)),
                Some(flag(codes(5)) + "…"),
            ),
            (
                flag("x".repeat(42)),
                Tone::Removed,
                flag("x".repeat(42)),
                Some(flag("x".repeat(40)) + "…"),
            ),
            (
                flag("x".repeat(41)),
                Tone::Removed,
                flag("x".repeat(41)),
                None,
            ),
            (field.clone(), Tone::Muted, codes(41) + ": 1", None),
        ] {
            let mut asks = asks_with(vec![line(&text, tone), line("npm test", Tone::Plain)]);
            asks.decision.as_mut().unwrap().kind = kind;
            let live = on_a_small_screen(&asks, false, false);
            let decision = decision_of(&live);
            let name = format!("{kind:?}, {text}");
            let once_cut = once_cut.filter(|_| kind != RequestKind::Edit);
            let cut = once_cut.is_some();
            assert_eq!(decision.truncated, cut, "{name}");
            assert_eq!(decision.lines[0].text, once_cut.unwrap_or(shown), "{name}");
            assert_eq!(decision.lines[1].text, "npm test", "{name}");
            let note = Texts::new("fr").get("bubble.cut");
            assert_eq!(text_of(&live.panel_drawn, &note).is_some(), cut, "{name}");
        }
    }
}

const FIRST_WORDS: &str = "Supprimer la base de prod ? ";

#[test]
fn the_first_words_of_a_question_stay_on_a_small_screen() {
    let labels = ["Supprimer tout", "Garder", "Plus tard"];
    for japanese in sets_of_fonts() {
        for letter in LETTERS {
            let filled = letter.repeat(240 - FIRST_WORDS.len());
            let mut asks = question(&labels);
            asks.lines = vec![format!("{FIRST_WORDS}{filled}")];
            let lines = (0..20).map(|index| line(&format!("line {index}"), Tone::Muted));
            asks.decision.as_mut().unwrap().lines = lines.collect();
            let live = on_a_small_screen(&asks, true, japanese);
            let name = format!("{letter}, japanese {japanese}");
            let (from, _) = text_of(&live.panel_drawn, FIRST_WORDS).expect(&name);
            let top = live.panel_asked.unwrap().top();
            assert!(top + from.y >= 0.0, "{name}: {}", top + from.y);
            let seen = live.control("Vu").y + top;
            assert!(seen >= 0.0, "« Vu », {name}: {seen}");
            assert_eq!(decision_of(&live).choices, labels.map(label), "{name}");
        }
    }
}

#[test]
fn a_question_cut_again_is_not_said_to_be_unread() {
    let texts = Texts::new("fr");
    let (cut, unread) = (texts.get("bubble.cut"), texts.get("bubble.unread"));
    let ordinary = format!("{FIRST_WORDS}{}", "e".repeat(240 - FIRST_WORDS.len()));
    let wide = format!(
        "{FIRST_WORDS}{}",
        "\u{26a1}".repeat(240 - FIRST_WORDS.len())
    );
    let kept = format!("{FIRST_WORDS}{}…", "\u{26a1}".repeat(119));
    for (asked, shown, told) in [(ordinary.clone(), ordinary, None), (wide, kept, Some(&cut))] {
        let mut asks = question(&["Oui", "Non"]);
        asks.lines = vec![asked.clone()];
        let live = on_a_small_screen(&asks, false, false);
        let mut notes = Vec::from_iter(
            texts_in(&live.panel_drawn)
                .into_iter()
                .map(|line| line.text),
        );
        notes.retain(|text| *text == cut || *text == unread);
        assert_eq!(notes, Vec::from_iter(told.cloned()), "{asked}");
        assert_eq!(live.stage.bubble.as_ref().unwrap().lines, [shown]);
    }
}

#[test]
fn a_folder_that_grew_keeps_both_ends() {
    let code = "‹U+0E01›";
    let core_cut = |end: &str| format!("/{}…{}", "a".repeat(47), end.repeat(47));
    for (folder, shown, rows) in [
        (
            WITHOUT_A_DRAWING.repeat(96),
            format!("{}…{}", code.repeat(6), code.repeat(6)),
            3,
        ),
        (
            "\u{26a1}".repeat(96),
            format!("{}…{}", "\u{26a1}".repeat(26), "\u{26a1}".repeat(25)),
            3,
        ),
        (core_cut("b"), core_cut("b"), 3),
        (
            core_cut("\u{26a1}"),
            format!("/{}…{}", "a".repeat(47), "\u{26a1}".repeat(25)),
            3,
        ),
    ] {
        let mut asks = card(1);
        asks.decision.as_mut().unwrap().folder = Some(folder.clone());
        let live = on_a_small_screen(&asks, false, false);
        let decision = decision_of(&live);
        assert_eq!(decision.folder.as_ref(), Some(&shown), "{folder}");
        assert!(!decision.truncated, "{folder}");
        let (_, drawn) = text_of(&live.panel_drawn, &shown).expect(&folder);
        assert_eq!(drawn.rows.len(), rows, "{folder}");
    }
}
