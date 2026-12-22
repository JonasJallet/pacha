mod animations;
mod attitudes;
mod idle;
mod sounds;
mod touch;

use crate::director::{T0, drain, plays, truthy};
use pacha_core::director::{Cue, CueKind, CueMood, Director, DirectorSettings, Life, Scene};
use serde_json::Value;

const DOZE: f64 = 20_000.0;

const SOUND_NAMES: [&str; 6] = ["meow", "meowLong", "meowDouble", "meowSad", "mrrp", "purr"];

pub(super) fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Lively,
        doze_ms: DOZE,
        ..DirectorSettings::default()
    }
}

pub(super) fn new_director(settings: DirectorSettings, seed: u32) -> Director {
    Director::new(settings, seed, false)
}

pub(super) fn cue(id: u64, kind: CueKind, mood: CueMood) -> Cue {
    Cue { id, kind, mood }
}

pub(super) fn first_idle(name: &str, wanted: &Scene) -> Option<f64> {
    let mut director = new_director(base(), 7);
    director.view(wanted, T0);
    director.drain();
    for _ in 0..20_000 {
        let next = director.next_deadline()?;
        director.tick(next);
        if plays(&drain(&mut director))
            .iter()
            .any(|play| play.starts_with(name))
        {
            return Some(next);
        }
    }
    None
}

struct Watch<'a> {
    moves: &'a Value,
    seed: u32,
    safe: bool,
    last_pose: Option<String>,
    looping: Vec<String>,
    purring: bool,
}

impl Watch<'_> {
    fn see(&mut self, command: &Value) {
        let seed = self.seed;
        let kind = command
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("undefined");
        let name = command
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("undefined");
        let animation = self
            .moves
            .get("animations")
            .and_then(|table| table.get(name));
        if kind == "pose" {
            assert!(
                self.moves
                    .get("poses")
                    .and_then(|table| table.get(name))
                    .is_some_and(truthy),
                "unknown pose: {name}"
            );
            assert!(
                self.last_pose.as_deref() != Some(name),
                "pose \"{name}\" requested twice in a row (seed {seed})"
            );
            assert!(
                command
                    .get("seconds")
                    .and_then(Value::as_f64)
                    .is_some_and(|seconds| (0.0..2.0).contains(&seconds))
                    && command.get("ease").is_some_and(Value::is_string)
            );
            self.last_pose = Some(name.to_owned());
        } else if kind == "play" || kind == "stop" {
            assert!(animation.is_some_and(truthy), "unknown animation: {name}");
            assert!(!self.safe, "move in safe mode: {name} (seed {seed})");
            if kind == "stop" {
                self.looping.retain(|item| item != name);
            } else if animation
                .and_then(|animation| animation.get("loop"))
                .is_some_and(truthy)
                && !self.looping.iter().any(|item| item == name)
            {
                self.looping.push(name.to_owned());
            }
            assert!(
                self.looping.len() <= 1,
                "loops at the same time: {} (seed {seed})",
                self.looping.join(",")
            );
        } else {
            assert!(
                kind == "sound" || kind == "hush",
                "unknown command: {command}"
            );
            assert!(!self.safe, "sound in safe mode (seed {seed})");
            if kind == "sound" {
                assert!(SOUND_NAMES.contains(&name), "unknown sound: {name}");
                if name == "purr" {
                    assert!(
                        !self.purring,
                        "purr restarted without having been hushed (seed {seed})"
                    );
                    self.purring = true;
                }
            } else {
                assert!(self.purring, "hush requested without a purr (seed {seed})");
                self.purring = false;
            }
        }
    }
}
