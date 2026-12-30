use std::time::Duration;

use eframe::egui;
use eframe::egui::PointerButton::{Middle, Primary, Secondary};
use pacha_core::brain::Output;

use super::live::{Live, after_its_time, starting};
use super::samples::{message, played, waiting_board};
use super::{press, wheel_at};
use crate::stage::cat::Spot;
use crate::stage::input::grip_after;

const BESIDE: egui::Pos2 = egui::pos2(2.0, 2.0);

#[test]
fn a_held_or_moved_press_grabs_the_cat() {
    assert!(
        !grip_after(10.0, 10.299, 5.0),
        "299 ms and 5 points: still a click"
    );
    assert!(grip_after(10.0, 10.3, 0.0), "300 ms: grabbed");
    assert!(grip_after(10.0, 10.05, 6.0), "6 points: grabbed");
}

fn badge_beside_the_cat(live: &Live) -> egui::Pos2 {
    let stage = &live.stage;
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, stage.anchor.unwrap().size());
    let spot = Spot::at_home(window, stage.look.scale());
    let (center, ..) = stage.badge_spot(spot).unwrap();
    (0..36)
        .map(|step| center + egui::Vec2::angled(step as f32 / 36.0 * std::f32::consts::TAU) * 12.0)
        .find(|spot| !stage.on_cat(&live.ctx, window, *spot))
        .unwrap()
}

#[test]
fn a_short_click_on_the_cat_opens_the_board_and_a_second_one_closes_it() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    live.frame(0.5, Vec::new(), Vec::new());
    let (cat, badge) = (live.on_cat(), badge_beside_the_cat(&live));
    let mut at = 1.0;
    let mut click = |button, spot, name: &str, open: bool, lines: &[&str]| {
        live.stage.page = live.stage.menu;
        let page = live.stage.page && spot == BESIDE;
        live.notes();
        live.views();
        live.click_cat(button, spot, at);
        at += 1.0;
        let told = live.told(&["cursor: ", "click on "]);
        assert_eq!(told, lines, "{name}");
        let (menu, on_page) = (live.stage.menu, live.stage.page);
        assert_eq!((menu, on_page), (open, page), "{name}, open and on a page");
        let refreshed = if open && spot != BESIDE {
            vec!["update"]
        } else {
            Vec::new()
        };
        assert_eq!(live.views(), refreshed, "{name}, what the brain sends");
        let closes = live.stage.panel_deadline.is_some();
        assert_eq!(closes, open, "{name}, will close by itself");
        let cursor = if spot == BESIDE {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::PointingHand
        };
        assert_eq!(live.cursor, cursor, "{name}");
    };
    let nothing = "click on the cat window (on the cat: false)";
    click(Primary, BESIDE, "a click beside the cat", false, &[nothing]);
    let on_it = "click on the cat window (on the cat: true)";
    for (button, spot, name, line) in [
        (Primary, cat, "a click on the cat", on_it),
        (Secondary, cat, "a right click on the cat", on_it),
        (Primary, badge, "a click on the badge", nothing),
    ] {
        for open in [true, false] {
            click(button, spot, name, open, &["cursor: hand", line]);
            let beside = format!("a click beside the cat, after {name}");
            click(Primary, BESIDE, &beside, open, &["cursor: arrow", nothing]);
        }
    }
}

fn hold(live: &mut Live) {
    live.frame(1.0, press(Primary, live.on_cat(), true), Vec::new());
    live.frame(1.1, Vec::new(), Vec::new());
    live.frame(1.2, Vec::new(), Vec::new());
    assert!(live.stage.game.is_none(), "held for 0.2 s");
}

