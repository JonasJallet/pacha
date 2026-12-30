mod animations;
mod attitudes;
mod idle;
mod sounds;
mod touch;

use crate::director::{animation, loops};
use pacha_core::director::{Cue, CueKind, CueMood, Director, DirectorSettings, Life, Pose};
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

#[derive(Default)]
struct Watch {
    seed: u32,
    safe: bool,
    last_pose: Option<String>,
    looping: Vec<String>,
    purring: bool,
}

impl Watch {
    #[expect(clippy::panic, reason = "a failed step fails the test")]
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
        match kind {
            "pose" => {
                assert!(Pose::named(name).is_some(), "unknown pose: {name}");
                assert!(
                    self.last_pose.as_deref() != Some(name),
                    "pose \"{name}\" requested twice in a row (seed {seed})"
                );
                assert!(command.get("now").is_some_and(Value::is_boolean));
                self.last_pose = Some(name.to_owned());
            }
            "play" | "stop" => {
                assert!(animation(name).is_some(), "unknown animation: {name}");
                assert!(!self.safe, "move in safe mode: {name} (seed {seed})");
                if kind == "stop" {
                    self.looping.retain(|item| item != name);
                } else if loops(name) && !self.looping.iter().any(|item| item == name) {
                    self.looping.push(name.to_owned());
                }
                assert!(
                    self.looping.len() <= 1,
                    "loops at the same time: {} (seed {seed})",
                    self.looping.join(",")
                );
            }
            "stroll" => {
                assert!(!self.safe, "stroll in safe mode (seed {seed})");
                assert!(self.looping.is_empty(), "stroll in a loop (seed {seed})");
                let far = command.get("far").and_then(Value::as_f64);
                assert!(far.is_some_and(|far| (0.0..=460.0).contains(&far)));
                let toward = command.get("toward").and_then(Value::as_f64);
                assert!(toward.is_some_and(|toward| (0.0..1.0).contains(&toward)));
            }
            "sound" => {
                assert!(!self.safe, "sound in safe mode (seed {seed})");
                assert!(SOUND_NAMES.contains(&name), "unknown sound: {name}");
                if name == "purr" {
                    assert!(
                        !self.purring,
                        "purr restarted without having been hushed (seed {seed})"
                    );
                    self.purring = true;
                }
            }
            "hush" => {
                assert!(self.purring, "hush requested without a purr (seed {seed})");
                self.purring = false;
            }
            _ => panic!("unknown command: {command}"),
        }
    }
}
