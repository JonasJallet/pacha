use eframe::egui;
use eframe::egui::PointerButton::Primary;

use super::live::Live;
use super::press;
use crate::floor::Area;
use crate::stage::motion::{
    CLING_PAD, CLING_SIDE, CLING_UP, MIDDLE, Motion, TILT_DOWN, TILT_UP, cling_support, fall,
    leaning, tilt_toward, wall_placement,
};

#[test]
fn at_the_wall_it_rises_then_stays() {
    let tilt = tilt_toward(None, None, Some(true), 1.0).expect("a turn");
    assert!(tilt.right, "the right wall");
    assert_eq!(tilt.weight(1.0), 0.0, "it starts standing");
    let middle = tilt.weight(1.0 + TILT_UP / 2.0);
    assert!(middle > 0.3 && middle < 0.7, "{middle}");
    assert_eq!(tilt.weight(1.0 + TILT_UP), 1.0, "then against the wall");
}

#[test]
fn at_the_foot_of_the_wall_it_turns_back_onto_its_feet() {
    let tilt = tilt_toward(None, Some(false), None, 2.0).expect("a turn");
    assert!(!tilt.right, "the left wall");
    assert_eq!(tilt.weight(2.0), 1.0, "it starts against the wall");
    assert_eq!(tilt.weight(2.0 + TILT_DOWN), 0.0, "then standing");
    const { assert!(TILT_DOWN <= 0.25) };
}

#[test]
fn an_interrupted_turn_resumes_from_where_it_is() {
    let up = tilt_toward(None, None, Some(true), 0.0).unwrap();
    let halfway = up.weight(TILT_UP / 2.0);
    let down = tilt_toward(Some(&up), Some(true), None, TILT_UP / 2.0).unwrap();
    assert!(
        (down.weight(TILT_UP / 2.0) - halfway).abs() < 1e-6,
        "no jump"
    );
    assert!(down.seconds < TILT_DOWN, "it has less way to go");
    assert_eq!(down.weight(TILT_UP / 2.0 + down.seconds), 0.0);
}

#[test]
fn without_a_wall_change_no_new_turn() {
    assert_eq!(tilt_toward(None, Some(true), Some(true), 0.0), None);
    assert_eq!(tilt_toward(None, None, None, 0.0), None);
    let up = tilt_toward(None, None, Some(false), 0.0).unwrap();
    assert_eq!(
        tilt_toward(Some(&up), Some(false), Some(false), 0.1),
        Some(up),
        "the current turn goes on"
    );
}

#[test]
fn the_turn_ends_exactly_on_the_poses_on_either_side() {
    let (scale, ground) = (0.38, 330.0);
    let stand = egui::pos2(900.0, 1100.0);
    let wall = egui::pos2(1920.0, 1020.0);
    for right in [false, true] {
        assert_eq!(
            leaning(stand, wall, right, 1.0, scale, ground),
            wall_placement(wall, right, scale, ground)
        );
        for w in [0.0, 0.25, 0.5, 1.0] {
            let (view, rect) = leaning(stand, wall, right, w, scale, ground);
            let pivot = rect.min + egui::vec2(view.dx + MIDDLE * scale, view.dy + ground * scale);
            let expected = stand.lerp(wall, w);
            assert!(
                (pivot - expected).length() < 1e-3,
                "{w}: {pivot:?} vs {expected:?}"
            );
            assert_eq!(view.turn, w * if right { -90.0 } else { 90.0 });
            assert_eq!(view.flip, right, "facing its wall all along");
            assert!(
                (rect.width() - CLING_SIDE * scale).abs() < 1e-3,
                "{}",
                rect.width()
            );
        }
    }
    let (_, rect) = wall_placement(wall, false, scale, ground);
    assert!(
        (rect.min - (wall - egui::vec2(CLING_PAD * scale, CLING_UP * scale))).length() < 1e-3,
        "{:?}",
        rect.min
    );
}

#[test]
fn at_the_wall_the_paws_are_at_the_height_of_the_core() {
    assert_eq!(cling_support(0.0, 0.5), 110.0);
    assert_eq!(cling_support(500.0, 0.5), 460.0);
}

#[test]
fn a_fall_speeds_up() {
    let drop = fall((100.0, 500.0), 100.0, 2.0);
    assert!(
        (drop.seconds - (2.0 * 400.0 / 2500.0_f64).sqrt()).abs() < 1e-6,
        "{}",
        drop.seconds
    );
    let (x, y) = drop.at(2.0 + drop.seconds / 2.0);
    assert!(
        (x - 100.0).abs() < 1e-3 && (y - 400.0).abs() < 0.5,
        "halfway through, a quarter of the height: ({x}, {y})"
    );
    assert_eq!(drop.at(2.0 + drop.seconds + 0.01), (100.0, 100.0));
    assert!(drop.gliding(2.0 + drop.seconds / 2.0) && !drop.gliding(2.0 + drop.seconds + 0.01));
}

