use crate::scenes::Act;
use pacha_core::director::{Field, Scene};
use serde_json::Value;

pub(crate) fn commands(observation: &Value) -> impl Iterator<Item = &Value> {
    observation
        .get("commands")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

pub(crate) fn kind(command: &Value) -> &str {
    command.get("type").and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn name(command: &Value) -> &str {
    command.get("name").and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn number(command: &Value, key: &str) -> f64 {
    command.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[derive(Clone)]
pub(crate) struct Game {
    pub(crate) laser: bool,
    pub(crate) field: Field,
    pub(crate) started_at: f64,
    running: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub(crate) x: f64,
    pub(crate) y: Option<f64>,
}

#[derive(Clone, Default)]
pub(crate) struct Track {
    now: f64,
    scene: Option<Scene>,
    carried: bool,
    wall: bool,
    pose: Option<String>,
    game: Option<Game>,
    dot: Option<Spot>,
    cat: Option<f64>,
    aloft: f64,
    attitude: Option<String>,
    yarning: bool,
    deadline: Option<f64>,
}

impl Track {
    pub(crate) fn observe(&mut self, at: f64, act: &Act, observation: &Value) {
        self.now = at;
        match act {
            Act::View(scene) => self.scene = Some(scene.clone()),
            Act::Carry(on) => self.carried = *on,
            Act::Pointer(x, y) if self.laser().is_some() => {
                self.dot = x.filter(|x| x.is_finite()).map(|x| Spot {
                    x,
                    y: y.filter(|y| y.is_finite()),
                });
            }
            _ => {}
        }
        for command in commands(observation) {
            match kind(command) {
                "leap" => {
                    self.aloft = at + number(command, "seconds") * 1000.0;
                    self.cat = command.get("x").and_then(Value::as_f64);
                }
                "move" => self.cat = command.get("x").and_then(Value::as_f64),
                "pose" => self.pose = Some(name(command).to_owned()),
                "wall" => self.wall = command.get("side").is_some_and(|side| !side.is_null()),
                started @ ("playing" | "yarnPlaying") => {
                    self.game = act.field().map(|field| Game {
                        laser: started == "playing",
                        field: field.clone(),
                        started_at: at,
                        running: true,
                    });
                    self.dot = None;
                }
                "played" | "yarnPlayed" => {
                    if let Some(game) = &mut self.game {
                        game.running = false;
                    }
                    self.wall = false;
                    self.dot = None;
                }
                _ => {}
            }
        }
        self.attitude = observation
            .get("attitude")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.yarning = observation.get("yarning").and_then(Value::as_bool) == Some(true);
        self.deadline = observation.get("deadline").and_then(Value::as_f64);
    }

    pub(crate) fn now(&self) -> f64 {
        self.now
    }

    pub(crate) fn viewed(&self) -> bool {
        self.scene.is_some()
    }

    pub(crate) fn scene(&self) -> Option<&Scene> {
        self.scene.as_ref()
    }

    pub(crate) fn carried(&self) -> bool {
        self.carried
    }

    pub(crate) fn wall(&self) -> bool {
        self.wall
    }

    pub(crate) fn pose(&self) -> Option<&str> {
        self.pose.as_deref()
    }

    pub(crate) fn running(&self) -> Option<&Game> {
        self.game.as_ref().filter(|game| game.running)
    }

    pub(crate) fn laser(&self) -> Option<&Game> {
        self.running().filter(|game| game.laser)
    }

    pub(crate) fn yarn(&self) -> Option<&Game> {
        self.running().filter(|game| !game.laser)
    }

    pub(crate) fn field(&self) -> Option<&Field> {
        self.game.as_ref().map(|game| &game.field)
    }

    pub(crate) fn dot(&self) -> Option<Spot> {
        self.dot
    }

    pub(crate) fn cat(&self) -> Option<f64> {
        self.cat
    }

    pub(crate) fn aloft(&self) -> f64 {
        self.aloft
    }

    pub(crate) fn attitude(&self) -> Option<&str> {
        self.attitude.as_deref()
    }

    pub(crate) fn yarning(&self) -> bool {
        self.yarning
    }

    pub(crate) fn deadline(&self) -> Option<f64> {
        self.deadline
    }
}
