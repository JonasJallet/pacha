use super::attitude_paths::{play, pose, stop};
use super::laser::{base, field, field2, new_director, steps};
use super::laser_paths::{crouch, dot, end, game, hunting, next, stairs, story};
use super::shapes::floor;
use super::timing::frozen;
use super::{T0, advance, drain, life, of, working};
use pacha_core::director::{Attitude, Director, Field, Gesture};
use serde_json::{Value, json};

fn screens(x: f64, left: [f64; 2], right: [f64; 2]) -> Field {
    Field {
        x,
        floors: vec![
            floor(0.0, 800.0, left[0], left[1]),
            floor(800.0, 1600.0, right[0], right[1]),
        ],
        ..steps()
    }
}

fn leaps(cat: &mut Director, x: f64, y: f64, until: f64) -> Value {
    dot(cat, Some(x), y, 2000.0);
    json!(of(&advance(cat, T0 + until), "leap"))
}

#[test]
fn before_the_first_view_neither_a_game_nor_its_end_does_anything() {
    let mut cat = new_director(base());
    cat.play(true, Some(&field()), T0);
    assert_eq!(drain(&mut cat), Vec::<Value>::new());
    assert_eq!(end(&mut cat, 1.0), json!([]));
    assert_eq!((cat.attitude(), cat.next_deadline()), (None, None));
}

#[test]
fn a_game_ends_the_petting_for_good() {
    let mut cat = frozen();
    cat.gesture(Gesture::Pet, T0 + 500.0);
    cat.play(true, Some(&field()), T0 + 1000.0);
    cat.drain();
    assert_eq!(
        end(&mut cat, 1200.0),
        json!([
            {"type": "played", "catches": 0, "x": 1000},
            {"type": "face", "right": false},
            pose("sit", 0.25, "back")
        ])
    );
    assert_eq!(
        (cat.attitude(), cat.next_deadline()),
        (Some(Attitude::Watch), None)
    );
}

#[test]
fn a_strip_with_an_infinite_side_or_scale_starts_no_game() {
    for unusable in [
        Field {
            min: f64::NEG_INFINITY,
            ..field()
        },
        Field {
            max: f64::INFINITY,
            ..field()
        },
        Field {
            scale: f64::INFINITY,
            ..field()
        },
    ] {
        let mut cat = frozen();
        cat.play(true, Some(&unusable), T0 + 1000.0);
        assert_eq!(drain(&mut cat), Vec::<Value>::new(), "{unusable:?}");
        assert_eq!(cat.attitude(), Some(Attitude::Watch), "{unusable:?}");
    }
}

#[test]
fn it_plays_on_a_strip_of_a_single_point() {
    let mut cat = game(&Field {
        x: 500.0,
        min: 500.0,
        max: 500.0,
        ..field()
    });
    assert_eq!(dot(&mut cat, Some(540.0), 0.0, 2000.0), crouch());
}

#[test]
fn a_floor_with_an_infinite_side_discards_them_all_but_one_without_height_is_kept() {
    let run = |left, right| {
        let mut cat = game(&Field {
            floors: vec![left, right],
            ..steps()
        });
        dot(&mut cat, Some(1300.0), 0.0, 2000.0)[2].clone()
    };
    let high = floor(0.0, 800.0, 120.0, 700.0);
    let low = floor(800.0, 1600.0, 0.0, 700.0);
    let infinite = f64::INFINITY;
    for (left, right) in [
        (floor(-infinite, 800.0, 120.0, 700.0), low),
        (high, floor(800.0, infinite, 0.0, 700.0)),
        (high, floor(800.0, 1600.0, -infinite, 700.0)),
        (floor(0.0, 800.0, 120.0, infinite), low),
    ] {
        assert_eq!(
            run(left, right),
            json!({"type": "move", "x": 1250, "y": 0, "seconds": 3.167}),
            "{left:?} {right:?}"
        );
    }
    assert_eq!(
        run(floor(0.0, 800.0, 120.0, 120.0), low),
        json!({"type": "move", "x": 800, "y": 120, "seconds": 1.667})
    );
}

#[test]
fn a_cat_outside_the_strip_starts_from_its_nearest_end() {
    let run = |x: f64, to: f64| {
        let mut cat = game(&Field { x, ..field() });
        dot(&mut cat, Some(to), 0.0, 2000.0)[2].clone()
    };
    assert_eq!(
        run(20.0, 400.0),
        json!({"type": "move", "x": 350, "y": 0, "seconds": 0.833})
    );
    assert_eq!(
        run(1900.0, 900.0),
        json!({"type": "move", "x": 950, "y": 0, "seconds": 0.833})
    );
}

