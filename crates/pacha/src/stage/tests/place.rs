use eframe::egui;

use super::live::Live;
use super::motion::{settled, take};
use crate::floor::Area;
use crate::stage::window::{Found, Insets};

fn screen(name: &str, left: i32, height: u32) -> Found {
    Found {
        area: Area {
            name: name.into(),
            left: left as f32,
            top: 0.0,
            width: 1920.0,
            height: height as f32,
            primary: left == 0,
        },
        origin: (left, 0),
        size: (1920, height),
        insets: Insets::default(),
    }
}

fn see(live: &mut Live, screens: &[Found]) {
    let size = winit::dpi::PhysicalSize::new(167, 173);
    let chosen = live.stage.choose_screen(screens, size, 1.0);
    assert!(chosen.is_some(), "a screen for the cat");
}

fn two_screens() -> (Live, [Found; 2]) {
    let mut live = Live::new();
    let screens = [screen("DP-1", 0, 1080), screen("DP-2", 1920, 900)];
    see(&mut live, &screens);
    live.frame(0.5, Vec::new(), Vec::new());
    (live, screens)
}

#[test]
fn a_screen_unplugged_ends_the_yarn_game() {
    let (mut live, screens) = two_screens();
    live.stage.yarn_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    live.notes();
    live.answers();
    see(&mut live, &screens);
    assert!(live.stage.yarn.is_some(), "the same screens");
    assert_eq!(live.answers(), [""; 0], "the same screens");

    see(&mut live, &screens[..1]);
    assert!(live.stage.yarn.is_none(), "a screen less");
    let told = live.told(&["yarn: "]);
    let stops = "yarn: the screens changed, the game stops";
    assert_eq!(told, [stops], "a screen less");
    let answers = live.answers();
    let over = answers.iter().any(|answer| answer == "yarnPlayed");
    assert!(over, "what the brain answers: {answers:?}");
}

#[test]
fn a_screen_unplugged_ends_the_laser_game() {
    let (mut live, screens) = two_screens();
    live.stage.play_wanted = true;
    live.frame(0.6, Vec::new(), Vec::new());
    live.step();
    live.answers();
    let over = |live: &Live| live.stage.game.as_ref().map(|game| game.over);
    see(&mut live, &screens);
    live.step();
    assert_eq!(over(&live), Some(false), "the same screens");

    see(&mut live, &screens[..1]);
    live.step();
    assert_eq!(over(&live), Some(true), "a screen less");
}

#[test]
fn a_screen_unplugged_puts_a_carried_cat_down() {
    let (mut live, screens) = two_screens();
    let above = take(&mut live) + egui::vec2(-200.0, -150.0);
    live.unveil();
    settled(&mut live);
    live.frame(2.0, vec![egui::Event::PointerMoved(above)], Vec::new());
    let held = live.motion().to.1;
    live.notes();
    live.answers();
    let carried = |live: &Live| {
        let game = live.stage.game.as_ref().unwrap();
        (game.carried.is_some(), game.motion.to.1)
    };
    see(&mut live, &screens);
    assert_eq!(carried(&live), (true, held), "the same screens");

    see(&mut live, &screens[..1]);
    assert_eq!(carried(&live), (false, 0.0), "a screen less");
    live.later(0.1);
    let told = live.told(&["carry: "]);
    assert_eq!(told, ["carry: landed, screen DP-1"], "a screen less");
    let answers = live.answers();
    assert_eq!(answers, ["pose crouch"], "told to the brain");
}
