use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::conductor::ViewPrefs;

use super::live::{
    Live, bubble, card, later_choice, masked_card, message, prefs, question, settings, starting,
    waiting_board,
};
use super::renaming::key;
use super::wheel_at;

fn shown(live: &Live) -> &'static str {
    let stage = &live.stage;
    match (stage.menu, stage.page, stage.bubble.is_some()) {
        (true, true, _) => "page",
        (true, false, _) => "board",
        (false, true, _) => "page without a board",
        (false, false, true) => "bubble",
        (false, false, false) => "nothing",
    }
}

fn open(live: &mut Live, what: &str) {
    live.stage.menu = what != "bubble";
    live.stage.page = what == "page";
    live.unveil();
    live.views();
}

fn after_a_click(live: &mut Live, label: &str) -> (Vec<String>, &'static str, bool) {
    (live.click(label), shown(live), live.stage.quit)
}

fn does(lines: &[&str], shown: &'static str) -> (Vec<String>, &'static str, bool) {
    let lines = lines.iter().map(|line| format!("gesture: {line}"));
    (lines.collect(), shown, false)
}

fn times_shown(live: &mut Live) -> usize {
    live.told(&["panel: shown at "]).len()
}

fn layout(live: &Live) -> String {
    let control = |(label, [x, y, width, height]): &(String, [i32; 4])| {
        format!("{label} {x},{y} {width}x{height}")
    };
    let controls: Vec<String> = live.stage.noted.iter().map(control).collect();
    controls.join(" | ")
}

fn a_panel_out_of_place_or_too_small_stays_hidden() {
    for (off, frames) in [(2.0, 0), (-2.0, 0), (0.9, 1), (-0.9, 1)] {
        for (side, name) in ["left", "top", "width", "height"].iter().enumerate() {
            let mut live = Live::new();
            live.panel_off[side] = off;
            live.show(Output::ShowBubble(message(7)));
            for _ in 0..4 {
                live.later(0.1);
            }
            assert_eq!(times_shown(&mut live), frames, "{name} off by {off}");
        }
    }
    let mut live = Live::new();
    live.show(Output::ShowBubble(message(7)));
    live.later(0.1);
    live.show(Output::ShowBubble(later_choice(7)));
    live.later(0.1);
    live.later(0.1);
    let name = "a bubble that grows under its veil";
    assert_eq!(times_shown(&mut live), 0, "{name}, three frames");
    live.later(0.1);
    assert_eq!(times_shown(&mut live), 1, "{name}, four frames");
}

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

fn the_page_loads_its_pictures_once() {
    let mut live = Live::new();
    open(&mut live, "board");
    let empty = live.stage.flag_textures.is_empty() && live.stage.mascot.is_none();
    assert!(empty, "the board needs no picture of the page");
    open(&mut live, "page");
    let pictures = |live: &Live| {
        let flags = live.stage.flag_textures.iter();
        let mut ids: Vec<_> = flags.map(|(.., flag)| flag.id()).collect();
        ids.extend(live.stage.mascot.as_ref().map(|(_, mascot)| mascot.id()));
        ids
    };
    let first = pictures(&live);
    assert_eq!(first.len(), 4, "three flags and the mascot");
    live.later(0.1);
    assert_eq!(pictures(&live), first, "loaded once");
}

