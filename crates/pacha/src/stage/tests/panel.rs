use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::conductor::ViewPrefs;

use super::card::{SEEN, armed};
use super::live::{Live, starting};
use super::press;
use super::renaming::key;
use super::samples::{
    bubble, card, later_choice, masked_card, message, prefs, question, settings, waiting_board,
};

pub(super) fn shown(live: &Live) -> &'static str {
    let stage = &live.stage;
    match (stage.menu, stage.page, stage.bubble.is_some()) {
        (true, true, _) => "page",
        (true, false, _) => "board",
        (false, true, _) => "page without a board",
        (false, false, true) => "bubble",
        (false, false, false) => "nothing",
    }
}

pub(super) fn open(live: &mut Live, what: &str) {
    live.stage.menu = what != "bubble";
    live.stage.page = what == "page";
    live.unveil();
    live.views();
}

pub(super) fn after_a_click(live: &mut Live, label: &str) -> (Vec<String>, &'static str, bool) {
    (live.click(label), shown(live), live.stage.quit)
}

pub(super) fn does(lines: &[&str], shown: &'static str) -> (Vec<String>, &'static str, bool) {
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

#[test]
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

#[test]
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
        (
            "bubble",
            Some(question(&["Rouge", "Bleu", "Vert", "Jaune"])),
            88.0,
            "Vu 236,15 46x22",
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
}

#[test]
fn the_panel_stays_over_the_ears_and_on_the_screen() {
    let mut live = Live::new();
    live.show(Output::ShowBubble(later_choice(7)));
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
}

#[test]
fn the_pill_of_a_row_says_it_is_seen() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    open(&mut live, "board");
    let row = live.control("row shop");
    let mut heard = 0;
    for step in -16..16 {
        let spot = row + egui::vec2(8.0 * step as f32, 12.0);
        live.press_panel(spot, true);
        live.press_panel(spot, false);
        let told = live.told(&["gesture: "]);
        if !told.is_empty() {
            assert_eq!(told, [format!("gesture: {SEEN}")], "« Vu » of a row");
            heard += 1;
        }
    }
    assert!(heard > 0, "no « Vu » on the row of a session");
    assert_eq!(shown(&live), "board", "« Vu » of a row");
}

#[test]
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

