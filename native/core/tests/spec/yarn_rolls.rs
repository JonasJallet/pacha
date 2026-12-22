use super::yarn::{flat, stepped};
use pacha_core::yarn::{Floor, Ground, Point, Push, roll};

const STILL: [f64; 3] = [0.0, 1.0, 0.0];
const LIFTED: [f64; 3] = [0.0, 1.0, 10.0];
const RIGHT: [f64; 3] = [2.0, 1.0, 0.0];
const LEFT: [f64; 3] = [2.0, -1.0, 0.0];

pub(super) fn floors(steps: &[[f64; 3]]) -> Vec<Floor> {
    steps
        .iter()
        .map(|&[left, right, ground]| Floor {
            left,
            right,
            ground,
            top: 1000.0,
        })
        .collect()
}

fn over(steps: &[[f64; 3]]) -> Ground {
    Ground {
        floors: floors(steps),
        ..flat()
    }
}

fn down(ground: f64) -> Ground {
    over(&[[0.0, 1000.0, ground], [1000.0, 2000.0, 0.0]])
}

fn rolled(from: [f64; 2], push: [f64; 3], ground: &Ground) -> Vec<[f64; 3]> {
    let [x, y] = from;
    let [distance, direction, lift] = push;
    let push = Push {
        distance,
        direction,
        lift,
    };
    roll(Point { x, y }, push, ground).path
}

#[test]
fn a_ball_with_an_unreadable_place_starts_on_the_left_or_on_the_floor() {
    assert_eq!(
        rolled([f64::INFINITY, 0.0], STILL, &flat()),
        [[0.0, 15.0, 0.0]]
    );
    assert_eq!(
        rolled([500.0, f64::NAN], RIGHT, &flat()),
        [[0.0, 500.0, 0.0], [40.0, 501.7, 0.0], [67.0, 502.0, 0.0]]
    );
}

#[test]
fn a_ball_put_down_lies_on_the_floor_under_it() {
    let short = over(&[[0.0, 1000.0, 0.0], [1000.0, 1850.0, 48.0]]);
    for (x, ground, y) in [
        (500.0, over(&[]), 0.0),
        (500.0, over(&[[0.0, 2000.0, 48.04]]), 48.04),
        (1000.0, stepped(), 48.0),
        (1500.0, stepped(), 48.0),
        (1900.0, short, 48.0),
    ] {
        assert_eq!(
            rolled([x, 0.0], STILL, &ground),
            [[0.0, x, y]],
            "{x} on {y}"
        );
    }
}

#[test]
fn the_start_of_a_roll_is_written_in_tenths() {
    assert_eq!(
        rolled([500.26, 0.26], STILL, &flat()),
        [[0.0, 500.3, 0.3], [16.0, 500.3, 0.0]]
    );
    assert_eq!(
        rolled([500.0, 48.04], RIGHT, &over(&[[0.0, 2000.0, 48.04]])),
        [
            [0.0, 500.0, 48.0],
            [40.0, 501.7, 48.04],
            [67.0, 502.0, 48.04]
        ]
    );
}

#[test]
fn a_push_with_no_side_goes_right_and_a_downward_lift_counts_for_nothing() {
    assert_eq!(
        rolled([500.0, 0.0], [2.0, 0.0, 0.0], &flat()),
        [[0.0, 500.0, 0.0], [40.0, 501.7, 0.0], [67.0, 502.0, 0.0]]
    );
    assert_eq!(
        rolled([500.0, 2.0], [0.0, 1.0, -100.0], &flat()),
        [[0.0, 500.0, 2.0], [40.0, 500.0, 0.0], [64.0, 500.0, 0.0]]
    );
}

#[test]
fn it_rolls_over_a_step_of_half_a_pixel_and_bounces_off_a_higher_one() {
    let step = |ground: f64| over(&[[0.0, 1000.0, 0.0], [1000.0, 2000.0, ground]]);
    assert_eq!(
        rolled([984.9, 0.0], RIGHT, &step(0.5)),
        [[0.0, 984.9, 0.0], [40.0, 986.6, 0.0], [67.0, 986.9, 0.0]]
    );
    assert_eq!(
        rolled([984.9, 0.0], RIGHT, &step(0.8)),
        [[0.0, 984.9, 0.0], [35.0, 984.4, 0.0]]
    );
    assert_eq!(
        rolled([1015.1, 0.0], LEFT, &down(0.5)),
        [[0.0, 1015.1, 0.0], [40.0, 1013.4, 0.0], [67.0, 1013.1, 0.0]]
    );
    assert_eq!(
        rolled([1015.1, 0.0], LEFT, &down(0.8)),
        [[0.0, 1015.1, 0.0], [35.0, 1015.6, 0.0]]
    );
}