#[test]
fn without_a_known_ceiling_a_dot_is_always_on_the_ground() {
    for top in [None, Some(f64::INFINITY)] {
        let mut cat = game(&Field { top, ..field() });
        assert_eq!(
            leaps(&mut cat, 960.0, 200.0, 2900.0),
            json!([{"type": "leap", "x": 960, "y": 0, "seconds": 0.32, "peak": 30}]),
            "{top:?}"
        );
    }
}

#[test]
fn a_dot_without_a_height_lies_on_its_floor_even_below_zero() {
    let mut cat = game(&screens(1200.0, [0.0, 700.0], [-60.5, 700.0]));
    cat.pointer(Some(1240.0), None, T0 + 2000.0);
    assert_eq!(
        json!(of(&advance(&mut cat, T0 + 2900.0), "leap")),
        json!([{"type": "leap", "x": 1240, "y": -60, "seconds": 0.32, "peak": 30}])
    );
}

#[test]
fn a_dot_under_the_ground_is_the_same_catch_as_one_on_it() {
    let mut cat = game(&field2());
    leaps(&mut cat, 960.0, 0.0, 4000.0);
    assert_eq!(cat.catches(), 1);
    assert_eq!(dot(&mut cat, Some(960.0), -40.0, 4100.0), json!([]));
    assert_eq!(next(&cat), Some(34_100.0));
}

#[test]
fn under_a_low_ceiling_it_leaps_to_the_ceiling_for_a_dot_above_it() {
    let mut cat = game(&Field {
        top: Some(100.0),
        ..field2()
    });
    assert_eq!(
        leaps(&mut cat, 960.0, 500.0, 2900.0),
        json!([{"type": "leap", "x": 960, "y": 0, "seconds": 0.75, "peak": 100}])
    );
}

#[test]
fn it_leaps_for_a_dot_up_to_two_sitting_cats_above_its_floor() {
    assert_eq!(
        dot(&mut game(&steps()), Some(320.0), 460.0, 2000.0),
        crouch()
    );
    assert_eq!(
        dot(&mut game(&steps()), Some(320.0), 460.5, 2000.0),
        json!([
            pose("curious", 0.2, "out"),
            {"type": "face", "right": true}
        ])
    );
}

#[test]
fn two_pixels_from_the_edge_it_still_walks_to_it_before_it_crouches() {
    let mut cat = game(&Field {
        x: 102.0,
        ..field()
    });
    assert_eq!(
        dot(&mut cat, Some(0.0), 0.0, 2000.0),
        json!([
            {"type": "face", "right": false},
            play("walk"),
            {"type": "move", "x": 100, "y": 0, "seconds": 0.018}
        ])
    );
}

#[test]
fn it_walks_up_to_160_pixels_at_half_scale_and_runs_beyond() {
    for (x, gait, to, seconds) in [(790.0, "walk", 840, 1.455), (789.0, "run", 839, 0.537)] {
        assert_eq!(
            dot(&mut game(&field()), Some(x), 0.0, 2000.0),
            json!([
                {"type": "face", "right": false},
                play(gait),
                {"type": "move", "x": to, "y": 0, "seconds": seconds}
            ])
        );
    }
}

#[test]
fn a_walk_stays_a_walk_when_the_dot_moves_a_little() {
    let mut cat = game(&field());
    dot(&mut cat, Some(850.0), 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, Some(840.0), 0.0, 2100.0),
        json!([{"type": "move", "x": 890, "y": 0, "seconds": 0.9}])
    );
}

#[test]
fn a_run_to_the_wall_becomes_a_walk_when_the_dot_comes_down_close() {
    let mut cat = game(&field2());
    dot(&mut cat, Some(1270.0), 500.0, 2000.0);
    assert_eq!(
        dot(&mut cat, Some(1100.0), 0.0, 2020.0),
        json!([
            stop("run"),
            play("walk"),
            {"type": "move", "x": 1050, "y": 0, "seconds": 0.4}
        ])
    );
}

