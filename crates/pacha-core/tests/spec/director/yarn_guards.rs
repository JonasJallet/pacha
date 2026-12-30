use super::attitude_paths::{play, pose, stop};
use super::shapes::floor;
use super::yarn_game::{base, flat, started, stepped};
use super::yarn_paths::{
    after, at_wakeup, ball_of, bout, face, landed, leapt, moved, seated, start_of_ball, stopped,
    told, wake,
};
use super::yarn_rules::left_steps;
use super::{T0, calm, drain, of};
use crate::yarn_rolls::floors;
use pacha_core::director::{Attitude, DirectorSettings, Field, YarnPoints};
use serde_json::Value;

fn soon() -> DirectorSettings {
    DirectorSettings {
        yarn_awake_ms: 300.0,
        ..base()
    }
}

fn at(x: f64) -> Field {
    Field { x, ..flat() }
}

fn over(x: f64, steps: &[[f64; 3]]) -> Field {
    Field {
        floors: floors(steps),
        ..at(x)
    }
}

fn step(x: f64, ground: f64) -> Field {
    over(x, &[[0.0, 1000.0, 0.0], [1000.0, 2000.0, ground]])
}

fn pinned() -> Field {
    Field {
        min: 15.0,
        max: 15.0,
        right: Some(30.0),
        ..at(15.0)
    }
}

fn served(field: &Field, seed: u32) -> Vec<[f64; 3]> {
    ball_of(&drain(&mut started(base(), field, seed)))
}

#[test]
fn with_just_enough_room_on_a_side_the_ball_is_still_served_there() {
    for (x, seed, ball) in [
        (165.0, 7, [[0.0, 115.0, 0.0], [40.0, 93.9, 0.0]]),
        (164.0, 7, [[0.0, 214.0, 0.0], [40.0, 235.1, 0.0]]),
        (100.0, 7, [[0.0, 150.0, 0.0], [40.0, 171.1, 0.0]]),
        (1835.0, 1, [[0.0, 1885.0, 0.0], [40.0, 1905.1, 0.0]]),
        (1836.0, 1, [[0.0, 1786.0, 0.0], [40.0, 1765.9, 0.0]]),
        (1880.0, 1, [[0.0, 1830.0, 0.0], [40.0, 1809.9, 0.0]]),
    ] {
        assert_eq!(served(&at(x), seed)[..2], ball, "from {x}");
    }
}

#[test]
fn near_a_wall_a_swat_or_a_pounce_sends_the_ball_back_into_the_room() {
    for (x, seed, hit_at, ball) in [
        (
            170.0,
            79,
            2_252.727_294_921_875,
            [[0.0, 89.8, 0.0], [40.0, 122.2, 0.0]],
        ),
        (
            1830.0,
            37,
            3_322.727_294_921_875,
            [[0.0, 1910.0, 0.0], [40.0, 1886.8, 0.0]],
        ),
    ] {
        assert_eq!(
            start_of_ball(&at_wakeup(base(), &at(x), seed, hit_at), 2),
            ball,
            "from {x}"
        );
    }
}

#[test]
fn without_usable_sides_the_ball_bounces_at_the_bounds_of_the_cat() {
    let open = (Some(f64::NEG_INFINITY), Some(f64::INFINITY));
    for (sides, on_the_left, on_the_right) in [
        (
            (Some(0.0), Some(2000.0)),
            [606.0, 84.5, 0.0],
            [579.0, 1900.7, 0.0],
        ),
        ((None, None), [477.0, 122.9, 0.0], [439.0, 1855.5, 0.0]),
        (
            (Some(300.0), Some(1500.0)),
            [477.0, 122.9, 0.0],
            [439.0, 1855.5, 0.0],
        ),
        (open, [477.0, 122.9, 0.0], [439.0, 1855.5, 0.0]),
    ] {
        let (left, right) = sides;
        for (x, seed, last) in [(300.0, 7, on_the_left), (1700.0, 1, on_the_right)] {
            let field = Field {
                left,
                right,
                ..at(x)
            };
            assert_eq!(served(&field, seed).last(), Some(&last), "{x} in {sides:?}");
        }
    }
}