#[test]
fn a_press_held_on_the_cat_takes_it() {
    for board in [false, true] {
        let mut live = Live::new();
        live.frame(0.5, Vec::new(), Vec::new());
        live.stage.menu = board;
        live.stage.page = board;
        hold(&mut live);
        assert_eq!(live.stage.menu, board, "held for 0.2 s");
        let wait = live.next;
        assert!(
            wait <= Duration::from_millis(101),
            "held, woken in {wait:?}"
        );
        live.notes();
        live.answers();
        live.frame(1.35, Vec::new(), Vec::new());
        let game = live.stage.game.as_ref().expect("held for 0.35 s");
        assert!(game.carried.is_some(), "held for 0.35 s");
        let (menu, page) = (live.stage.menu, live.stage.page);
        assert_eq!((menu, page), (false, false), "held, board open {board}");
        let told = live.told(&["carry: ", "cursor: "]);
        let lines = ["carry: picked up from (1761, 0)", "cursor: grabbing"];
        assert_eq!(told, lines, "held for 0.35 s");
        assert_eq!(live.answers(), ["pose held"], "held");
        assert_eq!(live.cursor, egui::CursorIcon::Grabbing, "held");
    }

    for (button, beside, moved, taken, name) in [
        (Primary, false, 10.0, true, "a press moved by 10 points"),
        (Primary, false, 5.0, false, "a press moved by 5 points"),
        (Secondary, false, 10.0, false, "a right press on the cat"),
        (Primary, true, 10.0, false, "a press beside the cat"),
    ] {
        let mut live = Live::new();
        live.frame(0.5, Vec::new(), Vec::new());
        let spot = if beside { BESIDE } else { live.on_cat() };
        live.frame(1.0, press(button, spot, true), Vec::new());
        assert!(live.stage.game.is_none(), "{name}, before it moves");
        let away = egui::Event::PointerMoved(spot + egui::vec2(moved, 0.0));
        live.frame(1.05, vec![away], Vec::new());
        assert_eq!(live.stage.game.is_some(), taken, "{name}");
    }

    let mut live = Live::new();
    live.spin((400.0, 0.0));
    live.frame(0.5, Vec::new(), Vec::new());
    hold(&mut live);
    live.frame(1.35, Vec::new(), Vec::new());
    assert!(live.stage.game.is_some(), "held during a yarn game");
    assert!(live.stage.yarn.is_none(), "held during a yarn game");
}

#[derive(Debug, Clone, Copy)]
enum Rubbed {
    Cat,
    Beside,
    Held,
    DuringYarn,
    Wheel,
    WheelBeside,
}

fn purrs(rubbed: Rubbed) -> bool {
    let mut live = Live::new();
    if matches!(rubbed, Rubbed::DuringYarn) {
        live.spin((400.0, 0.0));
    }
    live.frame(0.5, Vec::new(), Vec::new());
    let spot = match rubbed {
        Rubbed::Beside | Rubbed::WheelBeside => BESIDE,
        _ => live.on_cat(),
    };
    let wheel = matches!(rubbed, Rubbed::Wheel | Rubbed::WheelBeside);
    let (reach, pace) = match rubbed {
        Rubbed::Held => (5.0, 0.02),
        _ if wheel => (0.0, 0.05),
        _ => (12.0, 0.05),
    };
    if matches!(rubbed, Rubbed::Held) {
        live.frame(1.0, press(Primary, spot, true), Vec::new());
    }
    for step in 1..14 {
        let away = egui::vec2(reach * (step % 2) as f32, 0.0);
        let events = if wheel {
            wheel_at(spot, 30.0)
        } else {
            vec![egui::Event::PointerMoved(spot + away)]
        };
        live.frame(1.0 + pace * f64::from(step), events, Vec::new());
    }
    live.answers().contains(&"sound purr".to_string())
}

#[test]
fn the_cat_answers_the_pointer() {
    for (rubbed, petted) in [
        (Rubbed::Cat, true),
        (Rubbed::Beside, false),
        (Rubbed::Held, false),
        (Rubbed::DuringYarn, false),
        (Rubbed::Wheel, true),
        (Rubbed::WheelBeside, false),
    ] {
        assert_eq!(purrs(rubbed), petted, "{rubbed:?}");
    }
    let mut live = Live::new();
    live.frame(0.5, vec![egui::Event::PointerMoved(BESIDE)], Vec::new());
    live.frame(1.0, Vec::new(), Vec::new());
    assert!(live.answers().is_empty(), "the pointer beside the cat");
    let onto = egui::Event::PointerMoved(live.on_cat());
    live.frame(1.1, vec![onto], Vec::new());
    assert!(live.answers().is_empty(), "nothing is waited for");
    assert!(live.stage.over, "the pointer onto the cat");
}

#[test]
fn a_window_that_stays_small_ends_the_laser_game() {
    let mut live = Live::new();
    live.window_stuck = true;
    live.frame(0.5, Vec::new(), Vec::new());
    live.stage.play_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    live.later(0.1);
    let stops = "game: the window (222x179) is not the play strip (1920x1080), the game stops";
    assert!(!live.notes().contains(&stops.to_string()), "under the veil");
    live.unveil();
    live.later(0.1);
    live.later(0.1);
    let told = live.told(&["game: the window"]);
    assert_eq!(told, [stops], "a laser game in a small window");
    live.step();
    let over = live.told(&["game: over"]);
    assert_eq!(over.len(), 1, "what the brain answers: {over:?}");
}