#[test]
fn a_run_that_changes_course_starts_again_from_where_the_cat_is() {
    let mut cat = game(&field());
    dot(&mut cat, Some(400.0), 0.0, 2000.0);
    dot(&mut cat, Some(410.0), 0.0, 2300.0);
    assert_eq!(
        end(&mut cat, 2600.0)[0],
        json!({"type": "played", "catches": 0, "x": 820})
    );
}

#[test]
fn a_run_to_the_very_edge_of_a_floor_ends_before_the_step() {
    for (x, to, y) in [(500.0, 850.0, 0.0), (1100.0, 750.0, 120.0)] {
        let mut cat = game(&screens(x, [120.0, 700.0], [0.0, 700.0]));
        dot(&mut cat, Some(to), y, 2000.0);
        assert_eq!(
            story(&mut cat, 2000.0, 3100.0),
            json!([[3000.0, stop("run")], [3000.0, pose("crouch", 0.16, "out")]])
        );
    }
}

#[test]
fn a_rightward_run_over_two_steps_takes_the_nearest_first() {
    let mut cat = game(&stairs([0.0, 100.0, 200.0]));
    assert_eq!(
        dot(&mut cat, Some(1400.0), 200.0, 2000.0)[2],
        json!({"type": "move", "x": 600, "y": 0, "seconds": 1})
    );
}

#[test]
fn a_step_behind_it_is_not_crossed() {
    for (x, to, right, target) in [(300.0, 100.0, false, 150), (1300.0, 1500.0, true, 1450)] {
        let mut cat = game(&Field {
            x,
            ..stairs([100.0, 0.0, 100.0])
        });
        assert_eq!(
            dot(&mut cat, Some(to), 100.0, 2000.0),
            json!([
                {"type": "face", "right": right},
                play("walk"),
                {"type": "move", "x": target, "y": 100, "seconds": 1.364}
            ])
        );
        assert_eq!(next(&cat), Some(3_363.636_474_609_375));
    }
}

#[test]
fn a_run_after_a_pounce_stays_on_the_ground() {
    let mut cat = game(&field());
    leaps(&mut cat, 960.0, 0.0, 4000.0);
    assert_eq!(
        dot(&mut cat, Some(600.0), 0.0, 4000.0),
        json!([play("run"), {"type": "move", "x": 650, "y": 0, "seconds": 1.033}])
    );
    assert_eq!(next(&cat), Some(5_033.333_251_953_125));
    assert_eq!(
        dot(&mut cat, None, 0.0, 4500.0),
        json!([stop("run"), {"type": "move", "x": 810, "y": 0, "seconds": 0}])
    );
}

#[test]
fn a_dot_moved_or_lost_while_it_leaps_a_step_waits_for_the_landing() {
    let run = json!([
        [2450.0, play("turn")],
        [2450.0, {"type": "face", "right": true}],
        [2450.0, play("run")],
        [2450.0, {"type": "move", "x": 800, "y": 120, "seconds": 0.05}]
    ]);
    for (x, landed, deadline) in [(Some(1300.0), run, 2500.0), (None, json!([]), 32_000.0)] {
        let mut cat = game(&Field {
            x: 800.0,
            ..steps()
        });
        dot(&mut cat, Some(300.0), 120.0, 2000.0);
        assert_eq!(dot(&mut cat, x, 0.0, 2200.0), json!([]), "{x:?}");
        assert_eq!(next(&cat), Some(2450.0), "{x:?}");
        assert_eq!(story(&mut cat, 2200.0, 2450.0), landed, "{x:?}");
        assert_eq!(next(&cat), Some(deadline), "{x:?}");
    }
}

#[test]
fn a_dot_lost_while_it_stands_still_changes_nothing() {
    let mut cat = game(&field());
    assert_eq!(dot(&mut cat, None, 0.0, 2000.0), json!([]));
    assert_eq!(next(&cat), Some(31_000.0));
}

#[test]
fn a_crouch_is_given_up_when_the_dot_flees_past_the_limit_on_the_right_too() {
    let mut cat = hunting(&field(), 0.0, 3050.0);
    assert_eq!(dot(&mut cat, Some(875.0), 0.0, 3100.0), json!([]));
    assert_eq!(
        dot(&mut cat, Some(875.5), 0.0, 3100.0),
        json!([
            pose("stand", 0.14, "out"),
            play("turn"),
            {"type": "face", "right": true},
            play("walk"),
            {"type": "move", "x": 826, "y": 0, "seconds": 0.691}
        ])
    );
}