#[test]
fn dropped_below_its_floor_it_lands_at_once() {
    let drop = fall((2500.0, 50.0), 120.0, 0.0);
    assert_eq!(drop.at(0.0), (2500.0, 120.0));
    assert!(!drop.gliding(0.0));
}

#[test]
fn a_leap_follows_a_parabola() {
    let leap = Motion {
        from: (100.0, 0.0),
        to: (300.0, 0.0),
        peak: 80.0,
        start: 10.0,
        seconds: 1.0,
        fall: false,
    };
    let (x, y) = leap.at(10.5);
    assert!(
        (x - 200.0).abs() <= 1.0 && (y - 80.0).abs() <= 1.0,
        "({x}, {y})"
    );
    assert_eq!(leap.at(11.0), (300.0, 0.0));
    assert_eq!(leap.at(9.0), (100.0, 0.0));
    let drop = Motion {
        from: (0.0, 200.0),
        to: (0.0, 0.0),
        peak: 0.0,
        start: 0.0,
        seconds: 1.0,
        fall: false,
    };
    assert_eq!(drop.at(0.5), (0.0, 100.0));
    assert!(leap.gliding(10.5) && !leap.gliding(11.0));
}

pub(super) fn take(live: &mut Live) -> egui::Pos2 {
    live.frame(0.5, Vec::new(), Vec::new());
    let spot = live.on_cat();
    let hand = live.corner() + spot.to_vec2();
    live.frame(1.0, press(Primary, spot, true), Vec::new());
    live.frame(1.35, Vec::new(), Vec::new());
    let game = live.stage.game.as_ref().expect("a press held for 0.35 s");
    assert!(game.carried.is_some(), "a press held for 0.35 s");
    hand
}

fn held_at(live: &Live) -> (f32, f32) {
    live.stage.game.as_ref().unwrap().motion.to
}

fn close(found: (f32, f32), wanted: (f32, f32)) -> bool {
    (found.0 - wanted.0).abs() < 0.1 && (found.1 - wanted.1).abs() < 0.1
}

#[test]
fn the_edges_and_the_floors_hold_a_dropped_cat() {
    for (pull, landing, name) in [
        (
            egui::vec2(-3000.0, -150.0),
            (76.0, 0.0),
            "past the left edge",
        ),
        (
            egui::vec2(3000.0, -150.0),
            (1828.8, 0.0),
            "past the right edge",
        ),
        (egui::vec2(-200.0, 300.0), (1581.0, 0.0), "under the floor"),
    ] {
        let mut live = Live::new();
        let away = take(&mut live) + pull;
        live.unveil();
        live.frame(2.0, vec![egui::Event::PointerMoved(away)], Vec::new());
        live.frame(2.1, press(Primary, away, false), Vec::new());
        let motion = live.stage.game.as_ref().unwrap().motion;
        assert!(close(motion.to, landing), "{name}: {motion:?}");
        assert_eq!(motion.fall, pull.y < 0.0, "{name}");
    }

    for (pull, name) in [(-250.0, "above a raised floor"), (0.0, "under it")] {
        let mut live = Live::new();
        live.stage.areas.push(Area {
            name: "DP-2".into(),
            left: 1920.0,
            height: 900.0,
            primary: false,
            ..live.stage.areas[0].clone()
        });
        let away = take(&mut live) + egui::vec2(400.0, pull);
        live.unveil();
        live.frame(2.0, vec![egui::Event::PointerMoved(away)], Vec::new());
        live.frame(2.1, press(Primary, away, false), Vec::new());
        let motion = live.stage.game.as_ref().unwrap().motion;
        assert!(close(motion.to, (2181.0, 180.0)), "{name}: {motion:?}");
        live.notes();
        live.frame(3.0, Vec::new(), Vec::new());
        let told = live.told(&["carry: "]);
        assert_eq!(told, ["carry: landed, screen DP-2"], "{name}");
    }
}

