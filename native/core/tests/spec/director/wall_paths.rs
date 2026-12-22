use super::laser::{base, field2, started_high};
use super::{T0, advance, drain};
use pacha_core::director::{Attitude, Director, Field};
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

fn far() -> Field {
    Field {
        x: 300.0,
        ..field2()
    }
}

pub(super) fn ledge() -> Field {
    Field {
        min: 50.0,
        max: 1590.0,
        top: Some(1000.0),
        right: Some(1600.0),
        floors: vec![
            Floor {
                left: 0.0,
                right: 1500.0,
                ground: 0.0,
                top: 1000.0,
            },
            Floor {
                left: 1500.0,
                right: 1600.0,
                ground: 300.0,
                top: 1000.0,
            },
        ],
        ..field2()
    }
}

pub(super) fn point(director: &mut Director, x: f64, y: f64, after: f64) -> Value {
    director.pointer(Some(x), Some(y), T0 + after);
    json!(drain(director))
}

pub(super) fn lose(director: &mut Director, after: f64) -> Value {
    director.pointer(None, None, T0 + after);
    json!(drain(director))
}

pub(super) fn wait(director: &mut Director, after: f64) -> Value {
    json!(advance(director, T0 + after))
}

pub(super) fn stop(director: &mut Director, after: f64) -> Value {
    director.play(false, None, T0 + after);
    json!(drain(director))
}

fn high_at_the_right_edge(field: &Field) -> Director {
    let mut director = started_high(field, base());
    point(&mut director, 1270.0, 500.0, 2000.0);
    director
}

fn high_above_the_ledge() -> Director {
    let mut director = started_high(&ledge(), base());
    point(&mut director, 1460.0, 400.0, 2000.0);
    director
}

#[test]
fn a_slide_puts_off_the_next_try_at_the_wall() {
    let mut director = high_at_the_right_edge(&field2());
    assert_eq!(
        wait(&mut director, 5500.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "wall", "side": "right"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 130, "seconds": 1.182},
            {"type": "stop", "name": "walk"},
            {"type": "climb", "y": 0, "seconds": 0.5},
            {"type": "wall", "side": null},
            {"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}
        ])
    );
    assert_eq!(point(&mut director, 1275.0, 505.0, 5500.0), json!([]));
    assert_eq!(point(&mut director, 1280.0, 510.0, 6100.0), json!([]));
    assert_eq!(director.next_deadline(), Some(1_800_000_009_388.938_5));
    assert_eq!(
        point(&mut director, 1270.0, 500.0, 6300.0),
        json!([
            {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"},
            {"type": "wall", "side": "right"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 130, "seconds": 1.182}
        ])
    );
}

#[test]
fn a_dot_moved_along_the_same_edge_leaves_the_run_to_the_wall_alone() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(point(&mut director, 1280.0, 520.0, 2500.0), json!([]));
    assert_eq!(director.next_deadline(), Some(T0 + 5000.0));
}

#[test]
fn a_chase_toward_the_edge_is_sent_again_once_it_becomes_a_run_to_the_wall() {
    let mut director = started_high(&far(), base());
    assert_eq!(
        point(&mut director, 1250.0, 300.0, 2000.0),
        json!([{"type": "face", "right": true}, {"type": "play", "name": "run"}, {"type": "move", "x": 1200, "y": 0, "seconds": 3}])
    );
    assert_eq!(
        point(&mut director, 1270.0, 500.0, 2500.0),
        json!([{"type": "move", "x": 1200, "y": 0, "seconds": 2.5}])
    );
}

#[test]
fn a_reachable_dot_turns_the_run_to_the_wall_into_a_chase() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(
        point(&mut director, 1250.0, 300.0, 2600.0),
        json!([{"type": "move", "x": 1200, "y": 0, "seconds": 2.4}])
    );
    assert_eq!(
        lose(&mut director, 2700.0),
        json!([{"type": "stop", "name": "run"}, {"type": "move", "x": 510, "y": 0, "seconds": 0}])
    );
}

#[test]
fn a_dot_high_at_the_left_edge_is_climbed_after_on_the_left_wall() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(
        point(&mut director, 50.0, 500.0, 2700.0),
        json!([{"type": "play", "name": "turn"}, {"type": "face", "right": false}, {"type": "move", "x": 100, "y": 0, "seconds": 1.367}])
    );
    assert_eq!(point(&mut director, 60.0, 480.0, 2800.0), json!([]));
    assert_eq!(
        wait(&mut director, 4500.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "wall", "side": "left"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 130, "seconds": 1.182}
        ])
    );
    assert_eq!(point(&mut director, 70.0, 490.0, 4500.0), json!([]));
    assert_eq!(director.next_deadline(), Some(1_800_000_005_248.484_9));
}

#[test]
fn a_dot_within_reach_ends_the_run_to_the_wall_in_a_crouch() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(
        point(&mut director, 520.0, 0.0, 2600.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "move", "x": 480, "y": 0, "seconds": 0},
            {"type": "pose", "name": "crouch", "seconds": 0.16, "ease": "out"}
        ])
    );
    assert_eq!(director.next_deadline(), Some(T0 + 2780.0));
}