#[test]
fn a_run_that_ends_at_the_edge_pounces_on_a_dot_at_the_very_limit() {
    let mut cat = game(&field());
    dot(&mut cat, Some(400.0), 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, Some(-25.0), 0.0, 2009.0),
        json!([{"type": "move", "x": 100, "y": 0, "seconds": 2.991}])
    );
    assert_eq!(
        story(&mut cat, 2009.0, 5000.0),
        json!([[5000.0, stop("run")], [5000.0, pose("crouch", 0.16, "out")]])
    );
}

#[test]
fn a_big_leap_between_two_floors_is_measured_from_the_higher_one() {
    let mut up = game(&screens(840.0, [100.0, 900.0], [0.0, 700.0]));
    assert_eq!(
        leaps(&mut up, 760.0, 300.0, 3100.0),
        json!([{"type": "leap", "x": 760, "y": 100, "seconds": 0.573, "peak": 200}])
    );
    assert_eq!(next(&up), Some(3_645.668_457_031_25));
    advance(&mut up, T0 + 3700.0);
    assert_eq!(up.catches(), 1);
    let mut down = game(&screens(760.0, [100.0, 900.0], [0.0, 700.0]));
    assert_eq!(
        leaps(&mut down, 840.0, 200.0, 3100.0),
        json!([{"type": "leap", "x": 840, "y": 0, "seconds": 0.446, "peak": 100}])
    );
    assert_eq!(next(&down), Some(3_519.197_998_046_875));
}

#[test]
fn a_leap_down_to_a_dot_below_its_own_floor_does_not_rise() {
    let mut cat = game(&screens(760.0, [200.0, 900.0], [0.0, 700.0]));
    assert_eq!(
        leaps(&mut cat, 840.0, 100.0, 3100.0),
        json!([{"type": "leap", "x": 840, "y": 0, "seconds": 0.32, "peak": 0}])
    );
}

#[test]
fn a_hop_stops_at_the_ceiling_and_stays_flat_under_one_lower_than_its_floor() {
    let mut low = game(&screens(300.0, [100.0, 120.0], [0.0, 700.0]));
    assert_eq!(
        leaps(&mut low, 330.0, 100.0, 2900.0),
        json!([{"type": "leap", "x": 330, "y": 100, "seconds": 0.32, "peak": 20}])
    );
    let mut cliff = game(&screens(760.0, [500.0, 1200.0], [0.0, 400.0]));
    assert_eq!(
        leaps(&mut cliff, 805.0, 0.0, 2900.0),
        json!([{"type": "leap", "x": 805, "y": 0, "seconds": 0.32, "peak": 0}])
    );
}

#[test]
fn a_hop_is_high_when_the_draw_is_under_a_third() {
    for (seed, expected) in [(3, [30, 54, 30]), (2, [30, 54, 54])] {
        let mut cat = life::new_director(base(), seed);
        cat.view(&working(), T0);
        cat.play(true, Some(&field()), T0 + 1000.0);
        let mut peaks = Vec::new();
        for (x, at) in [(960.0, 2000.0), (920.0, 3300.0), (880.0, 4600.0)] {
            dot(&mut cat, Some(x), 0.0, at);
            for leap in of(&advance(&mut cat, T0 + at + 1300.0), "leap") {
                peaks.push(leap["peak"].clone());
            }
        }
        assert_eq!(peaks, expected, "seed {seed}");
    }
}

#[test]
fn for_a_tiny_cat_a_leap_of_less_than_a_pixel_is_timed_against_a_whole_one() {
    let mut cat = game(&Field {
        scale: 0.001,
        top: Some(0.9),
        ..field2()
    });
    assert_eq!(
        leaps(&mut cat, 1000.1, 0.5, 2900.0),
        json!([{"type": "leap", "x": 1000, "y": 0, "seconds": 0.535, "peak": 1}])
    );
}

#[test]
fn after_a_catch_in_the_air_a_dot_that_drops_enough_is_hunted_again() {
    let mut cat = game(&field2());
    leaps(&mut cat, 960.0, 200.0, 4000.0);
    assert_eq!(cat.catches(), 1);
    assert_eq!(dot(&mut cat, Some(960.0), 185.0, 4100.0), json!([]));
    assert_eq!(dot(&mut cat, Some(960.0), 184.5, 4200.0), crouch());
}

