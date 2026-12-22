use super::laser::{base, field, field2, started_high, steps};
use super::yarn_game::timed;
use super::{T0, drain};
use pacha_core::director::{Director, DirectorSettings, Field};
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

fn game(field: &Field) -> Director {
    started_high(field, base())
}

fn dot(cat: &mut Director, x: Option<f64>, y: f64, at: f64) -> Value {
    cat.pointer(x, Some(y), T0 + at);
    json!(drain(cat))
}

fn story(cat: &mut Director, from: f64, until: f64) -> Value {
    timed(cat, T0 + from, T0 + until)
        .into_iter()
        .map(|(at, command)| json!([at - T0, command]))
        .collect()
}

fn next(cat: &Director) -> Option<f64> {
    cat.next_deadline().map(|at| at - T0)
}

fn hunting(field: &Field, y: f64, until: f64) -> Director {
    let mut cat = game(field);
    dot(&mut cat, Some(700.0), y, 2000.0);
    story(&mut cat, 2000.0, until);
    cat
}

fn stairs(grounds: [f64; 3]) -> Field {
    let [low, middle, high] = grounds;
    let floor = |left, right, ground| Floor {
        left,
        right,
        ground,
        top: ground + 700.0,
    };
    Field {
        floors: vec![
            floor(0.0, 600.0, low),
            floor(600.0, 1000.0, middle),
            floor(1000.0, 1600.0, high),
        ],
        ..steps()
    }
}

fn crouch() -> Value {
    json!([{"type": "pose", "name": "crouch", "seconds": 0.16, "ease": "out"}])
}

#[test]
fn a_crouch_is_given_up_only_when_the_dot_flees_past_the_limit() {
    let mut fled = hunting(&field(), 0.0, 3050.0);
    assert_eq!(
        dot(&mut fled, Some(624.5), 0.0, 3100.0),
        json!([
            {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"},
            {"type": "play", "name": "walk"},
            {"type": "move", "x": 675, "y": 0, "seconds": 0.682}
        ])
    );
    assert_eq!(next(&fled), Some(3_781.818_115_234_375));
    let mut close = hunting(&field(), 0.0, 3050.0);
    assert_eq!(dot(&mut close, Some(625.0), 0.0, 3100.0), json!([]));
    assert_eq!(next(&close), Some(3_633.333_251_953_125));
}

#[test]
fn a_dot_within_reach_is_crouched_for_without_a_step() {
    let toward = |x: f64| {
        let mut cat = game(&Field {
            x: 0.0,
            min: -500.0,
            ..field()
        });
        dot(&mut cat, Some(x), 0.0, 2000.0)
    };
    assert_eq!(toward(50.0 * 1.15), crouch());
    assert_eq!(
        toward(57.5),
        json!([
            {"type": "face", "right": true},
            {"type": "play", "name": "walk"},
            {"type": "move", "x": 8, "y": 0, "seconds": 0.073}
        ])
    );
}

#[test]
fn a_dot_within_reach_during_a_run_stops_it_right_there() {
    let mut cat = game(&field());
    dot(&mut cat, Some(700.0), 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, Some(900.0), 0.0, 2200.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "move", "x": 940, "y": 0, "seconds": 0},
            {"type": "pose", "name": "crouch", "seconds": 0.16, "ease": "out"}
        ])
    );
    assert_eq!(next(&cat), Some(2380.0));
}

#[test]
fn a_dot_that_flees_past_the_edge_ends_the_crouch_for_good() {
    let mut cat = game(&Field {
        x: 100.0,
        ..field()
    });
    assert_eq!(dot(&mut cat, Some(140.0), 0.0, 2000.0), crouch());
    assert_eq!(
        dot(&mut cat, Some(-100.0), 0.0, 2100.0),
        json!([{"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"}])
    );
    assert_eq!(next(&cat), Some(32_100.0));
    assert_eq!(dot(&mut cat, Some(50.0), 0.0, 3500.0), crouch());
    assert_eq!(next(&cat), Some(3680.0));
}