#[test]
fn a_dot_that_barely_moves_leaves_the_climb_alone() {
    let mut director = high_above_the_ledge();
    assert_eq!(
        wait(&mut director, 5000.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "leap", "x": 1515, "y": 300, "seconds": 0.45, "peak": 15},
            {"type": "play", "name": "walk"},
            {"type": "move", "x": 1590, "y": 300, "seconds": 0.682},
            {"type": "stop", "name": "walk"},
            {"type": "wall", "side": "right"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 370, "seconds": 0.636}
        ])
    );
    assert_eq!(point(&mut director, 1462.0, 402.0, 5000.0), json!([]));
    assert_eq!(director.next_deadline(), Some(1_800_000_005_434.848_4));
}

#[test]
fn the_cat_on_the_wall_catches_each_new_dot_within_reach_even_without_moving() {
    let mut director = high_above_the_ledge();
    wait(&mut director, 5500.0);
    assert_eq!(director.catches(), 1);
    assert_eq!(point(&mut director, 1458.0, 401.0, 5500.0), json!([]));
    assert_eq!(director.catches(), 1);
    assert_eq!(director.next_deadline(), Some(1_800_000_005_784.848_4));
    assert_eq!(
        point(&mut director, 1455.0, 431.0, 5520.0),
        json!([{"type": "play", "name": "walk"}, {"type": "climb", "y": 401, "seconds": 0.282}])
    );
    assert_eq!(
        wait(&mut director, 5850.0),
        json!([{"type": "stop", "name": "walk"}])
    );
    assert_eq!(director.catches(), 2);
    assert_eq!(point(&mut director, 1475.0, 432.0, 5850.0), json!([]));
    assert_eq!(director.catches(), 3);
}

#[test]
fn a_dot_given_after_the_clock_went_back_does_not_bring_the_slide_forward() {
    let mut director = high_above_the_ledge();
    wait(&mut director, 5400.0);
    director.tick(T0 + 5500.0);
    assert_eq!(
        json!(drain(&mut director)),
        json!([{"type": "stop", "name": "walk"}])
    );
    assert_eq!(point(&mut director, 1458.0, 401.0, 5450.0), json!([]));
    assert_eq!(director.next_deadline(), Some(T0 + 5850.0));
}

#[test]
fn a_high_dot_out_of_the_edge_zone_brings_the_cat_down_to_watch_it() {
    let mut director = high_at_the_right_edge(&field2());
    wait(&mut director, 3000.0);
    assert_eq!(
        point(&mut director, 900.0, 500.0, 3000.0),
        json!([
            {"type": "wall", "side": null},
            {"type": "stop", "name": "walk"},
            {"type": "leap", "x": 1200, "y": 0, "seconds": 0.3, "peak": 0}
        ])
    );
    assert_eq!(
        wait(&mut director, 3300.0),
        json!([
            {"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"},
            {"type": "play", "name": "turn"},
            {"type": "face", "right": false}
        ])
    );
}

#[test]
fn a_high_dot_at_the_other_edge_brings_the_cat_down_then_to_the_other_wall() {
    let mut director = high_at_the_right_edge(&field2());
    wait(&mut director, 3000.0);
    assert_eq!(
        point(&mut director, 50.0, 500.0, 3000.0),
        json!([
            {"type": "wall", "side": null},
            {"type": "stop", "name": "walk"},
            {"type": "leap", "x": 1200, "y": 0, "seconds": 0.3, "peak": 0}
        ])
    );
    assert_eq!(
        wait(&mut director, 7000.0),
        json!([
            {"type": "play", "name": "turn"},
            {"type": "face", "right": false},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 100, "y": 0, "seconds": 3.667},
            {"type": "stop", "name": "run"},
            {"type": "wall", "side": "left"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 130, "seconds": 1.182}
        ])
    );
}

#[test]
fn a_dot_lost_during_the_climb_brings_the_cat_down() {
    let mut director = high_at_the_right_edge(&field2());
    wait(&mut director, 3000.0);
    assert_eq!(
        lose(&mut director, 3000.0),
        json!([
            {"type": "wall", "side": null},
            {"type": "stop", "name": "walk"},
            {"type": "leap", "x": 1200, "y": 0, "seconds": 0.3, "peak": 0}
        ])
    );
    assert_eq!(wait(&mut director, 3300.0), json!([]));
    assert_eq!(director.next_deadline(), Some(T0 + 32_000.0));
}

#[test]
fn a_dot_lost_by_a_clinging_cat_then_back_during_its_fall_is_not_chased_at_the_landing() {
    let mut director = high_at_the_right_edge(&field2());
    wait(&mut director, 3900.0);
    assert_eq!(
        lose(&mut director, 3900.0),
        json!([{"type": "wall", "side": null}, {"type": "leap", "x": 1200, "y": 0, "seconds": 0.3, "peak": 0}])
    );
    assert_eq!(point(&mut director, 700.0, 0.0, 4000.0), json!([]));
    assert_eq!(wait(&mut director, 4300.0), json!([]));
    assert_eq!(director.next_deadline(), Some(T0 + 34_000.0));
}