#[test]
fn a_middle_click_on_the_cat_asks_for_the_laser() {
    let mut live = Live::new();
    live.wake();
    live.frame(0.5, Vec::new(), Vec::new());
    for (beside, wanted, name) in [
        (true, false, "a middle click beside the cat"),
        (false, true, "a middle click on the cat"),
    ] {
        let spot = if beside { BESIDE } else { live.on_cat() };
        live.click_cat(Middle, spot, if beside { 1.0 } else { 2.0 });
        live.notes();
        live.step();
        assert_eq!(live.stage.play_wanted, wanted, "{name}");
        assert!(!live.stage.yarn_wanted && !live.stage.menu, "{name}");
        let told = live.told(&["game: ", "yarn: "]);
        let asked: &[&str] = if wanted { &["game: requested"] } else { &[] };
        assert_eq!(told, asked, "{name}");
    }
}

#[test]
fn the_laser_dot_leads_the_cat() {
    let mut live = Live::new();
    live.dock();
    live.wake();
    live.frame(0.5, Vec::new(), Vec::new());
    live.stage.play_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    live.unveil();
    live.targets();
    let mut targets = Vec::new();
    for (at, x) in [(3.0, 1000.0), (4.0, 600.0)] {
        let dot = egui::pos2(x, 1030.0);
        let moved = vec![egui::Event::PointerMoved(dot)];
        live.frame(at, moved, Vec::new());
        let game = live.stage.game.as_ref().unwrap();
        assert_eq!(game.dot, Some(dot), "the dot at {x}");
        let told = live.targets();
        assert_eq!(told.len(), 1, "the dot at {x}: {told:?}");
        targets.extend(told);
    }
    let beside = targets[0] - 1000.0;
    assert!(
        beside > 0.0 && beside < 50.0,
        "it stops at the dot: {beside}"
    );
    assert_eq!(targets[1] - 600.0, beside, "it follows the dot");
    let gone = vec![egui::Event::PointerGone];
    live.frame(5.0, gone, Vec::new());
    assert_eq!(live.stage.game.as_ref().unwrap().dot, None, "no dot left");
}

#[test]
fn a_waiting_bubble_stays_away_while_the_cat_is_carried_or_plays() {
    let mut live = Live::new();
    live.show(Output::ShowBubble(message(7)));
    live.frame(0.5, Vec::new(), Vec::new());
    assert!(live.panel_asked.is_some(), "at rest");
    let hand = live.corner() + live.on_cat().to_vec2();
    live.frame(1.0, press(Primary, live.on_cat(), true), Vec::new());
    assert!(live.panel_asked.is_some(), "pressed");
    for at in [1.35, 1.4, 1.5, 1.6, 2.0] {
        live.frame(at, Vec::new(), Vec::new());
        assert!(live.stage.game.is_some(), "carried at {at} s");
        assert_eq!(live.panel_asked, None, "carried at {at} s");
    }
    let above = hand - egui::vec2(0.0, 150.0);
    live.frame(2.1, vec![egui::Event::PointerMoved(above)], Vec::new());
    live.frame(2.2, press(Primary, above, false), Vec::new());
    assert_eq!(live.panel_asked, None, "let go");
    live.frame(2.3, Vec::new(), Vec::new());
    assert_eq!(live.panel_asked, None, "falling");
    live.frame(3.0, Vec::new(), Vec::new());
    assert_eq!(live.panel_asked, None, "landing");
    live.frame(3.1, Vec::new(), Vec::new());
    assert!(live.panel_asked.is_some(), "landed");

    live.play((400.0, 0.0));
    for at in [3.2, 3.3, 3.4] {
        live.frame(at, Vec::new(), Vec::new());
        assert_eq!(live.panel_asked, None, "a laser game at {at} s");
    }
    live.order(played(400.0), 3.5);
    live.frame(3.6, Vec::new(), Vec::new());
    assert!(live.panel_asked.is_some(), "after the laser game");
}

fn told_once(live: &mut Live, who: &str, name: &str) {
    let notes = live.notes();
    let told = starting(notes.clone(), &[&format!("{who}: click")]);
    assert_eq!(told, [format!("{who}: click, the game stops")], "{name}");
    let over = starting(notes, &[&format!("{who}: over")]);
    assert_eq!(over.len(), 1, "{name}, what the brain answers: {over:?}");
    let asked = live.stage.play_wanted || live.stage.yarn_wanted;
    assert!(!live.stage.menu && !asked, "{name} does nothing else");
}