#[test]
fn a_run_that_changes_course_forgets_its_first_arrival() {
    let mut cat = game(&field());
    dot(&mut cat, Some(700.0), 0.0, 2000.0);
    assert_eq!(next(&cat), Some(2_833.333_251_953_125));
    assert_eq!(
        dot(&mut cat, Some(400.0), 0.0, 2500.0),
        json!([{"type": "move", "x": 450, "y": 0, "seconds": 1.333}])
    );
    assert_eq!(next(&cat), Some(3_833.333_251_953_125));
}

#[test]
fn after_a_clock_set_back_it_does_not_pounce_on_a_dot_too_far() {
    let mut cat = hunting(&field(), 0.0, 3050.0);
    assert_eq!(dot(&mut cat, Some(880.0), 0.0, 2700.0), json!([]));
    assert_eq!(
        story(&mut cat, 2700.0, 3700.0),
        json!([
            [3_633.333_251_953_125, {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"}],
            [3_633.333_251_953_125, {"type": "play", "name": "turn"}],
            [3_633.333_251_953_125, {"type": "face", "right": true}],
            [3_633.333_251_953_125, {"type": "play", "name": "walk"}],
            [3_633.333_251_953_125, {"type": "move", "x": 830, "y": 0, "seconds": 0.727}]
        ])
    );
}

#[test]
fn a_dot_on_its_other_side_during_the_crouch_turns_it_at_the_pounce() {
    let mut cat = hunting(&field(), 0.0, 3050.0);
    assert_eq!(dot(&mut cat, Some(860.0), 0.0, 3200.0), json!([]));
    assert_eq!(next(&cat), Some(3_633.333_251_953_125));
    assert_eq!(
        story(&mut cat, 3200.0, 4000.0),
        json!([
            [3_633.333_251_953_125, {"type": "play", "name": "turn"}],
            [3_633.333_251_953_125, {"type": "face", "right": true}],
            [3_633.333_251_953_125, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [3_633.333_251_953_125, {"type": "play", "name": "pounce"}],
            [3_633.333_251_953_125, {"type": "leap", "x": 860, "y": 0, "seconds": 0.32, "peak": 30}]
        ])
    );
    assert_eq!(cat.catches(), 0);
    assert_eq!(story(&mut cat, 4000.0, 5000.0), json!([]));
    assert_eq!(cat.catches(), 1);
    assert_eq!(dot(&mut cat, Some(870.0), 0.0, 6000.0), json!([]));
    assert_eq!(next(&cat), Some(36_000.0));
}

#[test]
fn a_dot_right_under_it_does_not_turn_it() {
    let mut cat = game(&field());
    dot(&mut cat, Some(1150.0), 0.0, 2000.0);
    story(&mut cat, 2000.0, 3000.0);
    assert_eq!(dot(&mut cat, Some(1100.0), 0.0, 3000.0), json!([]));
    assert_eq!(
        story(&mut cat, 3000.0, 3800.0),
        json!([
            [3_089.090_820_312_5, {"type": "play", "name": "wiggle"}],
            [3_709.090_820_312_5, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [3_709.090_820_312_5, {"type": "play", "name": "pounce"}],
            [3_709.090_820_312_5, {"type": "leap", "x": 1100, "y": 0, "seconds": 0.32, "peak": 30}]
        ])
    );
}

#[test]
fn after_a_catch_only_a_dot_that_moved_enough_is_hunted_again() {
    for (x, y) in [(715.5, 0.0), (700.0, 15.5)] {
        let mut cat = hunting(&field2(), 0.0, 5000.0);
        assert_eq!(cat.catches(), 1);
        assert_eq!(dot(&mut cat, Some(715.0), 0.0, 5100.0), json!([]));
        assert_eq!(dot(&mut cat, Some(700.0), 15.0, 5200.0), json!([]));
        assert_eq!(dot(&mut cat, Some(x), y, 5300.0), crouch(), "{x}, {y}");
    }
}

#[test]
fn the_catch_stays_where_it_pounced_even_if_the_dot_moves_during_the_leap() {
    let mut cat = hunting(&field(), 0.0, 3700.0);
    assert_eq!(dot(&mut cat, Some(712.0), 0.0, 3700.0), json!([]));
    assert_eq!(story(&mut cat, 3700.0, 5000.0), json!([]));
    assert_eq!(cat.catches(), 1);
    assert_eq!(dot(&mut cat, Some(720.0), 0.0, 5100.0), crouch());
}

#[test]
fn at_the_edge_it_ignores_a_dot_out_of_reach_and_pounces_on_one_within_it() {
    let mut cat = game(&field());
    dot(&mut cat, Some(-500.0), 0.0, 2000.0);
    assert_eq!(next(&cat), Some(5000.0));
    assert_eq!(
        dot(&mut cat, Some(-450.0), 0.0, 5000.0),
        json!([{"type": "stop", "name": "run"}, {"type": "move", "x": 100, "y": 0, "seconds": 0}])
    );
    assert_eq!(next(&cat), Some(35_000.0));
    assert_eq!(dot(&mut cat, Some(-400.0), 0.0, 5100.0), json!([]));
    assert_eq!(dot(&mut cat, Some(-25.5), 0.0, 5200.0), json!([]));
    assert_eq!(dot(&mut cat, Some(-25.0), 0.0, 5500.0), crouch());
    assert_eq!(
        story(&mut cat, 5500.0, 7000.0),
        json!([
            [5680.0, {"type": "play", "name": "wiggle"}],
            [6300.0, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [6300.0, {"type": "play", "name": "pounce"}],
            [6300.0, {"type": "leap", "x": 100, "y": 0, "seconds": 0.32, "peak": 30}]
        ])
    );
    assert_eq!(cat.catches(), 1);
}

#[test]
fn a_run_to_the_right_edge_only_stops_there() {
    let mut cat = game(&field());
    assert_eq!(
        dot(&mut cat, Some(99_999.0), 0.0, 2000.0),
        json!([
            {"type": "face", "right": true},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 1200, "y": 0, "seconds": 0.667}
        ])
    );
    assert_eq!(
        story(&mut cat, 2000.0, 3000.0),
        json!([[2_666.666_748_046_875, {"type": "stop", "name": "run"}]])
    );
    assert_eq!(dot(&mut cat, Some(1400.0), 0.0, 4000.0), json!([]));
    assert_eq!(next(&cat), Some(34_000.0));
}

#[test]
fn a_run_to_the_wall_stops_when_the_dot_drops_to_the_ground_out_of_reach() {
    let mut cat = game(&field2());
    dot(&mut cat, Some(1270.0), 500.0, 2000.0);
    assert_eq!(next(&cat), Some(2_666.666_748_046_875));
    assert_eq!(
        dot(&mut cat, Some(1326.0), 0.0, 2667.0),
        json!([{"type": "stop", "name": "run"}, {"type": "move", "x": 1200, "y": 0, "seconds": 0}])
    );
    assert_eq!(next(&cat), Some(32_667.0));
}

#[test]
fn a_move_of_less_than_two_pixels_is_not_made() {
    let from = |x: f64| {
        dot(
            &mut game(&Field { x, ..field() }),
            Some(-200.0),
            0.0,
            2000.0,
        )
    };
    assert_eq!(from(101.5), json!([]));
    assert_eq!(
        from(102.0),
        json!([
            {"type": "face", "right": false},
            {"type": "play", "name": "walk"},
            {"type": "move", "x": 100, "y": 0, "seconds": 0.018}
        ])
    );
}

#[test]
fn a_pounce_past_the_edge_lands_on_the_floor_of_the_edge() {
    let mut cat = game(&Field {
        x: 780.0,
        max: 780.0,
        ..steps()
    });
    assert_eq!(dot(&mut cat, Some(830.0), 0.0, 2000.0), crouch());
    assert_eq!(
        story(&mut cat, 2000.0, 3000.0),
        json!([
            [2180.0, {"type": "play", "name": "wiggle"}],
            [2800.0, {"type": "face", "right": true}],
            [2800.0, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [2800.0, {"type": "play", "name": "pounce"}],
            [2800.0, {"type": "leap", "x": 780, "y": 120, "seconds": 0.32, "peak": 30}]
        ])
    );
}

#[test]
fn a_game_that_ends_in_mid_pounce_brings_the_cat_down() {
    let mut timed_out = started_high(
        &field(),
        DirectorSettings {
            play_max_ms: 1000.0 + 500.0 / 600.0 * 1000.0 + 1000.0,
            ..base()
        },
    );
    dot(&mut timed_out, Some(700.0), 0.0, 2000.0);
    story(&mut timed_out, 2000.0, 3800.0);
    assert_eq!(
        story(&mut timed_out, 3800.0, 3900.0),
        json!([
            [3_833.333_251_953_125, {"type": "leap", "x": 719, "y": 0, "seconds": 0.3, "peak": 0}],
            [3_833.333_251_953_125, {"type": "played", "catches": 0, "x": 719}],
            [3_833.333_251_953_125, {"type": "face", "right": false}],
            [3_833.333_251_953_125, {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}]
        ])
    );
    let mut stopped = hunting(&field2(), 200.0, 3800.0);
    stopped.play(false, None, T0 + 3900.0);
    assert_eq!(
        json!(drain(&mut stopped)),
        json!([
            {"type": "leap", "x": 727, "y": 0, "seconds": 0.3, "peak": 0},
            {"type": "played", "catches": 0, "x": 727},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
    let mut barely_up = hunting(&field(), 0.0, 3633.5);
    barely_up.play(false, None, T0 + 3634.0);
    assert_eq!(
        json!(drain(&mut barely_up)),
        json!([
            {"type": "played", "catches": 0, "x": 750},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
}

#[test]
fn a_dot_lost_during_the_crouch_is_not_pounced_on() {
    let mut cat = hunting(&field(), 0.0, 2900.0);
    assert_eq!(dot(&mut cat, None, 0.0, 3000.0), json!([]));
    assert_eq!(next(&cat), Some(3_013.333_251_953_125));
    assert_eq!(
        story(&mut cat, 3000.0, 31_999.0),
        json!([
            [3_013.333_251_953_125, {"type": "play", "name": "wiggle"}],
            [3_633.333_251_953_125, {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"}]
        ])
    );
    assert_eq!(next(&cat), Some(32_000.0));
    assert_eq!(
        story(&mut cat, 31_999.0, 32_000.0),
        json!([
            [32_000.0, {"type": "played", "catches": 0, "x": 750}],
            [32_000.0, {"type": "face", "right": false}],
            [32_000.0, {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}]
        ])
    );
}

#[test]
fn a_dot_that_comes_back_after_a_pounce_was_given_up_is_hunted_again() {
    let mut cat = hunting(&field(), 0.0, 2900.0);
    dot(&mut cat, None, 0.0, 3000.0);
    story(&mut cat, 3000.0, 3700.0);
    assert_eq!(dot(&mut cat, Some(700.0), 0.0, 4000.0), crouch());
}

#[test]
fn a_dot_that_cannot_be_read_during_the_crouch_is_a_lost_dot() {
    let mut cat = hunting(&field2(), 0.0, 3050.0);
    assert_eq!(dot(&mut cat, Some(f64::NAN), 0.0, 3060.0), json!([]));
    assert_eq!(next(&cat), Some(3_633.333_251_953_125));
    assert_eq!(
        dot(&mut cat, Some(300.0), f64::INFINITY, 3100.0),
        json!([
            {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 350, "y": 0, "seconds": 1.333}
        ])
    );
}

fn left_of_zero() -> Field {
    Field {
        x: -1001.5,
        min: -1500.0,
        max: 0.0,
        ..field()
    }
}

#[test]
fn a_run_halted_left_of_zero_rounds_its_half_up() {
    let mut cat = game(&left_of_zero());
    dot(&mut cat, Some(-700.5), 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, None, 0.0, 2000.0),
        json!([{"type": "stop", "name": "run"}, {"type": "move", "x": -1001, "y": 0, "seconds": 0}])
    );
}

#[test]
fn a_pounce_left_of_zero_rounds_its_half_up() {
    let mut cat = game(&left_of_zero());
    assert_eq!(dot(&mut cat, Some(-1050.5), 0.0, 2000.0), crouch());
    assert_eq!(
        story(&mut cat, 2000.0, 4000.0),
        json!([
            [2180.0, {"type": "play", "name": "wiggle"}],
            [2800.0, {"type": "face", "right": false}],
            [2800.0, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [2800.0, {"type": "play", "name": "pounce"}],
            [2800.0, {"type": "leap", "x": -1050, "y": 0, "seconds": 0.32, "peak": 30}]
        ])
    );
    cat.play(false, None, T0 + 4000.0);
    assert_eq!(
        json!(drain(&mut cat)),
        json!([
            {"type": "played", "catches": 1, "x": -1050},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
}

#[test]
fn a_big_leap_toward_a_high_dot_draws_no_hop_height() {
    let mut cat = hunting(&field2(), 200.0, 3600.0);
    assert_eq!(
        story(&mut cat, 3600.0, 5000.0),
        json!([
            [3_633.333_251_953_125, {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}],
            [3_633.333_251_953_125, {"type": "play", "name": "pounce"}],
            [3_633.333_251_953_125, {"type": "leap", "x": 700, "y": 0, "seconds": 0.573, "peak": 200}]
        ])
    );
    assert_eq!(cat.catches(), 1);
    let mut hop = |x: f64, at: f64| {
        dot(&mut cat, Some(x), 0.0, at);
        let commands = story(&mut cat, at, at + 2000.0);
        commands
            .as_array()
            .and_then(|commands| commands.last())
            .cloned()
    };
    assert_eq!(
        hop(800.0, 5000.0),
        Some(
            json!([6_254.545_410_156_25, {"type": "leap", "x": 800, "y": 0, "seconds": 0.32, "peak": 30}])
        )
    );
    assert_eq!(
        hop(700.0, 8000.0),
        Some(
            json!([9_254.545_410_156_25, {"type": "leap", "x": 700, "y": 0, "seconds": 0.32, "peak": 54}])
        )
    );
}

#[test]
fn a_dot_that_left_during_a_big_leap_is_chased_after_the_landing() {
    let mut cat = hunting(&field2(), 200.0, 3800.0);
    assert_eq!(dot(&mut cat, Some(900.0), 0.0, 3800.0), json!([]));
    assert_eq!(next(&cat), Some(4_206.274_414_062_5));
    assert_eq!(
        story(&mut cat, 3800.0, 4300.0),
        json!([
            [4_206.274_414_062_5, {"type": "play", "name": "turn"}],
            [4_206.274_414_062_5, {"type": "face", "right": true}],
            [4_206.274_414_062_5, {"type": "play", "name": "walk"}],
            [4_206.274_414_062_5, {"type": "move", "x": 850, "y": 0, "seconds": 1.364}]
        ])
    );
    assert_eq!(cat.catches(), 0);
}

#[test]
fn a_big_leap_catches_only_a_dot_still_near_its_top() {
    for (x, y, catches) in [
        (Some(700.0), 200.0, 1),
        (Some(900.0), 200.0, 0),
        (Some(700.0), 0.0, 0),
        (None, 0.0, 0),
    ] {
        let mut cat = hunting(&field2(), 200.0, 3800.0);
        assert_eq!(dot(&mut cat, x, y, 3800.0), json!([]));
        story(&mut cat, 3800.0, 4300.0);
        assert_eq!(cat.catches(), catches, "{x:?}, {y}");
    }
}

#[test]
fn a_dot_up_to_the_height_of_a_paw_is_pounced_on_with_a_hop() {
    let leap = |y: f64| {
        let mut cat = hunting(&field2(), y, 3600.0);
        story(&mut cat, 3600.0, 3700.0)
            .as_array()
            .and_then(|commands| commands.last())
            .cloned()
    };
    assert_eq!(
        leap(60.0),
        Some(
            json!([3_633.333_251_953_125, {"type": "leap", "x": 700, "y": 0, "seconds": 0.32, "peak": 30}])
        )
    );
    assert_eq!(
        leap(60.5),
        Some(
            json!([3_633.333_251_953_125, {"type": "leap", "x": 700, "y": 0, "seconds": 0.397, "peak": 61}])
        )
    );
}

#[test]
fn a_step_less_than_a_pixel_away_is_leapt_at_once() {
    let from =
        |x: f64, to: f64, y: f64| dot(&mut game(&Field { x, ..steps() }), Some(to), y, 2000.0);
    assert_eq!(
        from(800.5, 300.0, 120.0),
        json!([{"type": "face", "right": false}, {"type": "leap", "x": 785, "y": 120, "seconds": 0.45, "peak": 15}])
    );
    assert_eq!(
        from(799.5, 1300.0, 0.0),
        json!([{"type": "face", "right": true}, {"type": "leap", "x": 815, "y": 0, "seconds": 0.35, "peak": 10}])
    );
    assert_eq!(
        from(801.0, 300.0, 120.0),
        json!([
            {"type": "face", "right": false},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 800, "y": 0, "seconds": 0.003}
        ])
    );
}

#[test]
fn a_step_right_under_it_is_leapt_both_ways() {
    let mut below = game(&Field {
        x: 800.0,
        ..steps()
    });
    assert_eq!(
        dot(&mut below, Some(300.0), 120.0, 2000.0),
        json!([{"type": "face", "right": false}, {"type": "leap", "x": 785, "y": 120, "seconds": 0.45, "peak": 15}])
    );
    let mut above = game(&steps());
    dot(&mut above, Some(1300.0), 0.0, 2000.0);
    assert_eq!(next(&above), Some(3_666.666_748_046_875));
    assert_eq!(
        dot(&mut above, Some(1310.0), 0.0, 3667.0),
        json!([{"type": "stop", "name": "run"}, {"type": "leap", "x": 815, "y": 0, "seconds": 0.35, "peak": 10}])
    );
    assert_eq!(next(&above), Some(4017.0));
}

#[test]
fn a_run_does_not_slow_to_a_walk_when_the_dot_comes_closer() {
    let mut cat = game(&field());
    dot(&mut cat, Some(400.0), 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, Some(800.0), 0.0, 2400.0),
        json!([{"type": "move", "x": 850, "y": 0, "seconds": 0.1}])
    );
}

#[test]
fn it_does_not_cross_a_step_beyond_the_dot() {
    let mut cat = game(&stairs([0.0, 100.0, 200.0]));
    dot(&mut cat, Some(800.0), 100.0, 2000.0);
    assert_eq!(
        story(&mut cat, 2000.0, 3500.0),
        json!([
            [3000.0, {"type": "stop", "name": "run"}],
            [3000.0, {"type": "leap", "x": 615, "y": 100, "seconds": 0.45, "peak": 15}],
            [3450.0, {"type": "play", "name": "walk"}],
            [3450.0, {"type": "move", "x": 750, "y": 100, "seconds": 1.227}]
        ])
    );
}

#[test]
fn a_step_of_four_pixels_is_run_over() {
    let mut cat = game(&stairs([0.0, 4.0, 100.0]));
    assert_eq!(
        dot(&mut cat, Some(1400.0), 100.0, 2000.0),
        json!([
            {"type": "face", "right": true},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 1000, "y": 0, "seconds": 2.333}
        ])
    );
    assert_eq!(
        story(&mut cat, 2000.0, 4400.0),
        json!([
            [4_333.333_251_953_125, {"type": "stop", "name": "run"}],
            [4_333.333_251_953_125, {"type": "leap", "x": 1015, "y": 100, "seconds": 0.45, "peak": 15}]
        ])
    );
}