#[test]
fn a_cat_out_of_its_bounds_is_served_at_the_nearest_one() {
    assert_eq!(served(&at(-50.0), 1).first(), Some(&[0.0, 150.0, 0.0]));
    assert_eq!(served(&at(3000.0), 7).first(), Some(&[0.0, 1830.0, 0.0]));
}

#[test]
fn a_ball_wider_than_its_place_is_pushed_on_the_side_it_was_served() {
    let place = Field {
        min: 100.0,
        max: 110.0,
        left: Some(100.0),
        right: Some(110.0),
        scale: 6.0,
        ..over(100.0, &[[0.0, 280.0, 0.0], [280.0, 900.0, 48.0]])
    };
    assert_eq!(served(&place, 1), [[0.0, 280.0, 48.0], [32.0, 280.0, 48.0]]);
}

#[test]
fn an_unusable_field_starts_no_game_but_a_single_point_does() {
    let bounds = |min: f64, max: f64| Field { min, max, ..flat() };
    let scaled = |scale: f64| Field { scale, ..flat() };
    for field in [
        bounds(f64::NEG_INFINITY, 1880.0),
        bounds(100.0, f64::INFINITY),
        bounds(1880.0, 100.0),
        scaled(f64::INFINITY),
        scaled(0.0),
    ] {
        let mut director = started(base(), &field, 1);
        assert_eq!(drain(&mut director), Vec::<Value>::new(), "{field:?}");
        assert!(!director.yarning());
        assert_eq!(director.next_deadline(), None);
        assert_eq!(director.attitude(), Some(Attitude::Watch));
    }
    assert_eq!(
        served(&bounds(700.0, 700.0), 1).first(),
        Some(&[0.0, 750.0, 0.0])
    );
}

#[test]
fn one_endless_floor_puts_the_whole_game_on_the_ground() {
    let low = |left: f64, right: f64| floor(left, right, 20.0, 600.0);
    let high = |right: f64, ground: f64, top: f64| floor(1000.0, right, ground, top);
    let endless = f64::INFINITY;
    for (x, floors, ball) in [
        (
            900.0,
            vec![low(-endless, 1000.0), high(2000.0, 48.0, 648.0)],
            950.0,
        ),
        (
            1100.0,
            vec![low(0.0, 1000.0), high(endless, 48.0, 648.0)],
            1150.0,
        ),
        (
            900.0,
            vec![low(0.0, 1000.0), high(2000.0, -endless, 600.0)],
            950.0,
        ),
        (
            900.0,
            vec![low(0.0, 1000.0), high(2000.0, 48.0, endless)],
            950.0,
        ),
    ] {
        let field = Field { floors, ..at(x) };
        assert_eq!(
            served(&field, 1).first(),
            Some(&[0.0, ball, 0.0]),
            "{field:?}"
        );
    }
}

#[test]
fn a_floor_right_under_the_ceiling_is_still_a_floor() {
    let field = Field {
        floors: vec![
            floor(0.0, 1000.0, 0.0, 600.0),
            floor(1000.0, 2000.0, 48.0, 48.0),
        ],
        ..at(900.0)
    };
    assert_eq!(served(&field, 1).last(), Some(&[325.0, 956.0, 0.0]));
}

#[test]
fn a_ball_right_under_the_cat_is_on_its_right() {
    assert_eq!(
        at_wakeup(base(), &pinned(), 1, 1300.0),
        [face(true), pose("crouch", true)]
    );
    assert_eq!(
        at_wakeup(soon(), &pinned(), 1, 1300.0).first(),
        Some(&face(true))
    );
}

#[test]
fn a_game_over_at_the_first_wakeup_waits_for_the_ball_and_naps() {
    let mut director = after(soon(), &flat(), 1, 1299.0);
    assert_eq!(wake(&mut director), (1300.0, Vec::new()));
    assert_eq!(director.next_deadline(), Some(T0 + 1579.0));
}