#[test]
fn a_dot_lost_during_the_watch_ends_it() {
    let mut director = started_high(&field2(), base());
    assert_eq!(
        point(&mut director, 650.0, 590.0, 2000.0),
        json!([{"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}, {"type": "face", "right": false}])
    );
    assert_eq!(
        lose(&mut director, 4000.0),
        json!([{"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"}])
    );
    assert_eq!(director.next_deadline(), Some(T0 + 32_000.0));
}

#[test]
fn a_game_stopped_at_the_very_end_of_the_slide_still_brings_the_cat_down() {
    let mut director = high_at_the_right_edge(&field2());
    wait(&mut director, 4697.0);
    assert_eq!(
        stop(&mut director, 4697.0),
        json!([
            {"type": "wall", "side": null},
            {"type": "leap", "x": 1200, "y": 0, "seconds": 0.3, "peak": 0},
            {"type": "played", "catches": 0, "x": 1200},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn a_game_stopped_on_a_wall_above_a_high_floor_brings_the_cat_down_to_that_floor() {
    let mut director = high_above_the_ledge();
    wait(&mut director, 5500.0);
    assert_eq!(
        stop(&mut director, 5500.0),
        json!([
            {"type": "wall", "side": null},
            {"type": "leap", "x": 1590, "y": 300, "seconds": 0.3, "peak": 0},
            {"type": "played", "catches": 1, "x": 1590},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn a_crouched_cat_stays_put_to_watch_a_dot_gone_too_high() {
    let mut director = started_high(&field2(), base());
    point(&mut director, 700.0, 0.0, 2000.0);
    wait(&mut director, 3000.0);
    assert_eq!(
        point(&mut director, 650.0, 590.0, 3000.0),
        json!([{"type": "move", "x": 750, "y": 0, "seconds": 0}, {"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}])
    );
}

#[test]
fn a_running_cat_stops_to_watch_a_dot_gone_too_high() {
    let mut director = started_high(&field2(), base());
    point(&mut director, 300.0, 0.0, 2000.0);
    assert_eq!(
        point(&mut director, 650.0, 590.0, 2150.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "move", "x": 955, "y": 0, "seconds": 0},
            {"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}
        ])
    );
}

#[test]
fn a_cat_running_to_the_wall_stops_to_watch_a_high_dot_gone_from_the_edge() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(
        point(&mut director, 650.0, 590.0, 2600.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "move", "x": 480, "y": 0, "seconds": 0},
            {"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}
        ])
    );
}

#[test]
fn the_watching_cat_leaps_as_high_as_it_can_then_watches_and_leaps_again() {
    let mut director = started_high(&field2(), base());
    point(&mut director, 650.0, 590.0, 2000.0);
    let luck = json!([
        {"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"},
        {"type": "play", "name": "pounce"},
        {"type": "leap", "x": 1000, "y": 0, "seconds": 0.75, "peak": 340}
    ]);
    assert_eq!(director.next_deadline(), Some(1_800_000_006_440.453_6));
    assert_eq!(wait(&mut director, 6500.0), luck);
    assert_eq!(
        wait(&mut director, 7200.0),
        json!([{"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}])
    );
    assert_eq!(director.next_deadline(), Some(1_800_000_010_267.777_8));
    assert_eq!(wait(&mut director, 10_300.0), luck);
}

#[test]
fn a_reachable_dot_makes_the_watching_cat_stand_up_and_run() {
    let mut director = started_high(&field2(), base());
    point(&mut director, 650.0, 590.0, 2000.0);
    assert_eq!(
        point(&mut director, 600.0, 0.0, 4000.0),
        json!([
            {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 650, "y": 0, "seconds": 1.167}
        ])
    );
}

#[test]
fn a_dot_out_of_reach_at_the_end_of_the_run_to_the_wall_stops_it() {
    let mut director = high_at_the_right_edge(&field2());
    assert_eq!(
        point(&mut director, 1340.0, 0.0, 2665.0),
        json!([{"type": "stop", "name": "run"}, {"type": "move", "x": 1199, "y": 0, "seconds": 0}])
    );
    assert_eq!(director.next_deadline(), Some(T0 + 32_665.0));
}

#[test]
fn a_cat_almost_at_the_wall_stops_before_it_climbs() {
    let mut director = high_at_the_right_edge(&field2());
    assert_eq!(
        point(&mut director, 1280.0, 520.0, 2665.0),
        json!([
            {"type": "stop", "name": "run"},
            {"type": "move", "x": 1199, "y": 0, "seconds": 0},
            {"type": "wall", "side": "right"},
            {"type": "play", "name": "walk"},
            {"type": "climb", "y": 130, "seconds": 1.182}
        ])
    );
}

#[test]
fn a_dot_lost_during_the_run_to_the_wall_lets_the_run_end() {
    let mut director = high_at_the_right_edge(&far());
    assert_eq!(lose(&mut director, 2600.0), json!([]));
    assert_eq!(
        wait(&mut director, 5100.0),
        json!([{"type": "stop", "name": "run"}])
    );
}
