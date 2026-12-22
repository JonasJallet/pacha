mod attitude_paths;
mod carry_paths;
mod engine_cues;
mod landing_paths;
mod laser;
mod laser_guards;
mod laser_paths;
mod life;
mod numbers;
mod shapes;
mod timing;
mod wall_guards;
mod wall_paths;
mod yarn_game;
mod yarn_guards;
mod yarn_paths;
mod yarn_rules;

use pacha_core::director::{CatCommand, Director, Scene};
use pacha_core::engine::{Mood, SessionState};
use serde_json::Value;

const T0: f64 = 1_800_000_000_000.0;
const NOTHING: [&str; 0] = [];

#[expect(
    clippy::unwrap_used,
    reason = "a fixture that does not read must fail the test, not empty it"
)]
fn moves() -> Value {
    serde_json::from_str(include_str!("../../../../../skins/polite/moves.json")).unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "a fixture that does not read must fail the test, not empty it"
)]
fn values(commands: Vec<CatCommand>) -> Vec<Value> {
    commands
        .into_iter()
        .map(|command| serde_json::to_value(command).unwrap())
        .collect()
}

fn drain(director: &mut Director) -> Vec<Value> {
    values(director.drain())
}

fn advance(director: &mut Director, until: f64) -> Vec<Value> {
    let mut commands = drain(director);
    for _ in 0..20_000 {
        let Some(next) = director.next_deadline() else {
            break;
        };
        if next > until {
            break;
        }
        director.tick(next);
        commands.extend(drain(director));
    }
    director.tick(until);
    commands.extend(drain(director));
    commands
}

fn of<'a>(commands: &'a [Value], kind: &str) -> Vec<&'a Value> {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) == Some(kind))
        .collect()
}

fn number(command: &Value, key: &str) -> f64 {
    command.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn named<'a>(commands: &'a [Value], kind: &str) -> Vec<&'a str> {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) == Some(kind))
        .map(|command| {
            command
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
        })
        .collect()
}

fn poses(commands: &[Value]) -> Vec<&str> {
    named(commands, "pose")
}

fn plays(commands: &[Value]) -> Vec<&str> {
    named(commands, "play")
}

fn stops(commands: &[Value]) -> Vec<&str> {
    named(commands, "stop")
}

fn count(list: &[&str], name: &str) -> usize {
    list.iter().filter(|item| **item == name).count()
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn scene(states: &[SessionState], badge: bool, mood: Mood) -> Scene {
    Scene {
        sessions: states.to_vec(),
        badge,
        mood,
        sick: false,
    }
}

fn calm() -> Scene {
    scene(&[], false, Mood::Calm)
}

fn working() -> Scene {
    scene(&[SessionState::Busy], false, Mood::Calm)
}

fn waiting() -> Scene {
    scene(&[SessionState::Permission], true, Mood::Waiting)
}

fn finished() -> Scene {
    scene(&[SessionState::Done], true, Mood::Happy)
}

fn failed() -> Scene {
    scene(&[SessionState::Failed], true, Mood::Error)
}

struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::indexing_slicing,
        reason = "a draw lies in [0, 1), so its floor times the length is an index of the list"
    )]
    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[(self.next() * list.len() as f64).floor() as usize]
    }
}