#[test]
fn it_walks_two_pixels_but_not_one() {
    let low_step = step(900.0, 3.0);
    let steps = left_steps();
    let longer = || DirectorSettings {
        yarn_awake_ms: 3000.0,
        ..base()
    };
    for (settings, field, seed, at, run) in [
        (base(), &low_step, 50, 1300.0, Some(moved(898, 0, 0.018))),
        (base(), &low_step, 166, 1300.0, Some(moved(902, 0, 0.018))),
        (longer(), &flat(), 1076, 4280.0, Some(moved(102, 0, 0.018))),
        (longer(), &steps, 29, 4876.0, Some(moved(-684, 0, 0.018))),
        (longer(), &flat(), 130, 4280.0, None),
    ] {
        let commands = at_wakeup(settings, field, seed, at);
        assert_eq!(
            of(&commands, "move").first().copied(),
            run.as_ref(),
            "seed {seed}"
        );
    }
}

#[test]
fn up_to_three_hundred_and_twenty_units_away_it_walks() {
    for (x, seed, target) in [(900.0, 3, 1060), (900.0, 316, 740)] {
        assert_eq!(
            at_wakeup(base(), &step(x, 0.3), seed, 1300.0)[1..],
            [play("walk", true), moved(target, 0, 1.455)],
            "seed {seed}"
        );
    }
}

#[test]
fn it_never_runs_leaps_or_naps_past_its_bounds() {
    let walk = |right: bool, x: i32, seconds: f64| {
        vec![face(right), play("walk", true), moved(x, 0, seconds)]
    };
    let leap = |x: i32| vec![leapt(x, 0, 0.5, 30)];
    for (settings, x, seed, at_time, commands) in [
        (base(), 165.0, 7, 1300.0, walk(false, 100, 0.591)),
        (base(), 1835.0, 1, 1300.0, walk(true, 1880, 0.409)),
        (base(), 165.0, 32, 2_877.272_705_078_125, leap(100)),
        (base(), 1835.0, 326, 2782.0, leap(1880)),
        (soon(), 165.0, 343, 1411.0, walk(false, 100, 0.591)),
        (soon(), 1835.0, 1, 1411.0, walk(true, 1880, 0.409)),
    ] {
        assert_eq!(
            at_wakeup(settings, &at(x), seed, at_time),
            commands,
            "{x}, seed {seed}"
        );
    }
}

#[test]
fn it_walks_to_a_nap_far_on_its_right_and_turns_left_to_lie_down() {
    assert_eq!(
        at_wakeup(soon(), &flat(), 529, 1620.0),
        [face(true), play("walk", true), moved(863, 0, 1.482)]
    );
    let point = Field {
        min: 700.0,
        max: 700.0,
        ..flat()
    };
    assert_eq!(
        at_wakeup(soon(), &point, 7, 1606.0),
        [face(false), pose("loaf", false)]
    );
}

#[test]
fn it_plays_on_the_spot_only_where_the_ball_fits_under_both_hands() {
    let tight = |min: f64| Field {
        min,
        left: Some(0.5),
        ..at(200.0)
    };
    let tight_right = |max: f64| Field {
        max,
        right: Some(1999.5),
        ..at(1800.0)
    };
    let wide = Field {
        min: 80.0,
        yarn_points: flat().yarn_points.map(|points| YarnPoints {
            near: [-80.0, 40.0],
            far: [-60.0, 44.0],
            ..points
        }),
        ..at(200.0)
    };
    let hole = over(1200.0, &[[0.0, 900.0, 0.0], [1100.0, 2000.0, 48.0]]);
    for (field, seed, at, gait, then) in [
        (tight(87.0), 7, 2_327.272_705_078_125, "walk", "nibble"),
        (tight(83.0), 128, 2_363.636_474_609_375, "walk", "juggle"),
        (
            tight_right(1917.0),
            185,
            2_363.636_474_609_375,
            "walk",
            "juggle",
        ),
        (
            tight_right(1913.0),
            89,
            2_327.272_705_078_125,
            "walk",
            "nibble",
        ),
        (
            tight_right(1914.0),
            89,
            2_336.363_525_390_625,
            "walk",
            "swat",
        ),
        (wide, 265, 2_254.545_410_156_25, "walk", "swat"),
        (hole, 197, 2_026.666_748_046_875, "run", "swat"),
        (step(1300.0, 48.0), 139, 2030.0, "run", "swat"),
    ] {
        let bout = bout(base(), &field, seed, at);
        let place = if then == "juggle" { "sit" } else { "crouch" };
        assert_eq!(bout.taken, [stop(gait), pose(place, true)], "seed {seed}");
        assert_eq!(bout.begins, [play(then, true)], "seed {seed}");
    }
}

