use eframe::egui;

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
