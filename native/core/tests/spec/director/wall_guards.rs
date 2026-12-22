use super::T0;
use super::laser::{base, field2, started_high};
use super::wall_paths::{ledge, lose, point, stop, wait};
use pacha_core::director::{Director, Field};
use pacha_core::yarn::Floor;
use serde_json::Value;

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

fn cat(field: &Field) -> Director {
    started_high(field, base())
}

fn dot(cat: &mut Director, x: f64, y: f64, after: f64) -> String {
    told(&point(cat, x, y, after))
}

fn first_dot(field: &Field, x: f64, y: f64) -> String {
    dot(&mut cat(field), x, y, 2000.0)
}

fn from(x: f64) -> Field {
    Field { x, ..field2() }
}

fn floor(left: f64, right: f64, ground: f64, top: f64) -> Floor {
    Floor {
        left,
        right,
        ground,
        top,
    }
}

fn shelf(x: f64, ground: f64, top: f64) -> Field {
    Field {
        x,
        floors: vec![
            floor(0.0, 1500.0, 0.0, 1000.0),
            floor(1500.0, 1600.0, ground, top),
        ],
        ..ledge()
    }
}

fn on_the_ledge_after(y: f64) -> Director {
    let mut cat = cat(&shelf(1590.0, 300.0, 1000.0));
    dot(&mut cat, 1460.0, y, 2000.0);
    cat
}

const WATCH_LEFT: &str = "pose curious 0.2 out, face false";
const WATCH_RIGHT: &str = "pose curious 0.2 out, face true";
const RUN_LEFT: &str = "face false, play run, move 100 0 3";
const RUN_RIGHT: &str = "face true, play run, move 1200 0 0.667";
const CLIMB: &str = "face true, wall right, play walk, climb 130 1.182";
const LET_GO: &str = "wall null, stop walk, leap 1200 0 0.3 0";

#[test]
fn a_high_dot_draws_the_cat_to_the_wall_up_to_150_pixels_from_the_edge() {
    assert_eq!(first_dot(&field2(), 1150.0, 500.0), RUN_RIGHT);
    assert_eq!(first_dot(&field2(), 1149.0, 500.0), WATCH_RIGHT);
    assert_eq!(first_dot(&field2(), 150.0, 500.0), RUN_LEFT);
    assert_eq!(first_dot(&field2(), 151.0, 500.0), WATCH_LEFT);
}

#[test]
fn a_high_dot_keeps_the_cat_on_its_wall_up_to_150_pixels_from_the_edge() {
    let mut right = cat(&from(1200.0));
    assert_eq!(dot(&mut right, 1270.0, 500.0, 2000.0), CLIMB);
    assert_eq!(dot(&mut right, 1150.0, 500.0, 2500.0), "");
    assert_eq!(dot(&mut right, 1149.0, 500.0, 2600.0), LET_GO);
    let mut left = cat(&from(100.0));
    assert_eq!(
        dot(&mut left, 30.0, 500.0, 2000.0),
        "face false, wall left, play walk, climb 130 1.182"
    );
    assert_eq!(dot(&mut left, 150.0, 500.0, 2500.0), "");
    assert_eq!(
        dot(&mut left, 151.0, 500.0, 2600.0),
        "wall null, stop walk, leap 100 0 0.3 0"
    );
}

#[test]
fn the_next_try_at_the_wall_comes_1500_ms_after_the_slide_to_the_millisecond() {
    let mut cat = cat(&from(1200.0));
    dot(&mut cat, 1270.0, 500.0, 2000.0);
    for due in [3182.0, 3532.0, 4032.0, 4282.0] {
        cat.tick(T0 + due);
    }
    assert_eq!(
        told(&wait(&mut cat, 5531.0)),
        "stop walk, climb 0 0.5, wall null, pose curious 0.2 out"
    );
    assert_eq!(dot(&mut cat, 1271.0, 500.0, 5531.0), "");
    assert_eq!(
        dot(&mut cat, 1272.0, 500.0, 5532.0),
        "pose stand 0.14 out, wall right, play walk, climb 130 1.182"
    );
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
        "face false, play walk, move 100 0 0.182"
    );
}

#[test]
fn a_dot_is_too_high_above_340_pixels() {
    assert_eq!(
        first_dot(&field2(), 650.0, 340.0),
        "face false, play run, move 700 0 1"
    );
    assert_eq!(first_dot(&field2(), 650.0, 341.0), WATCH_LEFT);
    let mut on_the_wall = cat(&from(1200.0));
    dot(&mut on_the_wall, 1270.0, 500.0, 2000.0);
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
        "face false, play run, move 700 200 1"
    );
    let mut on_the_wall = on_the_ledge_after(400.0);
    assert_eq!(
        dot(&mut on_the_wall, 1520.0, 500.0, 2100.0),
        "wall null, stop walk, leap 1590 300 0.3 0"
    );
}