#[test]
fn right_beside_an_edge_or_a_step_it_still_plays_on_the_spot() {
    let narrow = Field {
        max: 400.0,
        top: None,
        right: Some(500.0),
        floors: Vec::new(),
        ..at(250.0)
    };
    for (field, seed, at, gait, then, held) in [
        (
            narrow,
            61,
            2_654.545_410_156_25,
            Some("walk"),
            "nibble",
            469.0,
        ),
        (
            left_steps(),
            128,
            1_331.818_115_234_375,
            Some("walk"),
            "juggle",
            -764.0,
        ),
        (stepped(), 6, 8_558.216_552_734_375, None, "nibble", 983.0),
    ] {
        let bout = bout(base(), &field, seed, at);
        let place = if then == "juggle" { "sit" } else { "crouch" };
        let taken: Vec<Value> = gait
            .map(stop)
            .into_iter()
            .chain([pose(place, true)])
            .collect();
        assert_eq!(bout.taken, taken, "seed {seed}");
        assert_eq!(bout.begins, [play(then, true)], "seed {seed}");
        let settled = bout
            .ball
            .iter()
            .find(|point| (point[0] - 625.0).abs() < 1e-9);
        assert_eq!(settled.map(|point| point[1]), Some(held), "seed {seed}");
    }
}

#[test]
fn with_an_unreadable_contact_point_it_swats_instead_of_playing_on_the_spot() {
    let [near, far, belly] = [[-60.0, 40.0], [-66.0, 44.0], [-70.0, 0.0]];
    let unreadable = f64::NAN;
    for (seed, at, near, far, belly) in [
        (49, 2_303.333_251_953_125, [-60.0, unreadable], far, belly),
        (7, 1850.0, [unreadable, 40.0], far, belly),
        (7, 1850.0, [-60.0, unreadable], far, belly),
        (7, 1850.0, near, [unreadable, 44.0], belly),
        (7, 1850.0, near, [-66.0, unreadable], belly),
        (49, 2_303.333_251_953_125, near, far, [unreadable, 0.0]),
        (49, 2_303.333_251_953_125, near, far, [-70.0, unreadable]),
    ] {
        let points = YarnPoints { near, far, belly };
        let field = Field {
            yarn_points: Some(points),
            ..flat()
        };
        let bout = bout(base(), &field, seed, at);
        assert_eq!(
            bout.taken,
            [stop("run"), pose("crouch", true)],
            "{points:?}"
        );
        assert_eq!(bout.begins, [play("swat", true)], "{points:?}");
    }
}

#[test]
fn on_a_raised_floor_the_ball_is_juggled_above_it_and_falls_back_on_it() {
    let mut director = after(base(), &over(700.0, &[[0.0, 2000.0, 48.0]]), 49, 2400.0);
    let mut balls = Vec::new();
    for _ in 0..2 {
        let (_, commands) = wake(&mut director);
        balls.push(ball_of(&commands));
    }
    assert_eq!(
        balls
            .iter()
            .map(|ball| (ball.len(), ball.first(), ball.last()))
            .collect::<Vec<_>>(),
        [
            (61, Some(&[0.0, 348.7, 48.0]), Some(&[3750.0, 339.0, 88.0])),
            (6, Some(&[0.0, 339.0, 88.0]), Some(&[313.0, 339.0, 48.0])),
        ]
    );
}

#[test]
fn the_nibbled_ball_stays_on_the_floor_until_the_nibble_is_over() {
    let under = over(
        900.0,
        &[
            [0.0, 1000.0, -40.25],
            [1000.0, 1500.0, -8.5],
            [1500.0, 2000.0, -60.75],
        ],
    );
    let ball = bout(base(), &under, 7, 1850.0).ball;
    assert_eq!(ball.len(), 93);
    assert!(
        ball.iter().all(|point| (point[2] + 40.2).abs() < 1e-9),
        "{ball:?}"
    );
    assert_eq!(ball.first(), Some(&[0.0, 684.5, -40.2]));
    assert_eq!(ball.last(), Some(&[5750.0, 666.1, -40.2]));
}

