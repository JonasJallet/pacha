mod chase;
mod floors;
mod interruptions;
mod leaps;

use crate::director::{T0, of, working};
use pacha_core::director::{Director, DirectorSettings, Field, Life};
use pacha_core::yarn::Floor;
use serde_json::Value;

pub(super) fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Frozen,
        doze_ms: 20_000.0,
        play_idle_stop_ms: 30_000.0,
        play_max_ms: 120_000.0,
        ..DirectorSettings::default()
    }
}

pub(super) fn new_director(settings: DirectorSettings) -> Director {
    Director::new(settings, 3, false)
}

pub(super) fn field() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: None,
        left: None,
        right: None,
        floors: Vec::new(),
        yarn_points: None,
    }
}

pub(super) fn started(settings: DirectorSettings) -> Director {
    let mut director = new_director(settings);
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    director
}

pub(super) fn field2() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: Some(600.0),
        left: Some(0.0),
        right: Some(1300.0),
        floors: Vec::new(),
        yarn_points: None,
    }
}

pub(super) fn started_high(field: &Field, settings: DirectorSettings) -> Director {
    let mut director = new_director(settings);
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(field), T0 + 1000.0);
    director.drain();
    director
}

fn sides(commands: &[Value]) -> Vec<Value> {
    of(commands, "wall")
        .into_iter()
        .map(|command| command.get("side").cloned().unwrap_or_default())
        .collect()
}

const CLIMB_LIMIT: f64 = 130.0;

pub(super) fn steps() -> Field {
    Field {
        x: 300.0,
        min: 50.0,
        max: 1500.0,
        scale: 0.5,
        top: Some(700.0),
        left: Some(0.0),
        right: Some(1600.0),
        floors: vec![
            Floor {
                left: 0.0,
                right: 800.0,
                ground: 120.0,
                top: 700.0,
            },
            Floor {
                left: 800.0,
                right: 1600.0,
                ground: 0.0,
                top: 700.0,
            },
        ],
        yarn_points: None,
    }
}