#[test]
fn the_ceiling_above_the_dot_says_whether_it_is_too_high() {
    assert_eq!(
        first_dot(&shelf(1550.0, 100.0, 200.0), 1449.0, 300.0),
        "face false, play walk, move 1500 100 0.455"
    );
    let mut on_the_wall = cat(&shelf(1590.0, 300.0, 600.0));
    dot(&mut on_the_wall, 1460.0, 400.0, 2000.0);
    assert_eq!(
        dot(&mut on_the_wall, 1490.0, 340.0, 2100.0),
        "wall null, stop walk, leap 1590 300 0.3 0"
    );
}

#[test]
fn a_dot_above_the_ceiling_is_brought_down_to_it() {
    let short = Field {
        top: Some(300.0),
        ..field2()
    };
    assert_eq!(
        first_dot(&short, 650.0, 5000.0),
        "face false, play run, move 700 0 1"
    );
}

#[test]
fn a_dot_under_the_floor_is_brought_up_to_it() {
    let mut cat = cat(&field2());
    dot(&mut cat, 1010.0, 0.0, 2000.0);
    wait(&mut cat, 3500.0);
    assert_eq!(cat.catches(), 1);
    assert_eq!(dot(&mut cat, 1010.0, -50.0, 3500.0), "");
}

#[test]
fn without_a_ceiling_to_read_no_dot_is_too_high() {
    for top in [None, Some(f64::INFINITY)] {
        assert_eq!(
            first_dot(&Field { top, ..field2() }, 150.0, 500.0),
            "face false, play run, move 200 0 2.667"
        );
    }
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
        "face true, play run, move -100 0 2"
    );
    let edges = |edge| Field {
        left: edge,
        right: edge,
        ..field2()
    };
    assert_eq!(first_dot(&edges(None), 650.0, 500.0), WATCH_LEFT);
    assert_eq!(first_dot(&edges(Some(f64::NAN)), 130.0, 500.0), RUN_LEFT);
    assert_eq!(first_dot(&edges(Some(f64::NAN)), 1060.0, 500.0), RUN_RIGHT);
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
    let mut cat = cat(&field2());
    dot(&mut cat, 650.0, 590.0, 2000.0);
    wait(&mut cat, 6500.0);
    assert_eq!(dot(&mut cat, 600.0, 0.0, 6600.0), "");
    assert_eq!(cat.next_deadline(), Some(1_800_000_007_190.453_6));
}

#[test]
fn a_leap_of_luck_starts_from_the_floor_and_stays_under_the_ceiling_of_the_cat() {
    let mut cat = cat(&shelf(1550.0, 100.0, 200.0));
    assert_eq!(dot(&mut cat, 1300.0, 500.0, 2000.0), WATCH_LEFT);
    assert_eq!(
        told(&wait(&mut cat, 7000.0)),
        "pose stand 0.1 out, play pounce, leap 1550 100 0.75 100"
    );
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
        let mut cat = cat(&field);
        dot(&mut cat, 650.0, 590.0, 2000.0);
        cat.tick(T0 + 6441.0);
        cat.drain();
        assert_eq!(
            told(&stop(&mut cat, 6816.0)),
            format!("{down}played 0 1000, face false, pose sit 0.25 back")
        );
    }
}

#[test]
fn the_cat_walks_to_a_wall_two_pixels_away_and_climbs_one_closer() {
    assert_eq!(
        first_dot(&from(1198.0), 1270.0, 500.0),
        "face true, play walk, move 1200 0 0.018"
    );
    assert_eq!(first_dot(&from(1199.0), 1270.0, 500.0), CLIMB);
}

#[test]
fn the_cat_runs_to_a_wall_more_than_160_pixels_away() {
    assert_eq!(
        first_dot(&from(1040.0), 1270.0, 500.0),
        "face true, play walk, move 1200 0 1.455"
    );
    assert_eq!(
        first_dot(&from(1039.5), 1270.0, 500.0),
        "face true, play run, move 1200 0 0.535"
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
    let mut cat = cat(&step_at_the_wall);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2000.0),
        "face true, play run, move 1199 0 0.663"
    );
    assert_eq!(
        dot(&mut cat, 1280.0, 500.0, 2300.0),
        "stop run, play walk, move 1199 0 0.991"
    );
}

#[test]
fn a_cat_running_to_the_wall_walks_to_a_dot_close_by() {
    let mut cat = cat(&field2());
    assert_eq!(dot(&mut cat, 1270.0, 500.0, 2000.0), RUN_RIGHT);
    assert_eq!(
        dot(&mut cat, 1160.0, 0.0, 2100.0),
        "stop run, play walk, move 1110 0 0.727"
    );
}

#[test]
fn a_chase_that_ends_at_the_wall_stops_before_the_climb() {
    let mut cat = cat(&field2());
    dot(&mut cat, 1255.0, 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2665.0),
        "stop run, move 1199 0 0, wall right, play walk, climb 130 1.182"
    );
}

#[test]
fn a_cat_crouched_at_the_wall_stands_up_to_climb() {
    let mut cat = cat(&from(1200.0));
    dot(&mut cat, 1180.0, 0.0, 2000.0);
    assert_eq!(
        dot(&mut cat, 1270.0, 500.0, 2100.0),
        "face true, move 1200 0 0, wall right, pose stand 0.14 out, play walk, climb 130 1.182"
    );
}