fn every_view_keeps_its_place_and_its_height() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    live.show(Output::Prefs(prefs("taupe")));
    for (what, bubble, height, controls) in [
        (
            "board",
            None,
            210.0,
            "Tout vu 186,15 76x22 | row shop 18,43 265x48 | Laser 18,112 84x34 | \
             Pelote 108,112 84x34 | Son coin 198,112 84x34 | Réglages 221,154 28x28 | \
             Quitter 255,154 28x28 | Fermer 269,15 22x22",
        ),
        (
            "page",
            None,
            468.0,
            "Lancer à l'ouverture de session 239,53 34x20 | Mode discret 239,98 34x20 | \
             Sons 239,144 34x20 | Volume 163,144 64x20 | Plus court 178,194 24x22 | \
             Plus long 248,194 24x22 | Branché sur Claude Code 18,246 191x26 | \
             Taupe 63,282 26x26 | Noir 97,282 26x26 | Gris bleu 131,282 26x26 | \
             Roux 165,282 26x26 | Crème 199,282 26x26 | Chocolat 233,282 26x26 | \
             Taches 18,334 54x20 | Uni 79,334 35x20 | Tigré 122,334 45x20 | \
             Siamois 174,334 58x20 | Smoking 18,360 64x20 | Tricolore 89,360 65x20 | \
             Français 66,386 26x26 | English 100,386 26x26 | 日本語 134,386 26x26 | \
             version 0.0.0 230,424 53x12 | Retour 9,15 22x22 | Fermer 269,15 22x22",
        ),
        (
            "bubble",
            Some(card(1)),
            167.0,
            "Vu 236,15 46x22 | Refuser 18,105 129x34 | Valider 154,105 129x34",
        ),
        (
            "bubble",
            Some(card(5)),
            223.0,
            "Vu 236,15 46x22 | Tout voir 235,133 47x20 | Refuser 18,161 129x34 | \
             Valider 154,161 129x34",
        ),
        (
            "bubble",
            Some(masked_card()),
            193.0,
            "Vu 236,15 46x22 | Afficher 240,103 43x20 | Refuser 18,131 129x34 | \
             Valider 154,131 129x34",
        ),
        (
            "bubble",
            Some(question(&["Rouge", "Bleu"])),
            130.0,
            "Vu 236,15 46x22 | Rouge 18,68 129x34 | Bleu 154,68 129x34",
        ),
        ("bubble", Some(message(7)), 60.0, "Fermer 269,15 22x22"),
        (
            "bubble",
            Some(later_choice(7)),
            88.0,
            "Plus tard 18,40 67x20 | Fermer 269,15 22x22",
        ),
    ] {
        if let Some(bubble) = bubble {
            live.show(Output::ShowBubble(bubble));
        }
        open(&mut live, what);
        assert_eq!(layout(&live), controls, "{what}");
        assert_eq!(live.stage.panel_height.round(), height, "{controls}");
        let asked = live.panel_asked.unwrap();
        assert_eq!(asked.height(), live.stage.panel_height, "{controls}");
        assert!(
            (asked.bottom() - 943.5).abs() < 0.1,
            "above the ears: {asked:?}"
        );
        assert_eq!((asked.left(), asked.width()), (1572.0, 300.0), "{controls}");
    }
    for (height, margin, left, bottom, name) in [
        (130.0, 1700.0, 0.0, 943.5, "a cat at the left edge"),
        (400.0, 48.0, 1513.4, 659.3, "a big cat"),
    ] {
        live.show(Output::Settings(settings(height, margin, 0.0)));
        live.unveil();
        let asked = live.panel_asked.unwrap();
        assert!((asked.left() - left).abs() < 0.1, "{name}: {asked:?}");
        assert!((asked.bottom() - bottom).abs() < 0.1, "{name}: {asked:?}");
    }
}

#[test]
fn the_panel_waits_for_its_window_then_takes_its_height() {
    let mut live = Live::new();
    live.later(0.5);
    live.panel_in_place = false;
    live.show(Output::ShowBubble(message(7)));
    live.frame(1.0, Vec::new(), Vec::new());
    assert_eq!(live.stage.panel_height.round(), 60.0, "no longer 120");
    live.touch("Fermer", true);
    live.touch("Fermer", false);
    live.frame(1.3, Vec::new(), Vec::new());
    live.frame(1.5, Vec::new(), Vec::new());
    assert_eq!(live.next, Duration::ZERO, "a hidden panel asks for frames");
    let notes = live.notes();
    let told = starting(notes, &["panel: shown", "gesture: "]);
    assert_eq!(told, [""; 0], "0.5 s without its window, its cross pressed");
    assert_eq!(shown(&live), "bubble");
    live.frame(1.8, Vec::new(), Vec::new());
    assert_eq!(times_shown(&mut live), 1, "0.8 s without its window");

    live.panel_in_place = true;
    for change in ["the next bubble", "the way back", "the board", "the page"] {
        match change {
            "the next bubble" => live.show(Output::ShowBubble(message(8))),
            "the board" => live.stage.menu = true,
            "the page" => live.stage.page = true,
            _ => {
                live.stage.bubble = None;
                live.later(0.1);
                live.later(0.1);
                live.show(Output::ShowBubble(message(8)));
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            live.stage.clear_tries = 0;
        }
        live.later(0.1);
        assert_eq!(times_shown(&mut live), 0, "{change}, first frame");
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let tries = if change == "the way back" { 2 } else { 0 };
            assert_eq!(live.stage.clear_tries, tries, "{change}, backgrounds");
        }
        live.later(0.1);
        live.later(0.1);
        assert_eq!(times_shown(&mut live), 1, "{change}, three frames");
    }
    a_panel_out_of_place_or_too_small_stays_hidden();
    every_view_keeps_its_place_and_its_height();
    a_long_card_scrolls();
    the_page_loads_its_pictures_once();
}