#[test]
fn it_pounces_down_to_the_floor_it_lands_on() {
    let field = over(1700.0, &[[300.0, 1000.0, 0.0], [1000.0, 1850.0, 48.0]]);
    assert_eq!(
        at_wakeup(base(), &field, 9, 6_813.333_251_953_125).last(),
        Some(&leapt(976, 0, 0.5, 30))
    );
}

#[test]
fn past_the_last_floor_it_runs_at_the_height_of_that_floor() {
    let field = over(1300.0, &[[300.0, 1000.0, 0.0], [1000.0, 1200.0, 48.0]]);
    assert_eq!(
        at_wakeup(base(), &field, 1, 1300.0).last(),
        Some(&moved(1451, 48, 1.373))
    );
}

#[test]
fn it_stops_its_run_at_a_step_only_to_go_over_it() {
    let hole = over(850.0, &[[0.0, 900.0, 0.0], [1100.0, 2000.0, 48.0]]);
    let stairs = over(
        1250.0,
        &[
            [0.0, 1000.0, 0.0],
            [1000.0, 1100.0, 48.0],
            [1100.0, 2000.0, 96.0],
        ],
    );
    assert_eq!(
        at_wakeup(base(), &hole, 165, 2_133.333_251_953_125),
        [stop("run"), pose("crouch", true)]
    );
    assert_eq!(
        at_wakeup(base(), &stairs, 87, 2_922.727_294_921_875),
        [stop("walk"), pose("crouch", true)]
    );
}

#[test]
fn it_runs_over_a_step_of_four_pixels_and_stops_at_a_higher_one() {
    for (x, height, seed, run) in [
        (1100.0, 4.0, 7, moved(935, 4, 0.55)),
        (1100.0, 5.0, 7, moved(1000, 5, 0.333)),
        (980.0, 5.0, 1, moved(1000, 0, 0.182)),
        (999.0, 48.0, 1, moved(1000, 0, 0.009)),
    ] {
        assert_eq!(
            at_wakeup(base(), &step(x, height), seed, 1300.0).last(),
            Some(&run),
            "from {x}, {height} px"
        );
    }
}

#[test]
fn stopped_past_a_low_step_it_moves_to_its_floor_only_from_more_than_half_a_pixel() {
    for (x, height, seed, stopped_at, gait, leap) in [
        (980.0, 0.5, 1, 1013, "walk", None),
        (980.0, 0.6, 1, 1013, "walk", Some(leapt(1013, 1, 0.3, 0))),
        (1020.0, 0.5, 7, 930, "run", None),
        (1020.0, 0.6, 7, 930, "run", Some(leapt(930, 0, 0.3, 0))),
    ] {
        let mut director = after(base(), &step(x, height), seed, 1599.0);
        director.drain();
        let [played, face] = told(stopped_at);
        assert_eq!(
            stopped(&mut director, 1600.0),
            leap.into_iter()
                .chain([played, face, stop(gait), seated()])
                .collect::<Vec<_>>(),
            "from {x}, {height} px"
        );
    }
}

#[test]
fn it_leaps_down_to_the_floor_right_behind_the_step_however_thin() {
    let thin = over(
        1100.0,
        &[
            [0.0, 997.0, 0.0],
            [997.0, 1000.0, 20.0],
            [1000.0, 2000.0, 48.0],
        ],
    );
    assert_eq!(
        at_wakeup(base(), &thin, 7, 1_633.333_251_953_125),
        [stop("run"), leapt(985, 20, 0.35, 10)]
    );
}