#[test]
fn after_a_clock_set_back_it_does_not_pounce_on_a_dot_too_far_to_the_left() {
    let mut cat = game(&Field {
        x: 100.0,
        ..field()
    });
    dot(&mut cat, Some(400.0), 0.0, 2000.0);
    story(&mut cat, 2000.0, 3050.0);
    assert_eq!(dot(&mut cat, Some(220.0), 0.0, 2700.0), json!([]));
    assert_eq!(
        story(&mut cat, 2700.0, 3700.0),
        json!([
            [3_633.333_251_953_125, pose("stand", 0.14, "out")],
            [3_633.333_251_953_125, play("turn")],
            [3_633.333_251_953_125, {"type": "face", "right": false}],
            [3_633.333_251_953_125, play("walk")],
            [3_633.333_251_953_125, {"type": "move", "x": 270, "y": 0, "seconds": 0.727}]
        ])
    );
}

#[test]
fn a_big_leap_catches_a_dot_at_the_very_limits_of_its_reach() {
    for (x, y, catches) in [
        (Some(825.0), 200.0, 1),
        (Some(826.0), 200.0, 0),
        (Some(575.0), 200.0, 1),
        (Some(574.0), 200.0, 0),
        (Some(700.0), 260.0, 1),
        (Some(700.0), 261.0, 0),
        (Some(700.0), 140.0, 1),
        (Some(700.0), 139.0, 0),
        (Some(700.0), 0.0, 0),
        (None, 0.0, 0),
    ] {
        let mut cat = hunting(&field2(), 200.0, 3700.0);
        dot(&mut cat, x, y, 3700.0);
        story(&mut cat, 3700.0, 4400.0);
        assert_eq!(cat.catches(), catches, "dot at {x:?} {y}");
    }
}

#[test]
fn a_hop_catches_a_dot_that_goes_out_before_the_landing() {
    let mut cat = game(&field());
    leaps(&mut cat, 960.0, 0.0, 2900.0);
    assert_eq!(dot(&mut cat, None, 0.0, 2900.0), json!([]));
    assert_eq!(story(&mut cat, 2900.0, 4000.0), json!([]));
    assert_eq!(cat.catches(), 1);
}

#[test]
fn a_leap_after_a_step_starts_from_the_exact_height_of_the_floor() {
    let mut cat = game(&screens(700.0, [8.2, 700.0], [40.6, 900.0]));
    assert_eq!(
        leaps(&mut cat, 900.0, 121.1, 4500.0),
        json!([
            {"type": "leap", "x": 815, "y": 41, "seconds": 0.45, "peak": 15},
            {"type": "leap", "x": 900, "y": 41, "seconds": 0.422, "peak": 81}
        ])
    );
}

#[test]
fn a_step_near_the_end_of_the_strip_is_leapt_to_that_end() {
    let mut right = game(&Field {
        max: 810.0,
        ..screens(700.0, [120.0, 700.0], [0.0, 700.0])
    });
    assert_eq!(
        leaps(&mut right, 1300.0, 0.0, 3000.0),
        json!([{"type": "leap", "x": 810, "y": 0, "seconds": 0.35, "peak": 10}])
    );
    let mut left = game(&Field {
        min: 790.0,
        ..screens(900.0, [120.0, 700.0], [0.0, 700.0])
    });
    assert_eq!(
        leaps(&mut left, 300.0, 120.0, 3000.0),
        json!([{"type": "leap", "x": 790, "y": 120, "seconds": 0.45, "peak": 15}])
    );
}

#[test]
fn past_the_last_floor_the_ground_is_still_the_one_of_that_floor() {
    let mut cat = game(&Field {
        x: 1470.0,
        floors: vec![
            floor(0.0, 800.0, 0.0, 700.0),
            floor(800.0, 1400.0, 60.0, 760.0),
        ],
        ..steps()
    });
    assert_eq!(
        leaps(&mut cat, 1500.0, 60.0, 2900.0),
        json!([{"type": "leap", "x": 1500, "y": 60, "seconds": 0.32, "peak": 30}])
    );
}

