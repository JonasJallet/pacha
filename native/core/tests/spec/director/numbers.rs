use super::yarn_game::stepped;
use super::{NOTHING, T0, drain, named, working};
use pacha_core::director::{
    Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Field, Life, YarnPoints,
};
use pacha_core::yarn::Floor;
use serde_json::json;

fn laser_director() -> Director {
    Director::new(
        DirectorSettings {
            life: Life::Frozen,
            ..DirectorSettings::default()
        },
        3,
        false,
    )
}

fn ground_field(x: f64, min: f64, max: f64) -> Field {
    Field {
        x,
        min,
        max,
        scale: 0.5,
        top: None,
        left: None,
        right: None,
        floors: Vec::new(),
        yarn_points: None,
    }
}

fn landing_field() -> Field {
    Field {
        top: Some(600.0),
        left: Some(0.0),
        right: Some(2000.0),
        ..ground_field(700.0, 100.0, 1880.0)
    }
}

#[test]
fn a_bubble_at_an_unreadable_time_stays_silent_then_meows_like_javascript() {
    let mut director = Director::new(
        DirectorSettings {
            life: Life::Lively,
            doze_ms: 20_000.0,
            ..DirectorSettings::default()
        },
        7,
        false,
    );
    let permission = |id| Cue {
        id,
        kind: CueKind::Permission,
        mood: CueMood::Waiting,
    };
    director.bubble(&permission(1), f64::NAN);
    assert_eq!(named(&drain(&mut director), "sound"), NOTHING);
    director.bubble(&permission(2), T0 + 10_000.0);
    assert_eq!(named(&drain(&mut director), "sound"), ["meow"]);
}

#[test]
fn a_run_ends_at_a_fractional_deadline() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(
        true,
        Some(&ground_field(1000.0, 100.0, 1200.0)),
        T0 + 1000.0,
    );
    director.drain();
    director.pointer(Some(400.0), Some(0.0), T0 + 2000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "face", "right": false}, {"type": "play", "name": "run"}, {"type": "move", "x": 450, "y": 0, "seconds": 1.833}])
    );
    assert_eq!(
        director.next_deadline(),
        Some(T0 + 2000.0 + 1100.0 / 600.0 * 1000.0)
    );
    assert_eq!(director.next_deadline(), Some(1_800_000_003_833.333_3));
}

#[test]
fn a_game_left_of_zero_rounds_its_halves_up() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(
        true,
        Some(&ground_field(-1001.5, -1500.0, 0.0)),
        T0 + 1000.0,
    );
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "playing"}, {"type": "pose", "name": "stand", "seconds": 0.22, "ease": "out"}])
    );
    director.play(false, None, T0 + 1000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([
            {"type": "played", "catches": 0, "x": -1001},
            {"type": "face", "right": false},
            {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}
        ])
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.catches(), 0);
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn the_laser_chase_target_rounds_halves_up() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(
        true,
        Some(&ground_field(-1001.5, -1500.0, 0.0)),
        T0 + 1000.0,
    );
    director.drain();
    director.pointer(Some(-700.5), Some(0.0), T0 + 2000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "face", "right": true}, {"type": "play", "name": "run"}, {"type": "move", "x": -750, "y": 0, "seconds": 0.838}])
    );
}

#[test]
fn a_dot_too_high_at_an_unreadable_time_is_watched_like_javascript() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(
        true,
        Some(&Field {
            top: Some(600.0),
            left: Some(0.0),
            right: Some(1300.0),
            ..ground_field(1000.0, 100.0, 1200.0)
        }),
        T0 + 1000.0,
    );
    director.drain();
    director.pointer(Some(1270.0), Some(500.0), f64::NAN);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "pose", "name": "curious", "seconds": 0.2, "ease": "out"}, {"type": "face", "right": true}])
    );
    assert!(director.next_deadline().is_some_and(f64::is_nan));
    director.pointer(Some(1270.0), Some(500.0), T0 + 4000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"}, {"type": "play", "name": "run"}, {"type": "move", "x": 1200, "y": 0, "seconds": 0.667}])
    );
}