fn the_pill_of_a_row_says_it_is_seen() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    open(&mut live, "board");
    let row = live.control("row shop");
    let mut told = Vec::new();
    for step in -16..16 {
        let spot = row + egui::vec2(8.0 * step as f32, 12.0);
        live.press_panel(spot, true);
        live.press_panel(spot, false);
        told.extend(live.told(&["gesture: "]));
    }
    assert!(!told.is_empty(), "no « Vu » on the row of a session");
    told.dedup();
    assert_eq!(told, [format!("gesture: {SEEN}")], "« Vu » of a row");
    assert_eq!(shown(&live), "board", "« Vu » of a row");
}

fn a_name_is_typed_in_the_board() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    open(&mut live, "board");
    let over = vec![egui::Event::PointerMoved(live.control("row shop"))];
    live.frame(3.0, Vec::new(), over);
    live.notes();
    live.touch("Renommer shop", true);
    live.touch("Renommer shop", false);
    assert!(live.keyboard_asked, "« Renommer » asks for the keyboard");
    let notes = live.notes();
    let told = starting(notes, &["gesture: ", "panel: asks"]);
    assert_eq!(told, ["panel: asks for the keyboard"], "« Renommer »");
    assert!(live.stage.renaming.is_some(), "« Renommer »");
    assert_eq!(shown(&live), "board", "« Renommer »");
    live.later(0.1);
    assert!(!live.keyboard_asked, "asked once");
    let typed = egui::Event::Text("bourse".into());
    live.frame(3.5, Vec::new(), vec![typed]);
    live.frame(3.6, Vec::new(), key(egui::Key::Enter));
    let told = live.told(&["gesture: "]);
    let renamed = r#"gesture: {"type":"rename","sessionId":"s1","name":"bourse"}"#;
    assert_eq!(told, [renamed], "Enter on a new name");
    assert!(live.stage.renaming.is_none(), "Enter on a new name");
}

fn the_keyboard_presses_nothing(what: &'static str) {
    let mut live = armed(card(1));
    live.show(Output::View(waiting_board()));
    open(&mut live, what);
    live.notes();
    for (step, pressed) in [egui::Key::Tab, egui::Key::Enter, egui::Key::Space]
        .into_iter()
        .enumerate()
    {
        let at = 5.0 + 0.2 * step as f64;
        live.frame(at, Vec::new(), key(pressed));
        live.frame(at + 0.1, Vec::new(), Vec::new());
        let told = live.told(&["gesture: "]);
        let told = (told.as_slice(), shown(&live));
        assert_eq!(told, (&[][..], what), "{pressed:?} on the {what}");
    }
}

