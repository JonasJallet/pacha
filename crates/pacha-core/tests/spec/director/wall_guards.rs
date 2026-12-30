use super::laser::field2;
use super::laser_paths::{self, end, game};
use super::shapes::floor;
use super::wall_paths::{from, high_at_the_right_edge, shelf, wait};
use super::{T0, drain};
use pacha_core::director::{Director, Field};
use serde_json::{Value, json};

fn told(commands: &Value) -> String {
    let words = |command: &Value| {
        command
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, value)| {
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned)
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    commands
        .as_array()
        .into_iter()
        .flatten()
        .map(words)
        .collect::<Vec<_>>()
        .join(", ")
}

fn dot(cat: &mut Director, x: f64, y: f64, after: f64) -> String {
    told(&laser_paths::dot(cat, Some(x), y, after))
}

fn first_dot(field: &Field, x: f64, y: f64) -> String {
    dot(&mut game(field), x, y, 2000.0)
}

fn on_the_ledge_after(y: f64) -> Director {
    let mut cat = game(&shelf(1590.0, 300.0, 1000.0));
    dot(&mut cat, 1460.0, y, 2000.0);
    cat
}

fn ring(cat: &mut Director, times: [f64; 4]) -> Value {
    for after in times {
        cat.tick(T0 + after);
    }
    json!(drain(cat))
}

const WATCH_LEFT: &str = "pose curious true, face false";
const WATCH_RIGHT: &str = "pose curious true, face true";
const RUN_LEFT: &str = "face false, play run true, move 100 0 3";
const RUN_RIGHT: &str = "face true, play run true, move 1200 0 0.667";
const CLIMB: &str = "face true, wall right, play climb true, climb 130 1.444";
const LET_GO: &str = "wall null, stop climb, leap 1200 0 0.3 0";

#[test]
fn a_high_dot_draws_the_cat_to_the_wall_up_to_150_pixels_from_the_edge() {
    assert_eq!(first_dot(&field2(), 1150.0, 500.0), RUN_RIGHT);
    assert_eq!(first_dot(&field2(), 1149.0, 500.0), WATCH_RIGHT);
    assert_eq!(first_dot(&field2(), 150.0, 500.0), RUN_LEFT);
    assert_eq!(first_dot(&field2(), 151.0, 500.0), WATCH_LEFT);
}

#[test]
fn a_high_dot_keeps_the_cat_on_its_wall_up_to_150_pixels_from_the_edge() {
    let mut right = game(&from(1200.0));
    assert_eq!(dot(&mut right, 1270.0, 500.0, 2000.0), CLIMB);
    assert_eq!(dot(&mut right, 1150.0, 500.0, 2500.0), "");
    assert_eq!(dot(&mut right, 1149.0, 500.0, 2600.0), LET_GO);
    let mut left = game(&from(100.0));
    assert_eq!(
        dot(&mut left, 30.0, 500.0, 2000.0),
        "face false, wall left, play climb true, climb 130 1.444"
    );
    assert_eq!(dot(&mut left, 150.0, 500.0, 2500.0), "");
    assert_eq!(
        dot(&mut left, 151.0, 500.0, 2600.0),
        "wall null, stop climb, leap 100 0 0.3 0"
    );
}

#[test]
fn the_next_try_at_each_wall_comes_1500_ms_after_each_slide_to_the_millisecond() {
    let slid = "stop climb, climb 0 0.5, wall null, pose curious true";
    for (x, near, side) in [(1200.0, 1270.0, "right"), (100.0, 30.0, "left")] {
        let climb = format!("pose stand true, wall {side}, play climb true, climb 130 1.444");
        let mut cat = game(&from(x));
        dot(&mut cat, near, 500.0, 2000.0);
        assert_eq!(
            told(&ring(&mut cat, [3445.0, 3795.0, 4295.0, 4795.0])),
            slid
        );
        assert_eq!(dot(&mut cat, near + 1.0, 500.0, 5794.0), "");
        assert_eq!(cat.next_deadline(), Some(1_800_000_009_235.453_6));
        assert_eq!(dot(&mut cat, near + 2.0, 500.0, 5795.0), climb);
        assert_eq!(
            told(&ring(&mut cat, [7240.0, 7590.0, 8090.0, 8590.0])),
            slid
        );
        assert_eq!(dot(&mut cat, near + 1.0, 500.0, 9589.0), "");
        assert_eq!(dot(&mut cat, near + 2.0, 500.0, 9590.0), climb);
    }
}