#[test]
fn over_a_step_near_its_bounds_it_lands_on_the_bound() {
    let low = Field {
        min: 990.0,
        ..step(1100.0, 48.0)
    };
    let high = Field {
        max: 1010.0,
        ..step(970.0, 48.0)
    };
    assert_eq!(
        at_wakeup(base(), &low, 7, 2_209.090_820_312_5),
        [stop("walk"), leapt(990, 0, 0.35, 10)]
    );
    assert_eq!(
        at_wakeup(base(), &high, 1, 1_572.727_294_921_875),
        [stop("walk"), leapt(1010, 48, 0.45, 15)]
    );
}

#[test]
fn heights_between_two_pixels_are_rounded_with_halves_going_up() {
    assert_eq!(
        at_wakeup(base(), &step(1100.0, 0.8), 1, 1300.0).last(),
        Some(&moved(1251, 1, 1.373))
    );
    let under = over(
        1100.0,
        &[
            [0.0, 1000.0, -40.5],
            [1000.0, 1500.0, -8.5],
            [1500.0, 2000.0, -60.5],
        ],
    );
    let mut director = after(base(), &under, 7, 1299.0);
    let (_, run) = wake(&mut director);
    assert_eq!(run.last(), Some(&moved(1000, -8, 0.333)));
    let (_, leap) = wake(&mut director);
    assert_eq!(leap.last(), Some(&leapt(985, -40, 0.35, 10)));
    assert_eq!(
        stopped(&mut director, 1_636.333_251_953_125),
        landed(1000, -8)
    );
    let bigger = Field {
        scale: 0.51,
        ..step(1040.0, 48.0)
    };
    assert_eq!(
        at_wakeup(base(), &bigger, 7, 1_430.718_994_140_625),
        [stop("run"), leapt(985, 0, 0.35, 10)]
    );
}

#[test]
fn stopped_as_it_leaves_the_step_it_comes_back_down_on_it() {
    let uneven = over(
        1100.3,
        &[
            [0.0, 1000.02, 10.04],
            [1000.02, 1500.07, 48.06],
            [1500.07, 2000.0, 70.55],
        ],
    );
    let below = Field {
        x: -790.0,
        ..left_steps()
    };
    for (field, stop_at, down) in [
        (step(1000.0, 48.0), 1303.0, landed(1000, 48)),
        (uneven, 1_635.266_601_562_5, landed(1000, 10)),
        (below, 1_335.333_251_953_125, landed(-800, 0)),
    ] {
        let mut director = after(base(), &field, 7, stop_at);
        director.drain();
        assert_eq!(stopped(&mut director, stop_at), down, "{}", field.x);
    }
}

#[test]
fn stopped_by_a_clock_that_went_back_it_is_still_where_the_game_began() {
    let mut director = started(base(), &flat(), 7);
    director.drain();
    let [played, face] = told(700);
    assert_eq!(stopped(&mut director, 500.0), [played, face, seated()]);
    let mut director = started(base(), &step(999.5, 48.0), 7);
    director.drain();
    assert_eq!(stopped(&mut director, 500.0), landed(1000, 48));
}

#[test]
fn the_end_of_the_work_does_not_end_the_yarn_game() {
    let mut director = after(base(), &flat(), 1, 1149.0);
    director.view(&calm(), T0 + 1150.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Play));
    assert_eq!(wake(&mut director).1.last(), Some(&moved(851, 0, 1.373)));
}

#[test]
fn at_the_very_end_of_a_run_or_a_leap_it_is_exactly_where_it_was_going() {
    let juggled = bout(base(), &at(450.3), 372, 1971.0).ball;
    assert_eq!(juggled[10], [625.0, 189.0, 40.0]);
    let fall = over(1100.0, &[[0.0, 1000.0, -59.5], [1000.0, 2000.0, 4.51]]);
    assert_eq!(
        at_wakeup(base(), &fall, 7, 1_983.333_251_953_125),
        [
            pose("stand", true),
            play("walk", true),
            moved(935, -59, 0.455)
        ]
    );
    let climb = over(900.0, &[[0.0, 1000.0, -7.51], [1000.0, 2000.0, 8.5]]);
    assert_eq!(
        at_wakeup(base(), &climb, 3, 3_087.333_251_953_125),
        [
            pose("stand", true),
            play("walk", true),
            moved(1173, 9, 1.436)
        ]
    );
}
