use super::{NOTHING, T0, drain, named, working};
use pacha_core::director::{
    Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Field, Life,
};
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