fn a_click_ends_the_yarn_game(button: egui::PointerButton, beside: bool) {
    let name = format!("{button:?} during a yarn game, beside the cat {beside}");
    let mut live = Live::new();
    live.frame(0.5, Vec::new(), Vec::new());
    live.stage.yarn_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    assert!(live.stage.yarn.is_some(), "{name}");
    live.frame(1.0, Vec::new(), Vec::new());
    let spot = if beside { BESIDE } else { live.on_cat() };
    live.notes();
    live.click_cat(button, spot, 1.1);
    live.step();
    told_once(&mut live, "yarn", &name);
    assert!(live.stage.yarn.is_none(), "{name}");
}

fn a_press_ends_the_laser_game(button: egui::PointerButton) {
    let name = format!("{button:?} during a laser game");
    let mut live = Live::new();
    live.frame(0.5, Vec::new(), Vec::new());
    let (corner, spot) = (live.corner(), live.on_cat());
    live.stage.play_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    let hand = corner + spot.to_vec2();
    live.notes();
    let click = [true, false].map(|down| press(button, hand, down)).concat();
    live.frame(0.7, click, Vec::new());
    live.step();
    assert!(live.stage.veil.is_some(), "{name}, under its veil");
    assert_eq!(live.told(&["game: "]), [""; 0], "{name}, under its veil");
    assert!(live.stage.game.is_some(), "{name}, under its veil");
    live.unveil();
    assert!(live.stage.game.is_some(), "{name}, after its veil");
    live.notes();
    live.frame(3.0, press(button, hand, true), Vec::new());
    live.step();
    live.frame(3.1, press(button, spot, false), Vec::new());
    told_once(&mut live, "game", &name);
    live.later(0.1);
    assert!(live.stage.game.is_none(), "{name}");
}

#[test]
fn a_click_ends_the_yarn_game_and_opens_nothing() {
    let mut live = Live::new();
    live.spin((400.0, 0.0));
    live.frame(0.5, Vec::new(), Vec::new());
    live.click_cat(Primary, live.on_cat(), 1.0);
    let told = live.told(&["yarn: "]);
    let name = "a click on the cat during a yarn game";
    assert_eq!(told, ["yarn: click, the game stops"], "{name}");
    assert!(!live.stage.menu, "{name}");

    assert!(!live.stage.input_shaped());
    for button in [Primary, Secondary, Middle] {
        a_click_ends_the_yarn_game(button, false);
        a_click_ends_the_yarn_game(button, true);
    }
}

#[test]
fn a_press_ends_the_laser_game_once_its_veil_is_gone() {
    for button in [Primary, Secondary, Middle] {
        a_press_ends_the_laser_game(button);
    }
}

#[test]
fn the_cat_window_forgets_a_pointer_that_goes_to_the_panel() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    live.frame(0.5, Vec::new(), Vec::new());
    let cat = live.on_cat();
    live.click_cat(Primary, cat, 1.0);
    live.unveil();
    assert!(live.stage.over && live.stage.menu, "the board of a click");
    let events = live.told(&["cat window at "]);
    let events = Vec::from_iter(events.iter().map(|line| after_its_time(line)));
    let at = format!("at ({:.0}, {:.0})", cat.x, cat.y);
    let click = ["pressed", "released"].map(|gesture| format!("Primary {gesture} {at}"));
    assert_eq!(events, click, "the trace of a click on the cat");

    let pill = live.control("Tout vu");
    let onto = vec![egui::Event::PointerMoved(pill)];
    live.frame(3.0, vec![egui::Event::PointerGone], onto);
    let notes = live.notes();
    let told = starting(notes, &["cat window at ", "cursor: "]);
    let told = Vec::from_iter(told.iter().map(|line| after_its_time(line)));
    assert_eq!(told, ["pointer gone", "cursor: arrow"], "gone to the board");
    assert!(!live.stage.over, "gone to the board");
    assert_eq!(live.stage.panel_deadline, None, "the board is being read");
    let seen = r#"gesture: {"type":"seenAll"}"#;
    assert_eq!(live.click("Tout vu"), [seen], "« Tout vu » after the cat");
    assert!(live.stage.menu, "the board is still there");
}
