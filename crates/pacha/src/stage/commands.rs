use eframe::egui;
use pacha_puppet::skin::Ease;
use serde_json::Value;

use super::games::home_action;
use super::motion::{MIDDLE, Motion, tilt_toward};
use super::{Stage, note};
use crate::floor::{floor_at, home_after};

impl Stage {
    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    pub(super) fn apply_command(&mut self, command: &Value, at: f64, ctx: &egui::Context) {
        let name = command["name"].as_str().unwrap_or_default();
        if self.trace && matches!(command["type"].as_str(), Some("pose" | "play" | "stop")) {
            note(&format!(
                "cat: {} {name} at {at:.1} s",
                command["type"].as_str().unwrap_or_default()
            ));
        }
        match command["type"].as_str() {
            Some("playing") => {
                if let Some(game) = self.offered.take() {
                    let size = egui::vec2(game.terrain.width, game.terrain.height);
                    self.game = Some(game);
                    self.resize(ctx, size);
                    self.menu = false;
                    if self.trace {
                        note("game: started");
                    }
                }
            }
            Some("yarnPlaying") => {
                if let Some(yarn) = self.yarn_offered.take() {
                    self.yarn = Some(yarn);
                    self.ball_angle = 0.0;
                    self.ball_mark = None;
                    self.ball_view = None;
                    self.menu = false;
                    if self.trace {
                        note("yarn: started");
                    }
                }
            }
            Some("ball") => {
                let trace = self.trace;
                if let Some(yarn) = self.yarn.as_mut()
                    && let Some(points) = command["path"].as_array()
                {
                    let path: Vec<(f64, f32, f32)> = points
                        .iter()
                        .filter_map(|point| {
                            Some((
                                point[0].as_f64()?,
                                point[1].as_f64()? as f32,
                                point[2].as_f64()? as f32,
                            ))
                        })
                        .collect();
                    let seconds = path.last().map_or(0.0, |point| point.0 / 1000.0);
                    yarn.roll(at, path);
                    if trace {
                        note(&format!("ball: rolls for {seconds:.2} s"));
                    }
                }
            }
            Some("yarnPlayed") => {
                self.yarn_offered = None;
                if let Some(yarn) = self.yarn.take() {
                    let size = self.look.window(&self.model);
                    let scale = self.look.scale(&self.model);
                    let here = yarn.motion.at(at).0;
                    if self.trace {
                        note(&format!("yarn: over, cat at {here:.0}"));
                    }
                    let moved = (here - yarn.origin).abs() >= 1.0;
                    if let Some(home) = moved
                        .then(|| {
                            home_after(&yarn.terrain, &yarn.areas, here, MIDDLE * scale, size.x)
                        })
                        .flatten()
                    {
                        self.cat.action(home_action(&home));
                        self.home = Some(home);
                    }
                    self.placed_for = None;
                }
            }
            Some(kind @ ("move" | "leap" | "climb")) if self.yarn.is_some() => {
                let trace = self.trace;
                if let Some(yarn) = self.yarn.as_mut() {
                    let from = yarn.motion.at(at);
                    let number = |key: &str, default: f32| {
                        command[key].as_f64().map_or(default, |value| value as f32)
                    };
                    let to = if kind == "climb" {
                        (from.0, number("y", from.1).max(0.0))
                    } else {
                        (number("x", from.0), number("y", 0.0).max(0.0))
                    };
                    let peak = if kind == "leap" {
                        number("peak", 0.0).max(0.0)
                    } else {
                        0.0
                    };
                    let seconds = command["seconds"].as_f64().unwrap_or(0.0).max(0.0);
                    yarn.motion = Motion {
                        from,
                        to,
                        peak,
                        start: at,
                        seconds,
                        fall: false,
                    };
                    if trace {
                        let verb = match kind {
                            "move" => "runs",
                            "leap" => "leaps",
                            _ => "climbs",
                        };
                        note(&format!(
                            "yarn: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                            from.0, from.1, to.0, to.1
                        ));
                    }
                }
            }
            Some(kind @ ("move" | "leap" | "climb")) => {
                let trace = self.trace;
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let from = game.motion.at(at);
                    let number = |key: &str, default: f32| {
                        command[key].as_f64().map_or(default, |value| value as f32)
                    };
                    let to = match kind {
                        "move" | "leap" => (number("x", from.0), number("y", 0.0).max(0.0)),
                        _ => (from.0, number("y", from.1).max(0.0)),
                    };
                    let peak = if kind == "leap" {
                        number("peak", 0.0).max(0.0)
                    } else {
                        0.0
                    };
                    let seconds = command["seconds"].as_f64().unwrap_or(0.0).max(0.0);
                    game.motion = Motion {
                        from,
                        to,
                        peak,
                        start: at,
                        seconds,
                        fall: false,
                    };
                    if trace {
                        let verb = match kind {
                            "move" => "runs",
                            "leap" => "leaps",
                            _ => "climbs",
                        };
                        note(&format!(
                            "game: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                            from.0, from.1, to.0, to.1
                        ));
                    }
                }
            }
            Some("wall") => {
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let wall = command["side"].as_str().map(|side| side == "right");
                    let tilt = tilt_toward(game.tilt.as_ref(), game.wall, wall, at);
                    let turned = tilt != game.tilt;
                    game.tilt = tilt;
                    game.wall = wall;
                    self.dirty = true;
                    if self.trace {
                        note(&format!("game: wall {}", command["side"]));
                        if let Some(tilt) = tilt.filter(|_| turned) {
                            note(&format!(
                                "game: turns {} in {:.2} s",
                                if tilt.to > 0.5 {
                                    "against the wall"
                                } else {
                                    "onto its feet"
                                },
                                tilt.seconds
                            ));
                        }
                    }
                }
            }
            Some("face") => {
                let right = command["right"].as_bool().unwrap_or(false);
                if let Some(yarn) = self.yarn.as_mut() {
                    yarn.right = right;
                    #[cfg(all(unix, not(target_os = "macos")))]
                    {
                        self.shape_at = f64::NEG_INFINITY;
                    }
                    if self.trace {
                        note(&format!(
                            "yarn: faces {} at {at:.3} s",
                            if right { "right" } else { "left" }
                        ));
                    }
                } else if let Some(game) = self.game.as_mut() {
                    game.right = right;
                }
            }
            Some("played") => {
                self.offered = None;
                let size = self.look.window(&self.model);
                let scale = self.look.scale(&self.model);
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let here = game.x(at);
                    let ground =
                        floor_at(&game.terrain.floors, here).map_or(0.0, |floor| floor.ground);
                    game.motion = Motion::still((here, ground));
                    game.wall = None;
                    game.tilt = None;
                    game.over = true;
                    game.dot = None;
                    let moved = (here - game.origin).abs() >= 1.0;
                    if self.trace {
                        note(&format!(
                            "game: over, {} catch(es), cat at {here:.0}{}",
                            command["catches"],
                            if moved { "" } else { " (it did not move)" }
                        ));
                    }
                    if let Some(home) = moved
                        .then(|| {
                            home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x)
                        })
                        .flatten()
                    {
                        self.cat.action(home_action(&home));
                        self.home = Some(home);
                    }
                    self.resize(ctx, size);
                }
            }
            Some("pose") => {
                #[cfg(all(unix, not(target_os = "macos")))]
                if self.yarn.is_some() {
                    self.shape_at = f64::NEG_INFINITY;
                }
                let ease = command["ease"]
                    .as_str()
                    .and_then(Ease::parse)
                    .unwrap_or(Ease::InOut);
                let seconds = if self.safe {
                    0.0
                } else {
                    command["seconds"].as_f64().unwrap_or(0.25)
                };
                self.player.set_pose(name, at, seconds, ease);
            }
            Some("play") if !self.safe => {
                self.player.play(name, at);
            }
            Some("stop") => self.player.stop(name, at),
            Some("sound") => {
                let result = if name == "purr" {
                    self.voice.purr();
                    Ok(())
                } else {
                    self.voice.play(name)
                };
                if self.trace {
                    note(&format!(
                        "sound: {name}{}",
                        result.err().map_or_default(|error| format!(" ({error})"))
                    ));
                }
            }
            Some("hush") => self.voice.hush(),
            _ => {}
        }
        let carried_by_the_window = self.yarn.is_some()
            && matches!(
                command["type"].as_str(),
                Some("move" | "leap" | "climb" | "ball")
            );
        if !carried_by_the_window {
            self.dirty = true;
        }
    }
}