fn a_carry(live: &mut Live, strip: (f32, f32), lines: [&str; 2]) {
    let hand = take(live);
    let start = held_at(live);
    let size = live.stage.veil.as_ref().map(|veil| veil.size);
    assert_eq!(size, Some(strip), "the window becomes the strip");
    let early = egui::Event::PointerMoved(egui::pos2(30.0, 30.0));
    live.frame(1.4, vec![early], Vec::new());
    assert!(live.stage.veil.is_some(), "moved while the window changes");
    assert_eq!(held_at(live), start, "moved while the window changes");
    live.unveil();
    assert_eq!(held_at(live), start, "the hand has not moved since");
    assert!(!live.stage.over, "a carried cat has no pointer over it");

    let away = hand + egui::vec2(-200.0, -150.0) - live.corner().to_vec2();
    live.stage.dirty = false;
    live.frame(2.0, vec![egui::Event::PointerMoved(away)], Vec::new());
    let moved = held_at(live);
    let wanted = (start.0 - 200.0, start.1 + 150.0);
    assert!(
        close(moved, wanted),
        "the hand moved: {moved:?}, {wanted:?}"
    );
    assert!(live.stage.dirty, "a carried cat is drawn again");
    assert_eq!(live.cursor, egui::CursorIcon::Grabbing, "carried");
    live.notes();
    live.answers();

    live.frame(2.1, press(Primary, away, false), Vec::new());
    let game = live.stage.game.as_ref().unwrap();
    let falls = game.carried.is_none() && game.falling && !game.over;
    assert!(falls && game.motion.fall, "let go in the air");
    let lands = game.motion.to;
    assert!(close(lands, (moved.0, 0.0)), "let go in the air: {lands:?}");
    let seconds = game.motion.seconds;
    let told = live.told(&["carry: "]);
    assert_eq!(told, lines, "let go in the air");

    live.frame(2.2, Vec::new(), Vec::new());
    let game = live.stage.game.as_ref().unwrap();
    assert!(game.falling && !game.over, "halfway down");
    assert!(live.answers().is_empty(), "the brain waits for the ground");

    live.frame(2.15 + seconds, Vec::new(), Vec::new());
    let game = live.stage.game.as_ref().unwrap();
    assert!(!game.falling && game.over, "on the ground");
    let told = live.told(&["carry: "]);
    assert_eq!(told, ["carry: landed, screen DP-1"], "on the ground");
    assert_eq!(live.stage.home, Some(live.home_at(moved.0)), "landed");
    assert_eq!(live.saved_home(), live.stage.home, "landed, saved");
    let answers = live.answers();
    assert_eq!(answers, ["stop dangle", "pose crouch"], "on the ground");
    let size = live.stage.look.window(&live.stage.model);
    let veil = live.stage.veil.as_ref().map(|veil| veil.size);
    assert_eq!(veil, Some((size.x, size.y)), "the window shrinks back");
    live.later(0.1);
    let quiet = live.stage.game.is_none() && !live.stage.menu;
    assert!(quiet, "landed, one frame later");
}

#[test]
fn a_carried_cat_follows_the_hand_then_falls_and_lands() {
    let mut live = Live::new();
    let lines = [
        "carry: button Primary released at 1550,810 (veil false, button held false)",
        "carry: dropped at (1581, 150), falling for 0.35 s",
    ];
    a_carry(&mut live, (1920.0, 1080.0), lines);
}

#[test]
fn a_dock_and_a_bar_do_not_move_a_carried_cat() {
    let mut live = Live::new();
    live.dock();
    let lines = [
        "carry: button Primary released at 1500,778 (veil false, button held false)",
        "carry: dropped at (1532, 150), falling for 0.35 s",
    ];
    a_carry(&mut live, (1871.0, 1048.0), lines);
}

#[test]
fn a_cat_put_back_where_it_was_keeps_its_place() {
    let mut live = Live::new();
    let hand = take(&mut live);
    live.unveil();
    live.notes();
    live.answers();
    live.frame(2.0, press(Primary, hand, false), Vec::new());
    live.frame(2.1, Vec::new(), Vec::new());
    let told = live.told(&["carry: landed", "carry: dropped"]);
    let lines = [
        "carry: dropped at (1781, 0), falling for 0.00 s",
        "carry: landed",
    ];
    let name = "taken and put back";
    assert_eq!(told, lines, "{name}");
    assert_eq!(live.stage.home, None, "{name}");
    assert_eq!(live.saved_home(), None, "{name}, saved");
    assert_eq!(live.answers(), ["stop dangle", "pose crouch"], "{name}");
    live.later(0.1);
    let quiet = live.stage.game.is_none() && !live.stage.menu;
    assert!(quiet, "{name}, one frame later");
}

#[test]
fn a_cat_let_go_while_the_window_changes_lands_where_it_was() {
    let mut live = Live::new();
    take(&mut live);
    let start = held_at(&live);
    live.notes();
    live.answers();
    live.frame(
        1.4,
        press(Primary, egui::pos2(30.0, 30.0), false),
        Vec::new(),
    );
    assert!(live.stage.veil.is_some(), "under its veil");
    assert_eq!(held_at(&live), start, "under its veil");
    live.unveil();
    live.later(0.1);
    let told = live.told(&["carry: "]);
    let lines = [
        "carry: button Primary released at 30,30 (veil true, button held false)",
        "carry: dropped at (1781, 0), falling for 0.00 s",
        "carry: landed",
    ];
    assert_eq!(told, lines, "let go under the veil");
    assert_eq!(live.answers(), ["stop dangle", "pose crouch"]);
    assert_eq!((&live.stage.home, live.saved_home()), (&None, None));
    let quiet = live.stage.game.is_none() && !live.stage.menu;
    assert!(quiet, "the cat is back on its feet");
}