#[test]
fn each_button_of_the_board_does_one_thing() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    let play = r#"{"type":"play"}"#;
    let yarn = r#"{"type":"yarn"}"#;
    let seen = r#"{"type":"seenAll"}"#;
    let home = r#"{"type":"resetHome"}"#;
    let quiet = r#"{"type":"sound","value":false}"#;
    for (start, label, moved, lines, end, brain) in [
        ("board", "Réglages", true, vec![], "page", vec![]),
        ("page", "Retour", true, vec![], "board", vec![]),
        (
            "board",
            "Tout vu",
            true,
            vec![seen],
            "board",
            vec!["update"],
        ),
        (
            "board",
            "Laser",
            true,
            vec![play],
            "nothing",
            vec!["startPlay", "update"],
        ),
        (
            "board",
            "Pelote",
            true,
            vec![yarn],
            "nothing",
            vec!["startYarn", "update"],
        ),
        (
            "board",
            "Son coin",
            true,
            vec![home],
            "board",
            vec!["resetHome", "update"],
        ),
        ("board", "Son coin", false, vec![], "board", vec![]),
        (
            "page",
            "Sons",
            true,
            vec![quiet],
            "page",
            vec!["applyPrefs", "update"],
        ),
        ("board", "Fermer", true, vec![], "nothing", vec![]),
        ("page", "Fermer", true, vec![], "nothing", vec![]),
    ] {
        live.stage.home = moved.then(|| live.home_at(900.0));
        live.stage.startup_note = Some("refused".into());
        open(&mut live, start);
        let name = format!("« {label} » from the {start}, moved {moved}");
        assert_eq!(after_a_click(&mut live, label), does(&lines, end), "{name}");
        assert_eq!(live.views(), brain, "{name}, what the brain sends");
        let kept = live.stage.startup_note.is_some();
        assert_eq!(kept, label != "Réglages", "{name}, the note of the startup");
    }

    open(&mut live, "board");
    live.touch("Réglages", true);
    live.told(&[""]);
    live.touch("Réglages", false);
    let read = live.told(&["settings: autostart "]);
    assert_eq!(read.len(), 1, "« Réglages » reads the startup: {read:?}");

    live.show(Output::ShowBubble(bubble(7)));
    open(&mut live, "board");
    let told = after_a_click(&mut live, "Pelote");
    assert_eq!(told, does(&[], "board"), "« Pelote » while a bubble waits");
    live.stage.bubble = None;

    open(&mut live, "board");
    let told = after_a_click(&mut live, "Quitter");
    assert_eq!(told, (Vec::new(), "board", true), "« Quitter »");

    the_pill_of_a_row_says_it_is_seen();
    a_name_is_typed_in_the_board();
    the_keyboard_presses_nothing("board");
    the_keyboard_presses_nothing("bubble");
}

const ALLOW: &str = r#"{"type":"decide","requestId":"r1","value":"allow"}"#;
const DENY: &str = r#"{"type":"decide","requestId":"r1","value":"deny"}"#;
const SEEN: &str = r#"{"type":"seen","sessionId":"s1"}"#;
const CLOSED: &str = r#"{"type":"bubbleClosed","id":7}"#;