#[test]
fn a_game_stopped_while_landing_forgets_its_pending_moves() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.carry(true, T0 + 100.0);
    director.carry(false, T0 + 200.0);
    director.play(true, Some(&landing_field()), T0 + 210.0);
    assert_eq!(director.attitude(), Some(Attitude::Landed));
    director.pointer(Some(765.0), Some(0.0), T0 + 210.0);
    director.play(false, None, T0 + 220.0);
    director.drain();
    assert_eq!(director.next_deadline(), Some(T0 + 450.0));
    director.play(true, Some(&landing_field()), T0 + 230.0);
    director.pointer(Some(740.0), Some(0.0), T0 + 230.0);
    director.pointer(Some(800.0), Some(0.0), T0 + 240.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "playing"}])
    );
    assert_eq!(director.next_deadline(), Some(T0 + 410.0));
    director.tick(T0 + 410.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "play", "name": "wiggle"}])
    );
    assert_eq!(director.next_deadline(), Some(T0 + 450.0));
    director.play(false, None, T0 + 420.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "played", "catches": 0, "x": 700}, {"type": "face", "right": false}])
    );
    director.tick(T0 + 450.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "stop", "name": "walk"}, {"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}])
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn a_yarn_stopped_under_an_endless_landing_forgets_its_pending_moves() {
    let mut director = Director::new(
        DirectorSettings {
            life: Life::Frozen,
            ..DirectorSettings::default()
        },
        2,
        false,
    );
    let flat = Field {
        floors: vec![Floor {
            left: 0.0,
            right: 2000.0,
            ground: 0.0,
            top: 600.0,
        }],
        yarn_points: Some(YarnPoints {
            near: [-60.0, 40.0],
            far: [-66.0, 44.0],
            belly: [-70.0, 0.0],
        }),
        ..landing_field()
    };
    director.view(&working(), T0);
    director.carry(true, T0 + 1000.0);
    director.carry(false, f64::NAN);
    director.yarn(true, Some(&flat), T0 + 2000.0);
    director.drain();
    director.tick(T0 + 2300.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([
            {"type": "pose", "name": "stand", "seconds": 0.14, "ease": "out"},
            {"type": "face", "right": true},
            {"type": "play", "name": "run"},
            {"type": "move", "x": 931, "y": 0, "seconds": 0.77}
        ])
    );
    director.tick(T0 + 3070.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "stop", "name": "run"}, {"type": "pose", "name": "crouch", "seconds": 0.16, "ease": "out"}])
    );
    director.yarn(false, None, T0 + 3100.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "yarnPlayed", "x": 931}, {"type": "face", "right": false}])
    );
    director.tick(T0 + 3250.0);
    assert_eq!(drain(&mut director), Vec::<serde_json::Value>::new());
    director.tick(T0 + 3870.0);
    assert_eq!(drain(&mut director), Vec::<serde_json::Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Landed));
    assert!(!director.yarning());
}

#[test]
fn a_point_on_the_edge_between_two_floors_belongs_to_the_right_one() {
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(
        true,
        Some(&Field {
            x: 1000.0,
            ..stepped()
        }),
        T0 + 1000.0,
    );
    director.drain();
    director.pointer(Some(1500.0), Some(48.0), T0 + 2000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "face", "right": true}, {"type": "play", "name": "run"}, {"type": "move", "x": 1450, "y": 48, "seconds": 1.5}])
    );
}

#[test]
fn a_leftward_run_over_two_steps_takes_the_nearest_first() {
    let three = Field {
        top: Some(700.0),
        left: Some(0.0),
        right: Some(1600.0),
        floors: vec![
            Floor {
                left: 0.0,
                right: 600.0,
                ground: 0.0,
                top: 700.0,
            },
            Floor {
                left: 600.0,
                right: 1000.0,
                ground: 100.0,
                top: 800.0,
            },
            Floor {
                left: 1000.0,
                right: 1600.0,
                ground: 200.0,
                top: 900.0,
            },
        ],
        ..ground_field(1400.0, 50.0, 1500.0)
    };
    let mut director = laser_director();
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&three), T0 + 1000.0);
    director.drain();
    director.pointer(Some(100.0), Some(0.0), T0 + 2000.0);
    assert_eq!(
        serde_json::to_value(director.drain()).unwrap(),
        json!([{"type": "face", "right": false}, {"type": "play", "name": "run"}, {"type": "move", "x": 1000, "y": 200, "seconds": 1.333}])
    );
}