#[test]
fn between_two_near_edges_the_cat_takes_the_left_wall() {
    let narrow = Field {
        max: 140.0,
        right: Some(240.0),
        ..from(120.0)
    };
    assert_eq!(
        first_dot(&narrow, 120.0, 500.0),
        "face false, play walk true, move 100 0 0.182"
    );
}

#[test]
fn a_dot_is_too_high_above_340_pixels() {
    let mut on_the_wall = high_at_the_right_edge(&from(1200.0));
    assert_eq!(dot(&mut on_the_wall, 1270.0, 341.0, 2500.0), "");
    assert_eq!(dot(&mut on_the_wall, 1270.0, 340.0, 2600.0), LET_GO);
}

#[test]
fn the_height_of_a_dot_counts_from_the_floor_below_it() {
    let raised = Field {
        floors: vec![floor(0.0, 1300.0, 200.0, 800.0)],
        ..field2()
    };
    assert_eq!(
        first_dot(&raised, 650.0, 405.0),
        "face false, play run true, move 700 200 1"
    );
    let mut on_the_wall = on_the_ledge_after(400.0);
    assert_eq!(
        dot(&mut on_the_wall, 1520.0, 500.0, 2100.0),
        "wall null, stop climb, leap 1590 300 0.3 0"
    );
}

#[test]
fn the_ceiling_above_the_dot_says_whether_it_is_too_high() {
    assert_eq!(
        first_dot(&shelf(1550.0, 100.0, 200.0), 1449.0, 300.0),
        "face false, play walk true, move 1500 100 0.455"
    );
    let mut on_the_wall = game(&shelf(1590.0, 300.0, 600.0));
    dot(&mut on_the_wall, 1460.0, 400.0, 2000.0);
    assert_eq!(
        dot(&mut on_the_wall, 1490.0, 340.0, 2100.0),
        "wall null, stop climb, leap 1590 300 0.3 0"
    );
}

#[test]
fn without_edges_to_read_the_walls_stand_at_the_ends_of_the_run() {
    let left_of_zero = Field {
        x: -700.0,
        min: -1200.0,
        max: -100.0,
        left: None,
        right: None,
        ..field2()
    };
    assert_eq!(
        first_dot(&left_of_zero, -40.0, 500.0),
        "face true, play run true, move -100 0 2"
    );
    let edges = |edge| Field {
        left: edge,
        right: edge,
        ..field2()
    };
    assert_eq!(first_dot(&edges(None), 650.0, 500.0), WATCH_LEFT);
    let endless = Field {
        left: Some(f64::NEG_INFINITY),
        right: Some(f64::INFINITY),
        ..field2()
    };
    for unreadable in [edges(Some(f64::NAN)), endless] {
        assert_eq!(first_dot(&unreadable, 130.0, 500.0), RUN_LEFT);
        assert_eq!(first_dot(&unreadable, 1060.0, 500.0), RUN_RIGHT);
    }
}

#[test]
fn edges_inside_the_run_are_pushed_back_to_its_ends() {
    let inside = Field {
        left: Some(300.0),
        right: Some(1000.0),
        ..field2()
    };
    assert_eq!(first_dot(&inside, 251.0, 500.0), WATCH_LEFT);
    assert_eq!(first_dot(&inside, 1049.0, 500.0), WATCH_RIGHT);
}

#[test]
fn the_watching_cat_turns_right_only_for_a_dot_to_its_right() {
    assert_eq!(first_dot(&field2(), 1000.0, 590.0), WATCH_LEFT);
    assert_eq!(first_dot(&field2(), 1001.0, 590.0), WATCH_RIGHT);
}

#[test]
fn a_dot_given_during_a_leap_of_luck_waits_for_the_landing() {
    let mut cat = game(&field2());
    dot(&mut cat, 650.0, 590.0, 2000.0);
    wait(&mut cat, 6500.0);
    assert_eq!(dot(&mut cat, 600.0, 0.0, 6600.0), "");
    assert_eq!(cat.next_deadline(), Some(1_800_000_007_190.453_6));
}