#[test]
fn the_keyboard_presses_nothing() {
    for what in ["board", "bubble", "page"] {
        let mut live = armed(card(1));
        live.show(Output::View(waiting_board()));
        live.show(Output::Prefs(prefs("taupe")));
        open(&mut live, what);
        let wires = |(label, _): &(String, [i32; 4])| {
            label.starts_with("Brancher") || label.starts_with("Mettre")
        };
        assert!(!live.stage.noted.iter().any(wires), "no key goes near it");
        live.notes();
        let controls = live.stage.noted.len();
        for step in 1..=controls + 1 {
            let start = 5.0 + 0.1 * step as f64;
            for (after, pressed) in [
                (0.0, egui::Key::Tab),
                (0.03, egui::Key::Enter),
                (0.06, egui::Key::Space),
            ] {
                live.later(0.01);
                live.frame(start + after, Vec::new(), key(pressed));
                let told = live.told(&["gesture: "]);
                let told = (told.as_slice(), shown(&live), live.stage.quit);
                let name = format!("{pressed:?} on the {what}, after {step} Tab");
                assert_eq!(told, (&[][..], what, false), "{name}");
            }
        }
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
}

#[test]
fn a_bubble_under_the_board_is_not_read() {
    let mut live = armed(message(7));
    open(&mut live, "board");
    let over = vec![egui::Event::PointerMoved(egui::pos2(150.0, 100.0))];
    live.frame(3.0, Vec::new(), over);
    assert_eq!(
        live.stage.panel_deadline, None,
        "the pointer is on the board"
    );
    assert!(!live.stage.bubble_hover, "the bubble is under the board");
    assert_eq!(live.views(), [""; 0], "the bubble is under the board");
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
        live.later(0.1);
        live.later(0.1);
        assert!(live.next > Duration::ZERO, "{what}, nothing to draw");
        live.notes();
        live.stage.panel_deadline = past();
        live.later(0.1);
        assert_eq!(shown(&live), "nothing", "{what}, the pointer is elsewhere");
        assert_eq!(live.stage.panel_deadline, None, "{what}, closed");
        assert_eq!(live.next, Duration::ZERO, "{what}, taken off the screen");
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
}

#[test]
fn the_brain_knows_when_a_bubble_is_read() {
    let mut live = armed(message(7));
    let over = egui::Event::PointerMoved(egui::pos2(150.0, 30.0));
    for (at, event, on) in [(3.0, over, true), (4.0, egui::Event::PointerGone, false)] {
        live.later(0.1);
        assert_eq!(live.stage.bubble_hover, !on, "before {event:?}");
        assert_eq!(live.views(), [""; 0], "before {event:?}");
        live.frame(at, Vec::new(), vec![event]);
        assert_eq!(live.stage.bubble_hover, on, "the pointer on a bubble");
        assert_eq!(live.views(), ["update"], "the brain is told");
    }
}

#[test]
fn a_denser_screen_loads_finer_pictures_at_the_same_place() {
    let mut live = Live::new();
    live.show(Output::Prefs(prefs("taupe")));
    let mut look = |density: f32| {
        live.density = density;
        open(&mut live, "page");
        let stage = &live.stage;
        let (_, icons, _) = stage.panel_icons.as_ref().unwrap();
        let (_, mascot) = stage.mascot.as_ref().unwrap();
        let cat = stage.pixmap.as_ref().unwrap();
        let cat = [cat.width() as usize, cat.height() as usize];
        let told = (stage.noted.clone(), [icons[0].size(), mascot.size(), cat]);
        let drawn = live.stage.drawn.0;
        live.later(0.1);
        assert_eq!(live.stage.drawn.0, drawn, "drawn once at {density}");
        told
    };
    let (places, sizes) = look(1.0);
    let (finer_places, finer) = look(2.0);
    for ((size, twice), name) in sizes.iter().zip(&finer).zip(["icons", "mascot", "cat"]) {
        let near = |side: usize| twice[side].abs_diff(2 * size[side]) <= 1;
        assert!(near(0) && near(1), "the {name}: {size:?}, then {twice:?}");
    }
    assert_eq!(places.len(), finer_places.len());
    for ((label, place), (known, finer)) in places.iter().zip(&finer_places) {
        assert_eq!(label, known);
        let still = place
            .iter()
            .zip(finer)
            .all(|(one, two)| one.abs_diff(*two) <= 1);
        assert!(still, "« {label} » at {place:?}, then {finer:?}");
    }
}

fn click_at(live: &mut Live, label: &str, spot: egui::Pos2) {
    if live.stage.trace {
        let center = live.control(label);
        let lands = center.distance(spot) <= 1.0;
        assert!(lands, "« {label} » is at {center:?}, not at {spot:?}");
    }
    live.press_panel(spot, true);
    live.press_panel(spot, false);
}

fn an_ordinary_day(trace: bool) -> Vec<String> {
    let mut live = Live::new();
    live.stage.trace = trace;
    let mut told = Vec::new();
    let mut tell = |live: &mut Live, what: &str| {
        live.unveil();
        let (hover, game) = (live.stage.bubble_hover, live.stage.game.is_some());
        let state = (shown(live), hover, game, live.saved_home());
        told.push(format!("{what}: {state:?}, {:?}", live.views()));
    };
    live.show(Output::View(waiting_board()));
    live.show(Output::Prefs(prefs("taupe")));
    live.show(Output::ShowBubble(card(1)));
    tell(&mut live, "a card");
    live.later(0.6);
    for (x, y, label) in [(218.0, 122.0, "Valider"), (259.0, 26.0, "Vu")] {
        click_at(&mut live, label, egui::pos2(x, y));
        tell(&mut live, label);
    }
    let cat = live.on_cat();
    live.click_cat(egui::PointerButton::Primary, cat, 5.0);
    tell(&mut live, "a click on the cat");
    for (x, y, label) in [
        (235.0, 168.0, "Réglages"),
        (110.0, 295.0, "Noir"),
        (195.0, 154.0, "Volume"),
        (20.0, 26.0, "Retour"),
        (280.0, 26.0, "Fermer"),
    ] {
        click_at(&mut live, label, egui::pos2(x, y));
        tell(&mut live, label);
    }
    live.frame(
        12.0,
        press(egui::PointerButton::Primary, cat, true),
        Vec::new(),
    );
    live.later(0.35);
    tell(&mut live, "taken");
    let away = egui::pos2(900.0, 700.0);
    live.later(0.1);
    live.frame(
        15.0,
        press(egui::PointerButton::Primary, away, false),
        Vec::new(),
    );
    live.later(1.0);
    live.later(0.1);
    tell(&mut live, "landed");
    told
}

#[test]
fn the_cat_does_the_same_without_its_trace() {
    let traced = an_ordinary_day(true);
    let last = traced.last().unwrap();
    assert!(last.contains("DP-1"), "the day ends elsewhere: {last}");
    assert_eq!(an_ordinary_day(false), traced);
}
