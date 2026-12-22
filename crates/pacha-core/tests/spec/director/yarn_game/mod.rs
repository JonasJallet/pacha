mod chase;
mod endings;
mod moves;
mod terrain;

use crate::director::{T0, drain, working};
use pacha_core::director::{
    Cue, CueKind, CueMood, Director, DirectorSettings, Field, Life, YarnPoints,
};
use pacha_core::yarn::{self, Floor};
use serde_json::Value;

const SCALE: f64 = 0.5;

const REACH: f64 = 100.0 * SCALE;

const RADIUS: f64 = yarn::RADIUS * SCALE;

fn points() -> YarnPoints {
    YarnPoints {
        near: [-60.0, 40.0],
        far: [-66.0, 44.0],
        belly: [-70.0, 0.0],
    }
}

pub(super) fn flat() -> Field {
    Field {
        x: 700.0,
        min: 100.0,
        max: 1880.0,
        scale: SCALE,
        top: Some(600.0),
        left: Some(0.0),
        right: Some(2000.0),
        floors: vec![Floor {
            left: 0.0,
            right: 2000.0,
            ground: 0.0,
            top: 600.0,
        }],
        yarn_points: Some(points()),
    }
}

pub(super) fn stepped() -> Field {
    Field {
        floors: vec![
            Floor {
                left: 0.0,
                right: 1000.0,
                ground: 0.0,
                top: 600.0,
            },
            Floor {
                left: 1000.0,
                right: 2000.0,
                ground: 48.0,
                top: 648.0,
            },
        ],
        ..flat()
    }
}

pub(super) fn permission() -> Cue {
    Cue {
        id: 1,
        kind: CueKind::Permission,
        mood: CueMood::Waiting,
    }
}

fn field_ground_at(field: &Field, x: f64) -> f64 {
    field
        .floors
        .iter()
        .find(|floor| x < floor.right)
        .or(field.floors.last())
        .map_or(0.0, |floor| floor.ground)
}

pub(super) fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Frozen,
        doze_ms: 20_000.0,
        ..DirectorSettings::default()
    }
}

pub(super) fn new_director(settings: DirectorSettings, seed: u32) -> Director {
    Director::new(settings, seed, false)
}

pub(super) fn timed(director: &mut Director, from: f64, until: f64) -> Vec<(f64, Value)> {
    let mut out: Vec<(f64, Value)> = drain(director)
        .into_iter()
        .map(|command| (from, command))
        .collect();
    for _ in 0..50_000 {
        let Some(next) = director.next_deadline() else {
            break;
        };
        if next > until {
            break;
        }
        director.tick(next);
        out.extend(drain(director).into_iter().map(|command| (next, command)));
    }
    director.tick(until);
    out.extend(drain(director).into_iter().map(|command| (until, command)));
    out
}

pub(super) fn plain(list: Vec<(f64, Value)>) -> Vec<Value> {
    list.into_iter().map(|(_, command)| command).collect()
}

fn kind(command: &Value) -> &str {
    command
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn name(command: &Value) -> &str {
    command
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn started(settings: DirectorSettings, field: &Field, seed: u32) -> Director {
    let mut director = new_director(settings, seed);
    director.view(&working(), T0);
    director.drain();
    director.yarn(true, Some(field), T0 + 1000.0);
    director
}

pub(super) fn path(command: &Value) -> Vec<[f64; 3]> {
    command
        .get("path")
        .and_then(Value::as_array)
        .map_or_default(|points| {
            points
                .iter()
                .map(|point| {
                    let at = |index: usize| point.get(index).and_then(Value::as_f64);
                    [at(0), at(1), at(2)].map(|value| value.unwrap_or(f64::NAN))
                })
                .collect()
        })
}