#[test]
fn a_leap_of_luck_starts_from_the_floor_and_stays_under_the_ceiling_of_the_cat() {
    let mut cat = game(&shelf(1550.0, 100.0, 200.0));
    assert_eq!(dot(&mut cat, 1300.0, 500.0, 2000.0), WATCH_LEFT);
    assert_eq!(told(&wait(&mut cat, 7000.0)), "leap 1550 100 0.75 100");
}

#[test]
fn a_game_stopped_during_a_leap_of_luck_brings_the_cat_down_from_more_than_half_a_pixel() {
    let low = |room: f64| Field {
        floors: vec![
            floor(0.0, 900.0, 0.0, 600.0),
            floor(900.0, 1300.0, 100.0, 100.0 + room),
        ],
        ..field2()
    };
    for (field, down) in [
        (low(0.5), ""),
        (low(1.0), "leap 1000 100 0.3 0, "),
        (field2(), "leap 1000 0 0.3 0, "),
    ] {
        let mut cat = game(&field);
        dot(&mut cat, 650.0, 590.0, 2000.0);
        cat.tick(T0 + 6441.0);
        cat.drain();
        assert_eq!(
            told(&end(&mut cat, 6816.0)),
            format!("{down}played 0 1000, face false, pose sit false")
        );
    }
}

#[test]
fn the_cat_walks_to_a_wall_two_pixels_away_and_climbs_one_closer() {
    assert_eq!(
        first_dot(&from(1198.0), 1270.0, 500.0),
        "face true, play walk true, move 1200 0 0.018"
    );
    assert_eq!(first_dot(&from(1199.0), 1270.0, 500.0), CLIMB);
}

#[test]
fn the_cat_runs_to_a_wall_more_than_160_pixels_away() {
    assert_eq!(
        first_dot(&from(1040.0), 1270.0, 500.0),
        "face true, play walk true, move 1200 0 1.455"
    );
    assert_eq!(
        first_dot(&from(1039.5), 1270.0, 500.0),
        "face true, play run true, move 1200 0 0.535"
    );
}

#[test]
fn a_run_to_the_wall_that_stops_at_a_step_is_sent_again_for_each_dot() {
    let step_at_the_wall = Field {
        floors: vec![
            floor(0.0, 1199.0, 0.0, 600.0),
            floor(1199.0, 1300.0, 50.0, 650.0),
        ],
        ..field2()
    };
    let mut cat = game(&step_at_the_wall);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2000.0),
        "face true, play run true, move 1199 0 0.663"
    );
    assert_eq!(
        dot(&mut cat, 1280.0, 500.0, 2300.0),
        "stop run, play walk true, move 1199 0 0.991"
    );
}

#[test]
fn a_chase_that_ends_at_the_wall_stops_before_the_climb() {
    let mut cat = game(&field2());
    dot(&mut cat, 1255.0, 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2665.0),
        "stop run, move 1199 0 0, wall right, play climb true, climb 130 1.444"
    );
}

#[test]
fn a_cat_crouched_at_the_wall_stands_up_to_climb() {
    let mut cat = game(&from(1200.0));
    dot(&mut cat, 1180.0, 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2100.0),
        "face true, move 1200 0 0, wall right, pose stand true, play climb true, climb 130 1.444"
    );
}

#[test]
fn the_climb_stops_at_a_low_ceiling_and_never_goes_under_the_floor() {
    assert_eq!(
        first_dot(&shelf(1590.0, 100.0, 200.0), 1460.0, 403.0),
        "face true, wall right, play climb true, climb 200 1.111"
    );
    let mut high_up = game(&shelf(1590.0, 420.0, 1000.0));
    assert_eq!(
        dot(&mut high_up, 1460.0, 431.0, 2000.0),
        "face true, wall right"
    );
    assert_eq!(high_up.catches(), 1);
}

#[test]
fn a_climb_is_aimed_again_when_the_dot_moves_by_four_pixels() {
    let mut cat = on_the_ledge_after(400.0);
    assert_eq!(dot(&mut cat, 1460.0, 403.0, 2100.0), "");
    assert_eq!(dot(&mut cat, 1460.0, 404.0, 2200.0), "climb 374 0.622");
}