#[test]
fn on_floors_below_zero_every_height_rounds_its_half_up() {
    let mut cat = game(&screens(500.0, [-20.5, 700.0], [-60.5, 700.0]));
    let run = dot(&mut cat, Some(1300.0), 0.0, 2000.0);
    assert_eq!(
        run[2],
        json!({"type": "move", "x": 800, "y": -20, "seconds": 1})
    );
    let halt = dot(&mut cat, None, 0.0, 2500.0);
    assert_eq!(
        halt[1],
        json!({"type": "move", "x": 650, "y": -20, "seconds": 0})
    );
    dot(&mut cat, Some(1300.0), 0.0, 2600.0);
    assert_eq!(
        story(&mut cat, 2600.0, 3200.0)[1],
        json!([3100.0, {"type": "leap", "x": 815, "y": -60, "seconds": 0.35, "peak": 10}])
    );
    assert_eq!(
        end(&mut cat, 3200.0)[0],
        json!({"type": "leap", "x": 804, "y": -60, "seconds": 0.3, "peak": 0})
    );
}

#[test]
fn a_stopped_cat_joins_the_ground_only_from_more_than_half_a_pixel_away() {
    let stopped = |left: f64, right: f64| {
        let mut cat = game(&screens(700.0, [left, 700.0], [right, 700.0]));
        dot(&mut cat, Some(1000.0), right, 2000.0);
        end(&mut cat, 2700.0)[0].clone()
    };
    for (left, right) in [(100.5, 100.0), (100.0, 100.5)] {
        assert_eq!(
            stopped(left, right),
            json!({"type": "played", "catches": 0, "x": 910})
        );
    }
    for (left, right, y) in [(100.6, 100.0, 100), (100.0, 100.6, 101)] {
        assert_eq!(
            stopped(left, right),
            json!({"type": "leap", "x": 910, "y": y, "seconds": 0.3, "peak": 0})
        );
    }
}

#[test]
fn after_a_clock_set_back_a_halted_cat_leaves_from_where_it_stopped() {
    let mut cat = game(&field());
    dot(&mut cat, Some(700.0), 0.0, 2000.0);
    dot(&mut cat, None, 0.0, 2300.0);
    assert_eq!(
        dot(&mut cat, Some(600.0), 0.0, 2200.0),
        json!([
            play("run"),
            {"type": "move", "x": 650, "y": 0, "seconds": 0.867}
        ])
    );
}

#[test]
fn after_a_clock_set_back_before_a_run_the_cat_is_still_inside_its_strip() {
    for (x, to, side) in [(1150.0, 500.0, 1200), (150.0, 900.0, 100)] {
        let mut cat = game(&Field { x, ..field() });
        dot(&mut cat, Some(to), 0.0, 2000.0);
        assert_eq!(
            end(&mut cat, 1800.0)[0],
            json!({"type": "played", "catches": 0, "x": side})
        );
    }
}

#[test]
fn after_a_clock_set_back_into_a_leap_it_runs_from_that_height() {
    let cliff = screens(760.0, [500.0, 1200.0], [0.0, 400.0]);
    let first = Field {
        x: 100.0,
        floors: vec![
            floor(200.0, 800.0, 120.0, 700.0),
            floor(800.0, 1600.0, 0.0, 700.0),
        ],
        ..steps()
    };
    for (field, x, y, to, run) in [
        (
            &screens(840.0, [100.0, 900.0], [0.0, 700.0]),
            795.0,
            100.0,
            400.0,
            json!({"type": "move", "x": 800, "y": 127, "seconds": 0.063}),
        ),
        (
            &screens(760.0, [100.0, 900.0], [0.0, 700.0]),
            805.0,
            0.0,
            1200.0,
            json!({"type": "move", "x": 800, "y": 133, "seconds": 0.063}),
        ),
        (
            &cliff,
            805.0,
            0.0,
            1200.0,
            json!({"type": "move", "x": 800, "y": 266, "seconds": 0.063}),
        ),
        (
            &first,
            140.0,
            120.0,
            500.0,
            json!({"type": "move", "x": 450, "y": 150, "seconds": 1.104}),
        ),
    ] {
        let mut cat = game(field);
        leaps(&mut cat, x, y, 3300.0);
        assert_eq!(dot(&mut cat, Some(to), 0.0, 2950.0)[1], run);
    }
    let mut twice = game(&cliff);
    leaps(&mut twice, 805.0, 0.0, 3300.0);
    dot(&mut twice, Some(830.0), 0.0, 3300.0);
    story(&mut twice, 3300.0, 4600.0);
    assert_eq!(
        dot(&mut twice, Some(1200.0), 0.0, 4250.0)[1],
        json!({"type": "move", "x": 1150, "y": 54, "seconds": 1.111})
    );
}