#[test]
fn the_climb_stops_at_a_low_ceiling_and_never_goes_under_the_floor() {
    assert_eq!(
        first_dot(&shelf(1590.0, 100.0, 200.0), 1460.0, 403.0),
        "face true, wall right, play walk, climb 200 0.909"
    );
    let mut high_up = cat(&shelf(1590.0, 420.0, 1000.0));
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
    assert_eq!(dot(&mut cat, 1460.0, 404.0, 2200.0), "climb 374 0.473");
}

#[test]
fn a_climb_aimed_again_starts_from_where_the_cat_is() {
    let mut cat = on_the_ledge_after(400.0);
    assert_eq!(dot(&mut cat, 1460.0, 420.0, 2300.0), "climb 390 0.518");
    let mut after_a_leap_of_luck = on_the_ledge_after(400.0);
    wait(&mut after_a_leap_of_luck, 9200.0);
    assert_eq!(
        dot(&mut after_a_leap_of_luck, 1460.0, 420.0, 9200.0),
        "climb 390 0.545"
    );
}

#[test]
fn a_clinging_cat_climbs_again_when_the_dot_moves_by_two_pixels() {
    let mut cat = on_the_ledge_after(400.0);
    wait(&mut cat, 2700.0);
    assert_eq!(
        dot(&mut cat, 1460.0, 402.0, 2700.0),
        "play walk, climb 372 0.018"
    );
}

#[test]
fn from_the_wall_the_cat_catches_a_dot_up_to_60_pixels_away() {
    for (y, catches) in [(490.0, 1), (491.0, 0)] {
        let mut cat = on_the_ledge_after(y);
        wait(&mut cat, 3300.0);
        assert_eq!(cat.catches(), catches, "dot at {y}");
    }
}

#[test]
fn from_the_wall_a_caught_dot_counts_again_past_15_pixels() {
    let mut across = on_the_ledge_after(400.0);
    wait(&mut across, 2700.0);
    dot(&mut across, 1475.0, 400.0, 2700.0);
    assert_eq!(across.catches(), 1);
    dot(&mut across, 1476.0, 400.0, 2700.0);
    assert_eq!(across.catches(), 2);
    let mut upward = on_the_ledge_after(400.0);
    wait(&mut upward, 2700.0);
    dot(&mut upward, 1460.0, 415.0, 2700.0);
    wait(&mut upward, 2900.0);
    assert_eq!(upward.catches(), 1);
    dot(&mut upward, 1460.0, 416.0, 2900.0);
    assert_eq!(upward.catches(), 2);
}

#[test]
fn a_slide_that_starts_in_mid_climb_drops_the_rest_of_the_climb() {
    let mut cat = on_the_ledge_after(400.0);
    assert_eq!(dot(&mut cat, 1460.0, 352.0, 2200.0), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 2550.0));
    assert_eq!(told(&wait(&mut cat, 2600.0)), "stop walk, climb 300 0.5");
    assert_eq!(cat.next_deadline(), Some(T0 + 3050.0));
}

#[test]
fn a_dot_lost_during_the_slide_ends_it_with_a_leap_down() {
    let mut cat = cat(&from(1200.0));
    dot(&mut cat, 1270.0, 500.0, 2000.0);
    wait(&mut cat, 3600.0);
    assert_eq!(
        told(&lose(&mut cat, 3600.0)),
        "wall null, leap 1200 0 0.3 0"
    );
    assert_eq!(told(&wait(&mut cat, 4100.0)), "");
    assert_eq!(cat.next_deadline(), Some(T0 + 32_000.0));
}

#[test]
fn heights_between_two_pixels_are_rounded_on_the_wall() {
    let half = shelf(1590.0, 300.4, 1000.0);
    let mut sliding = cat(&half);
    assert_eq!(
        dot(&mut sliding, 1460.0, 400.4, 2000.0),
        "face true, wall right, play walk, climb 370 0.636"
    );
    assert_eq!(
        told(&wait(&mut sliding, 3000.0)),
        "stop walk, climb 300 0.5"
    );
    let mut stopped = cat(&half);
    dot(&mut stopped, 1460.0, 400.0, 2000.0);
    assert_eq!(
        told(&stop(&mut stopped, 2500.0)),
        "wall null, leap 1590 300 0.3 0, played 0 1590, face false, stop walk, pose sit 0.25 back"
    );
}

#[test]
fn a_cat_rounded_past_the_end_of_its_run_comes_back_to_it_on_the_way_down() {
    let half = Field {
        min: 100.5,
        max: 1199.5,
        ..from(1199.5)
    };
    let mut cat = cat(&half);
    dot(&mut cat, 1180.0, 0.0, 2000.0);
    dot(&mut cat, 1270.0, 500.0, 2100.0);
    assert_eq!(dot(&mut cat, 700.0, 0.0, 2200.0), LET_GO);
    assert_eq!(
        told(&wait(&mut cat, 2600.0)),
        "play turn, face false, play run, move 750 0 1.498"
    );
}