#[test]
fn a_climb_aimed_again_starts_from_where_the_cat_is() {
    let mut cat = on_the_ledge_after(400.0);
    assert_eq!(dot(&mut cat, 1460.0, 420.0, 2300.0), "climb 390 0.7");
    assert_eq!(dot(&mut cat, 1460.0, 440.0, 2500.0), "climb 410 0.722");
    let mut after_a_leap_of_luck = on_the_ledge_after(400.0);
    wait(&mut after_a_leap_of_luck, 9600.0);
    assert_eq!(
        dot(&mut after_a_leap_of_luck, 1460.0, 420.0, 9600.0),
        "climb 390 0.718"
    );
}

#[test]
fn a_clinging_cat_climbs_again_when_the_dot_moves_by_two_pixels() {
    let mut cat = on_the_ledge_after(400.0);
    wait(&mut cat, 2850.0);
    assert_eq!(
        dot(&mut cat, 1460.0, 402.0, 2850.0),
        "play climb true, climb 372 0.022"
    );
    let mut down = on_the_ledge_after(400.0);
    wait(&mut down, 2850.0);
    assert_eq!(dot(&mut down, 1460.0, 399.0, 2850.0), "");
    assert_eq!(
        dot(&mut down, 1460.0, 398.0, 2850.0),
        "play climb true, climb 368 0.022"
    );
}

#[test]
fn from_the_wall_the_cat_catches_a_dot_up_to_60_pixels_above_or_under_it() {
    for (ground, y, catches) in [
        (300.0, 490.0, 1),
        (300.0, 491.0, 0),
        (420.0, 360.0, 1),
        (420.0, 359.0, 0),
    ] {
        let mut cat = game(&shelf(1590.0, ground, 1000.0));
        dot(&mut cat, 1460.0, y, 2000.0);
        wait(&mut cat, 3600.0);
        assert_eq!(cat.catches(), catches, "dot at {y}");
    }
}

#[test]
fn from_the_wall_a_caught_dot_counts_again_past_15_pixels_on_any_side() {
    for (x, near, beyond) in [(1460.0, 1475.0, 1476.0), (1476.0, 1461.0, 1460.0)] {
        let mut across = game(&shelf(1590.0, 300.0, 1000.0));
        dot(&mut across, x, 400.0, 2000.0);
        wait(&mut across, 2850.0);
        dot(&mut across, near, 400.0, 2850.0);
        assert_eq!(across.catches(), 1, "from {x} to {near}");
        dot(&mut across, beyond, 400.0, 2850.0);
        assert_eq!(across.catches(), 2, "from {x} to {beyond}");
    }
    for (near, beyond) in [(415.0, 416.0), (385.0, 384.0)] {
        let mut along = on_the_ledge_after(400.0);
        wait(&mut along, 2850.0);
        dot(&mut along, 1460.0, near, 2850.0);
        wait(&mut along, 3050.0);
        assert_eq!(along.catches(), 1, "from 400 to {near}");
        dot(&mut along, 1460.0, beyond, 3050.0);
        assert_eq!(along.catches(), 2, "from 400 to {beyond}");
    }
}

#[test]
fn a_slide_that_starts_in_mid_climb_drops_the_rest_of_the_climb() {
    let mut cat = on_the_ledge_after(400.0);
    assert_eq!(dot(&mut cat, 1460.0, 348.0, 2200.0), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 2550.0));
    assert_eq!(told(&wait(&mut cat, 2600.0)), "stop climb, climb 300 0.5");
    assert_eq!(cat.next_deadline(), Some(T0 + 3050.0));
}

#[test]
fn a_dot_lost_during_the_slide_ends_it_with_a_leap_down() {
    let mut cat = high_at_the_right_edge(&from(1200.0));
    wait(&mut cat, 3900.0);
    assert_eq!(
        told(&laser_paths::dot(&mut cat, None, 0.0, 3900.0)),
        "wall null, leap 1200 0 0.3 0"
    );
    assert_eq!(told(&wait(&mut cat, 4400.0)), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 32_000.0));
}

