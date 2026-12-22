use std::time::Duration;

use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::engine;

use super::live::Live;
use super::panel::{after_a_click, does, open, shown};
use super::samples::{bubble, card, later_choice, masked_card, message, question};
use super::wheel_at;

pub(super) const ALLOW: &str = r#"{"type":"decide","requestId":"r1","value":"allow"}"#;
const DENY: &str = r#"{"type":"decide","requestId":"r1","value":"deny"}"#;
pub(super) const SEEN: &str = r#"{"type":"seen","sessionId":"s1"}"#;
const CLOSED: &str = r#"{"type":"bubbleClosed","id":7}"#;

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
    let told = live.told(&["panel: pointer", "gesture: "]);
    let lines = [
        format!("panel: pointer Some({spot:?}), press true, release false, size [300.0 60.0]"),
        format!("panel: pointer Some({spot:?}), press false, release true, size [300.0 60.0]"),
        format!("gesture: {CLOSED}"),
    ];
    assert_eq!(told, lines, "the trace of the cross of a bubble");

    let mut live = Live::new();
    live.show(Output::ShowBubble(card(1)));
    open(&mut live, "board");
    live.later(1.0);
    open(&mut live, "bubble");
    for label in ["Valider", "Refuser", "Vu"] {
        let told = after_a_click(&mut live, label);
        assert_eq!(told, does(&[], "bubble"), "« {label} » too early");
    }
    live.later(0.1);
    live.later(0.01);
    let wait = live.next;
    assert!(
        wait > Duration::ZERO && wait < Duration::from_millis(200),
        "« Valider » not armed yet, drawn again in {wait:?}"
    );
    live.touch("Valider", true);
    live.later(0.5);
    live.touch("Valider", false);
    let told = live.told(&["gesture: "]);
    assert_eq!(
        told, [""; 0],
        "« Valider » pressed too early, released in time"
    );
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(told, does(&[ALLOW], "bubble"), "« Valider » in time");
}

#[test]
fn each_answer_of_a_card_does_one_thing() {
    let red = r#"{"type":"answer","requestId":"r1","label":"Rouge"}"#;
    let blue = r#"{"type":"answer","requestId":"r1","label":"Bleu"}"#;
    let later = r#"{"type":"hookupLater"}"#;
    let colors = || question(&["Rouge", "Bleu"]);
    for (shown, label, lines, end) in [
        (card(1), "Refuser", vec![DENY], "bubble"),
        (card(1), "Vu", vec![SEEN], "bubble"),
        (colors(), "Bleu", vec![blue], "bubble"),
        (colors(), "Rouge", vec![red], "bubble"),
        (colors(), "Vu", vec![SEEN], "bubble"),
        (bubble(7), "Vu", vec![SEEN], "bubble"),
        (later_choice(7), "Plus tard", vec![later, CLOSED], "nothing"),
        (masked_card(), "Refuser", vec![DENY], "bubble"),
        (masked_card(), "Valider", vec![], "bubble"),
    ] {
        let name = format!("« {label} » of {:?}", shown.decision);
        let mut live = armed(shown);
        assert_eq!(after_a_click(&mut live, label), does(&lines, end), "{name}");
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

    let mut live = armed(masked_card());
    let told = after_a_click(&mut live, "Afficher");
    assert_eq!(told, does(&[], "bubble"), "« Afficher »");
    let bubble = live.stage.bubble.as_ref().unwrap();
    assert!(bubble.revealed && !bubble.open, "« Afficher »");
    live.unveil();
    let told = after_a_click(&mut live, "Valider");
    assert_eq!(
        told,
        does(&[], "bubble"),
        "« Valider » just after « Afficher »"
    );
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
}
