use eframe::egui;
use eframe::egui::PointerButton::Primary;

use super::live::Live;
use super::press;
use crate::floor::Area;
use crate::stage::games::UNDER_THE_SCREENS;
use crate::stage::motion::{
    HANGS, HEADROOM, Motion, Rise, SCRUFF, TILT_DOWN, TILT_UP, UPRIGHT, WALL, fall, tilt_toward,
};
use crate::stage::window::ASIDE;

#[test]
fn a_turn_at_the_wall_lasts_as_long_as_the_body_takes() {
    let up = tilt_toward(None, None, Some(true), 1.0).expect("a turn");
    assert!(up.right, "the right wall");
    assert!(!up.done(1.0) && up.done(1.0 + TILT_UP), "{up:?}");
    let down = tilt_toward(Some(&up), Some(true), None, 1.1).expect("a turn back");
    assert!(down.right, "it leaves the wall it was at");
    assert!(!down.done(1.1) && down.done(1.1 + TILT_DOWN), "{down:?}");
    const { assert!(TILT_DOWN < 0.5) };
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

fn risen(upright: f32) -> Rise {
    Rise { upright, lift: 0.0 }
}

#[test]
fn the_feet_reach_the_wall_as_the_body_rises() {
    let live = Live::new();
    let scale = 0.5;
    for (right, wall) in [(false, WALL * scale), (true, 1920.0 - WALL * scale)] {
        let mut game = live.laser((900.0, 40.0));
        assert_eq!(
            game.feet(1.0, scale, risen(0.2)),
            (900.0, 40.0),
            "away from it"
        );
        game.wall = Some(right);
        assert_eq!(
            game.feet(1.0, scale, risen(0.0)),
            (900.0, 40.0),
            "on its feet"
        );
        let halfway = (f32::midpoint(900.0, wall), 40.0 + UPRIGHT * scale / 2.0);
        assert_eq!(game.feet(1.0, scale, risen(0.5)), halfway, "halfway up");
        let against = (wall, 40.0 + UPRIGHT * scale);
        assert_eq!(game.feet(1.0, scale, risen(1.0)), against, "against it");
        let leaps = Rise {
            upright: 0.5,
            lift: UPRIGHT,
        };
        let (_, y) = game.feet(1.0, scale, leaps);
        assert_eq!(y, 40.0, "a leap already lifts it");
        game.wall = None;
        game.tilt = tilt_toward(None, Some(right), None, 2.0);
        assert_eq!(
            game.feet(2.1, scale, risen(0.5)),
            halfway,
            "on its way back"
        );
        let after = 2.0 + TILT_DOWN;
        assert_eq!(game.feet(after, scale, risen(0.2)), (900.0, 40.0), "gone");
    }
}

#[test]
fn a_tall_cat_keeps_its_head_on_the_screen_at_the_wall() {
    let live = Live::new();
    let mut game = live.laser((900.0, 256.0));
    game.wall = Some(true);
    let (_, y) = game.feet(1.0, 2.0, risen(1.0));
    let highest = 1080.0 - HEADROOM * 2.0;
    assert_eq!(y, highest, "stopped by the top of the screen");
    let mut game = live.laser((900.0, 600.0));
    game.wall = Some(true);
    let (_, y) = game.feet(1.0, 2.0, risen(1.0));
    assert_eq!(y, 600.0, "never lower than where it climbs");
}

#[test]
fn a_fall_speeds_up() {
    let drop = fall((100.0, 500.0), (100.0, 100.0), 2.0);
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
    let drop = fall((2500.0, 50.0), (2500.0, 120.0), 0.0);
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

pub(super) fn settled(live: &mut Live) -> (f32, f32) {
    for _ in 0..30 {
        live.later(0.01);
    }
    held_at(live)
}

fn held_at(live: &Live) -> (f32, f32) {
    live.stage.game.as_ref().unwrap().motion.to
}

fn close(found: (f32, f32), wanted: (f32, f32)) -> bool {
    (found.0 - wanted.0).abs() < 0.6 && (found.1 - wanted.1).abs() < 0.6
}

#[test]
fn the_edges_and_the_floors_hold_a_dropped_cat() {
    for (pull, edge, name) in [
        (
            egui::vec2(-3000.0, -150.0),
            Some(82.3),
            "past the left edge",
        ),
        (
            egui::vec2(3000.0, -150.0),
            Some(1837.7),
            "past the right edge",
        ),
        (egui::vec2(-200.0, 300.0), None, "under the floor"),
    ] {
        let mut live = Live::new();
        let hand = take(&mut live);
        let away = hand + pull;
        let landing = (edge.unwrap_or(away.x), 0.0);
        live.unveil();
        live.frame(2.0, vec![egui::Event::PointerMoved(away)], Vec::new());
        live.frame(2.1, press(Primary, away, false), Vec::new());
        let motion = live.stage.game.as_ref().unwrap().motion;
        assert!(close(motion.to, landing), "{name}: {motion:?}");
        let low = HANGS * live.stage.look.scale();
        let fell = motion.from.1 - motion.to.1;
        assert_eq!(fell > low + 1.0, pull.y < 0.0, "{name}: {motion:?}");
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
        assert!(close(motion.to, (away.x, 180.0)), "{name}: {motion:?}");
        live.notes();
        live.frame(3.0, Vec::new(), Vec::new());
        let told = live.told(&["carry: "]);
        assert_eq!(told, ["carry: landed, screen DP-2"], "{name}");
    }
}

fn a_carry(live: &mut Live, strip: (f32, f32)) {
    let hand = take(live);
    let size = live.stage.veil.as_ref().map(|veil| veil.size);
    let window = (strip.0, strip.1 + UNDER_THE_SCREENS);
    assert_eq!(size, Some(window), "the window covers the strip");
    let early = egui::Event::PointerMoved(egui::pos2(30.0, 30.0));
    live.frame(1.4, vec![early], Vec::new());
    assert!(live.stage.veil.is_some(), "moved while the window changes");
    live.unveil();
    let start = settled(live);
    let scale = live.stage.look.scale();
    let x = hand.x - live.stage.areas[0].left;
    let held = close(start, (x, HANGS * scale));
    assert!(held, "the hand is still, no paw under the floor: {start:?}");
    assert!(!live.stage.over, "a carried cat has no pointer over it");

    let away = hand + egui::vec2(-200.0, -150.0) - live.corner().to_vec2();
    live.stage.dirty = false;
    live.frame(2.0, vec![egui::Event::PointerMoved(away)], Vec::new());
    let moved = held_at(live);
    let wanted = (x - 200.0, 1080.0 - hand.y + 150.0 - SCRUFF * scale);
    assert!(
        close(moved, wanted),
        "held by the scruff: {moved:?}, {wanted:?}"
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
    let lines = [
        format!(
            "carry: button Primary released at {:.0},{:.0} (veil false, button held false)",
            away.x, away.y
        ),
        format!(
            "carry: dropped at ({:.0}, {:.0}), falling for {seconds:.2} s",
            moved.0, moved.1
        ),
    ];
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
    assert_eq!(answers, ["pose crouch"], "on the ground");
    let size = live.stage.look.window();
    let veil = live.stage.veil.as_ref().map(|veil| veil.size);
    assert_eq!(veil, Some((size.x, size.y)), "the window shrinks back");
    live.later(0.1);
    let quiet = live.stage.game.is_none() && !live.stage.menu;
    assert!(quiet, "landed, one frame later");
}

#[test]
fn a_carried_cat_follows_the_hand_then_falls_and_lands() {
    let mut live = Live::new();
    a_carry(&mut live, (1920.0, 1080.0));
}

#[test]
fn a_dock_and_a_bar_do_not_move_a_carried_cat() {
    let mut live = Live::new();
    live.dock();
    a_carry(&mut live, (1871.0, 1048.0));
}

fn is_back_in_its_place(live: &mut Live, name: &str) {
    assert_eq!(live.stage.home, None, "{name}: its home stays");
    assert_eq!(live.saved_home(), None, "{name}: its home stays");
    assert_eq!(live.answers(), ["pose crouch"], "{name}");
    live.later(0.1);
    let quiet = live.stage.game.is_none() && !live.stage.menu;
    assert!(quiet, "{name}, one frame later");
}

#[test]
fn a_cat_taken_and_put_back_finds_its_place_again() {
    for pull in [0.0, -3.0] {
        let mut live = Live::new();
        let hand = take(&mut live);
        live.unveil();
        let near = hand + egui::vec2(pull, 0.0);
        live.frame(1.6, vec![egui::Event::PointerMoved(near)], Vec::new());
        let (x, y) = settled(&mut live);
        let name = format!("put back {pull} dots away");
        assert!((x - near.x).abs() < 0.6, "{name}: {x} under {near:?}");
        let origin = live.stage.game.as_ref().unwrap().origin;
        assert!((x - origin).abs() > 5.0, "{name}: taken beside its middle");
        live.notes();
        live.answers();
        live.frame(2.0, press(Primary, near, false), Vec::new());
        let lands = live.stage.game.as_ref().unwrap().motion.to;
        assert!(close(lands, (origin, 0.0)), "{name}: {lands:?}");
        live.frame(2.3, Vec::new(), Vec::new());
        let told = live.told(&["carry: landed", "carry: dropped"]);
        let lines = [
            format!("carry: dropped at ({x:.0}, {y:.0}), falling for 0.13 s"),
            "carry: landed".into(),
        ];
        assert_eq!(told, lines, "{name}");
        is_back_in_its_place(&mut live, &name);
    }
}

#[test]
fn a_cat_let_go_while_the_window_changes_lands_at_once() {
    let mut live = Live::new();
    take(&mut live);
    live.notes();
    live.answers();
    let far = press(Primary, egui::pos2(30.0, 30.0), false);
    live.frame(1.4, far, Vec::new());
    assert!(live.stage.veil.is_some(), "under its veil");
    let x = live.stage.game.as_ref().unwrap().motion.from.0;
    live.unveil();
    live.later(0.1);
    let told = live.told(&["carry: "]);
    assert_eq!(told.len(), 3, "let go under the veil: {told:?}");
    let released = "carry: button Primary released at 30,30 (veil true, button held false)";
    assert_eq!(told[0], released);
    let dropped = format!("carry: dropped at ({x:.0}, ");
    assert!(told[1].starts_with(&dropped), "{told:?}");
    assert_eq!(told[2], "carry: landed");
    is_back_in_its_place(&mut live, "let go under the veil");
}

#[test]
fn a_cat_taken_from_its_yarn_and_put_back_stays_where_it_played() {
    let mut live = Live::new();
    let here = live.home_at(700.0);
    live.spin((1761.0, 0.0));
    live.stage.yarn.as_mut().unwrap().motion = Motion::still((700.0, 0.0));
    let scale = live.stage.look.scale();
    let corner = egui::pos2(700.0 - ASIDE * scale, 1080.0 - live.stage.look.window().y);
    let ctx = live.ctx.clone();
    live.stage.anchor = Some(egui::Rect::from_min_size(corner, live.stage.look.window()));
    live.stage
        .start_carry(&ctx, corner + egui::vec2(100.0, 100.0));
    assert!(live.stage.yarn.is_none(), "the game is over");
    assert_eq!(live.stage.home, Some(here), "its home is where it was");
    let origin = live.stage.game.as_ref().unwrap().origin;
    assert!((origin - 700.0).abs() < 1.0, "taken there: {origin}");
}