#[test]
fn after_the_slide_a_dot_waits_until_the_cat_is_back_on_its_feet() {
    let slid = || {
        let mut cat = high_at_the_right_edge(&from(1200.0));
        assert_eq!(
            told(&wait(&mut cat, 4400.0)),
            "stop climb, climb 0 0.5, wall null"
        );
        cat
    };
    let mut given = slid();
    assert_eq!(dot(&mut given, 700.0, 0.0, 4400.0), "");
    assert_eq!(given.next_deadline(), Some(1_800_000_004_794.444_3));
    assert_eq!(
        told(&wait(&mut given, 4900.0)),
        "face false, play run true, move 750 0 1.5"
    );
    let mut lost = slid();
    assert_eq!(told(&laser_paths::dot(&mut lost, None, 0.0, 4400.0)), "");
    assert_eq!(lost.next_deadline(), Some(1_800_000_004_794.444_3));
    assert_eq!(told(&wait(&mut lost, 4900.0)), "");
    assert_eq!(lost.next_deadline(), Some(T0 + 32_000.0));
}

#[test]
fn a_clinging_cat_comes_down_when_the_dot_goes_low_or_leaves_the_edge() {
    for (x, y) in [(700.0, 0.0), (900.0, 500.0)] {
        let mut cat = high_at_the_right_edge(&from(1200.0));
        wait(&mut cat, 3600.0);
        assert_eq!(dot(&mut cat, x, y, 3600.0), "wall null, leap 1200 0 0.3 0");
    }
}

#[test]
fn a_dot_lost_during_the_fall_from_the_wall_lets_the_fall_end() {
    let mut cat = high_at_the_right_edge(&from(1200.0));
    assert_eq!(dot(&mut cat, 700.0, 0.0, 2500.0), LET_GO);
    assert_eq!(told(&laser_paths::dot(&mut cat, None, 0.0, 2600.0)), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 2800.0));
    assert_eq!(told(&wait(&mut cat, 2900.0)), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 32_500.0));
}

#[test]
fn a_game_stopped_during_a_fall_from_the_wall_still_brings_the_cat_down() {
    for lost in [3000.0, 3900.0] {
        let mut cat = high_at_the_right_edge(&from(1200.0));
        wait(&mut cat, lost);
        laser_paths::dot(&mut cat, None, 0.0, lost);
        assert_eq!(
            told(&end(&mut cat, lost + 100.0)),
            "leap 1200 0 0.3 0, played 0 1200, face false, pose sit false",
            "dot lost at {lost}"
        );
    }
}

#[test]
fn heights_between_two_pixels_are_rounded_on_the_way_to_the_wall_and_on_it() {
    let half = |x| shelf(x, 300.4, 1000.0);
    let mut walking = game(&half(1550.0));
    assert_eq!(
        dot(&mut walking, 1460.0, 400.0, 2000.0),
        "face true, play walk true, move 1590 300 0.364"
    );
    assert_eq!(
        dot(&mut walking, 1400.0, 500.0, 2200.0),
        "stop walk, move 1572 300 0, pose curious true, face false"
    );
    let mut sliding = game(&half(1590.0));
    assert_eq!(
        dot(&mut sliding, 1460.0, 400.4, 2000.0),
        "face true, wall right, play climb true, climb 370 0.778"
    );
    assert_eq!(
        told(&wait(&mut sliding, 3200.0)),
        "stop climb, climb 300 0.5"
    );
    let mut falling = game(&half(1590.0));
    dot(&mut falling, 1460.0, 400.0, 2000.0);
    assert_eq!(
        told(&laser_paths::dot(&mut falling, None, 0.0, 2500.0)),
        "wall null, stop climb, leap 1590 300 0.3 0"
    );
    let mut stopped = game(&half(1590.0));
    dot(&mut stopped, 1460.0, 400.0, 2000.0);
    assert_eq!(
        told(&end(&mut stopped, 2500.0)),
        "wall null, leap 1590 300 0.3 0, played 0 1590, face false, stop climb, pose sit false"
    );
}

#[test]
fn a_cat_rounded_past_an_end_of_its_run_comes_back_to_it_on_the_way_down() {
    for (x, near, high, low, back) in [
        (
            1199.5,
            1180.0,
            1270.0,
            700.0,
            "face false, play run true, move 750 0 1.498",
        ),
        (
            100.4,
            120.0,
            30.0,
            600.0,
            "face true, play run true, move 550 0 1.499",
        ),
    ] {
        let mut cat = game(&Field {
            min: 100.4,
            max: 1199.5,
            ..from(x)
        });
        dot(&mut cat, near, 0.0, 2000.0);
        dot(&mut cat, high, 500.0, 2100.0);
        dot(&mut cat, low, 0.0, 2200.0);
        assert_eq!(told(&wait(&mut cat, 2600.0)), back);
    }
}