fn armed(shown: pacha_core::engine::Bubble) -> Live {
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
fn the_board_closes_by_itself_unless_it_is_used() {
    let past = || Some(Instant::now());
    for what in ["board", "page"] {
        let mut live = Live::new();
        open(&mut live, what);
        let deadline = live.stage.panel_deadline.expect("a deadline");
        let left = deadline - Instant::now();
        let ten = left > Duration::from_secs(9) && left <= Duration::from_secs(10);
        assert!(ten, "the {what} closes in {left:?}");
        live.later(0.1);
        assert_eq!(
            live.stage.panel_deadline,
            Some(deadline),
            "it does not move"
        );
        assert!(
            live.next <= left,
            "it wakes the window, not in {:?}",
            live.next
        );
        let cat = vec![egui::Event::PointerMoved(live.on_cat())];
        live.frame(3.0, cat, Vec::new());
        assert_eq!(shown(&live), what, "the pointer is on the cat");
        live.notes();
        live.stage.panel_deadline = past();
        live.later(0.1);
        assert_eq!(shown(&live), "nothing", "{what}, the pointer is elsewhere");
        assert_eq!(live.stage.panel_deadline, None, "{what}, closed");
        let told = live.told(&["panel: closed"]);
        assert_eq!(told, ["panel: closed by itself"], "{what}, closed");
    }

    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    open(&mut live, "board");
    live.stage.panel_deadline = past();
    let over = vec![egui::Event::PointerMoved(egui::pos2(150.0, 100.0))];
    live.frame(3.0, Vec::new(), over);
    assert_eq!(
        live.stage.panel_deadline, None,
        "the pointer is on the board"
    );
    assert_eq!(shown(&live), "board", "the pointer is on the board");
    live.frame(3.1, Vec::new(), vec![egui::Event::PointerGone]);
    assert!(live.stage.panel_deadline.is_some(), "the pointer has left");
    live.name_a_session();
    live.stage.panel_deadline = past();
    live.later(0.1);
    assert_eq!(live.stage.panel_deadline, None, "a name is being typed");
    assert_eq!(shown(&live), "board", "a name is being typed");
    live.stage.menu = false;
    live.later(0.1);
    let named = live.stage.renaming.is_some();
    assert!(!named, "the name goes with the board, or no bubble comes");

    let mut live = Live::new();
    let never = ViewPrefs {
        close_ms: None,
        ..prefs("taupe")
    };
    live.show(Output::Prefs(never));
    open(&mut live, "board");
    assert_eq!(live.stage.panel_deadline, None, "« Jamais »");

    let mut live = armed(message(7));
    let over = egui::Event::PointerMoved(egui::pos2(150.0, 30.0));
    for (event, on) in [(over, true), (egui::Event::PointerGone, false)] {
        live.later(0.1);
        assert_eq!(live.stage.bubble_hover, !on, "before {event:?}");
        assert_eq!(live.views(), [""; 0], "before {event:?}");
        live.frame(3.0, Vec::new(), vec![event]);
        assert_eq!(live.stage.bubble_hover, on, "the pointer on a bubble");
        assert_eq!(live.views(), ["update"], "the brain is told");
    }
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

fn chosen() -> ViewPrefs {
    ViewPrefs {
        pattern: Some("plain".into()),
        sound: false,
        volume: 20.0,
        close_ms: Some(20_000.0),
        ..prefs("taupe")
    }
}

#[test]
fn each_control_of_the_settings_does_one_thing() {
    let closing = |close_ms: Option<f64>| ViewPrefs {
        close_ms,
        ..chosen()
    };
    let on = || ViewPrefs {
        discreet: true,
        sound: true,
        ..chosen()
    };
    let mut live = Live::new();
    for (prefs, label, line) in [
        (chosen(), "Noir", r#"{"type":"coat","value":"black"}"#),
        (chosen(), "Taupe", ""),
        (chosen(), "Tigré", r#"{"type":"pattern","value":"tabby"}"#),
        (chosen(), "Uni", ""),
        (chosen(), "English", r#"{"type":"language","value":"en"}"#),
        (chosen(), "Français", r#"{"type":"language","value":"fr"}"#),
        (
            chosen(),
            "Mode discret",
            r#"{"type":"discreet","value":true}"#,
        ),
        (on(), "Mode discret", r#"{"type":"discreet","value":false}"#),
        (chosen(), "Sons", r#"{"type":"sound","value":true}"#),
        (on(), "Sons", r#"{"type":"sound","value":false}"#),
        (
            chosen(),
            "Plus court",
            r#"{"type":"closeMs","value":10000}"#,
        ),
        (chosen(), "Plus long", r#"{"type":"closeMs","value":30000}"#),
        (closing(Some(5000.0)), "Plus court", ""),
        (
            closing(Some(180_000.0)),
            "Plus long",
            r#"{"type":"closeMs","value":null}"#,
        ),
        (closing(None), "Plus long", ""),
        (chosen(), "Volume", r#"{"type":"volume","value":50}"#),
        (chosen(), "Branché sur Claude Code", ""),
    ] {
        let name = format!("« {label} » with {prefs:?}");
        live.show(Output::Prefs(prefs));
        open(&mut live, "page");
        let lines: &[&str] = if line.is_empty() { &[] } else { &[line] };
        assert_eq!(
            after_a_click(&mut live, label),
            does(lines, "page"),
            "{name}"
        );
        assert!(line.is_empty() || live.saved(line), "{name}, not saved");
    }

    live.show(Output::Prefs(on()));
    open(&mut live, "page");
    live.notes();
    live.touch("Volume", true);
    assert_eq!(live.stage.volume_draft, Some(50), "« Volume » held");
    let told = live.told(&["gesture: ", "sound: "]);
    assert_eq!(told, [""; 0], "« Volume » held");
    live.touch("Volume", false);
    assert_eq!(live.stage.volume_draft, None, "« Volume » released");
    assert_eq!(live.stage.voice.volume(), 50, "« Volume » released");
    let told = live.told(&["sound: "]);
    assert_eq!(told.len(), 1, "« Volume » is heard once: {told:?}");
    assert!(told[0].starts_with("sound: mrrp at volume 50"), "{told:?}");
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(live.stage.voice.heard(), ["mrrp"], "« Volume »");
}