#[test]
fn touching_a_step_or_a_side_is_not_yet_a_bounce() {
    for (x, push, ground, first, last) in [
        (984.767_2, RIGHT, stepped(), 984.8, 984.4),
        (1_015.232_8, LEFT, down(48.0), 1015.2, 1015.6),
        (1_984.767_2, RIGHT, flat(), 1984.8, 1984.4),
        (15.232_8, LEFT, flat(), 15.2, 15.6),
    ] {
        assert_eq!(
            rolled([x, 0.0], push, &ground),
            [[0.0, first, 0.0], [37.0, last, 0.0]],
            "from {x}"
        );
    }
}

#[test]
fn a_ball_whose_middle_is_right_above_the_step_goes_on_over_it() {
    assert_eq!(
        rolled([999.767_2, 47.0], RIGHT, &stepped()),
        [
            [0.0, 999.8, 47.0],
            [40.0, 1001.4, 48.0],
            [67.0, 1001.8, 48.0]
        ]
    );
    assert_eq!(
        rolled([1_000.232_8, 47.0], LEFT, &down(48.0)),
        [
            [0.0, 1000.2, 47.0],
            [40.0, 998.6, 48.0],
            [67.0, 998.2, 48.0]
        ]
    );
}

#[test]
fn next_to_a_step_the_tenth_stays_on_the_floor_of_the_ball() {
    let past = over(&[[0.0, 1000.02, 48.0], [1000.02, 2000.0, 0.0]]);
    let left = Ground {
        left: 0.05,
        ..over(&[[0.0, 15.08, 0.0], [15.08, 2000.0, 48.0]])
    };
    let right = Ground {
        right: 1999.95,
        ..over(&[[0.0, 1984.92, 48.0], [1984.92, 2000.0, 0.0]])
    };
    for (x, ground, first, last) in [
        (999.97, stepped(), 1000.0, 999.9),
        (1000.04, past, 1000.0, 1000.1),
        (15.07, left, 15.1, 15.05),
        (1984.93, right, 1984.9, 1984.95),
    ] {
        assert_eq!(
            rolled([x, 0.0], LIFTED, &ground),
            [[0.0, first, 0.0], [8.0, last, 0.0]],
            "from {x}"
        );
    }
}

#[test]
fn a_ball_that_lands_slowly_does_not_bounce() {
    assert_eq!(
        rolled([500.0, 0.6], STILL, &flat()),
        [[0.0, 500.0, 0.6], [24.0, 500.0, 0.0]]
    );
    assert_eq!(
        rolled([500.0, 0.98], STILL, &flat()),
        [[0.0, 500.0, 1.0], [40.0, 500.0, 0.1], [48.0, 500.0, 0.0]]
    );
    assert_eq!(
        rolled([1030.0, 49.28], STILL, &stepped()),
        [
            [0.0, 1030.0, 49.3],
            [40.0, 1030.0, 48.1],
            [52.0, 1030.0, 48.0]
        ]
    );
}

#[test]
fn a_ball_that_has_landed_starts_its_next_fall_from_rest() {
    let path = rolled([900.0, 48.0], [150.0, 1.0, 100.0], &down(48.0));
    assert_eq!(path.len(), 16);
    assert_eq!(
        path[7..12],
        [
            [280.0, 1010.2, 46.7],
            [320.0, 1020.2, 41.5],
            [360.0, 1028.7, 32.3],
            [400.0, 1035.8, 19.1],
            [440.0, 1041.5, 1.9]
        ]
    );
}

#[test]
fn a_tiny_push_stops_within_one_tick() {
    assert_eq!(
        rolled([500.0, 0.0], [0.25, 1.0, 30.0], &flat()),
        [[0.0, 500.0, 0.0], [24.0, 500.3, 0.0]]
    );
    let small = Ground {
        scale: 0.05,
        ..flat()
    };
    assert_eq!(
        rolled([1.549_879_772, 0.0], [0.000_120_228, 1.0, 0.0], &small),
        [[0.0, 1.5, 0.0], [1.0, 1.5, 0.0]]
    );
}

#[test]
fn a_ball_wider_than_its_place_stays_where_it_is() {
    let narrow = Ground {
        right: 8.0,
        ..over(&[[0.0, 10.0, 0.0], [10.0, 30.0, 48.0]])
    };
    assert_eq!(
        rolled([15.0, 0.0], RIGHT, &narrow),
        [[0.0, 15.0, 48.0], [16.0, 15.0, 48.0]]
    );
}

#[test]
fn a_ball_thrown_very_high_is_followed_for_twenty_seconds() {
    let path = rolled([500.0, 0.0], [0.0, 1.0, 26_000.0], &flat());
    assert_eq!(
        path.iter().map(|&[ms, _, _]| ms).collect::<Vec<_>>(),
        (0..=500)
            .map(|point| f64::from(point) * 40.0)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        path[499..],
        [[19_960.0, 500.0, 20_958.0], [20_000.0, 500.0, 0.0]]
    );
}
