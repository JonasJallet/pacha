use eframe::egui;
use pacha_core::director::{self, CatCommand, Side, Sound};
use pacha_puppet::skin::Ease;

use super::games::home_action;
use super::motion::{MIDDLE, Motion, tilt_toward};
use super::{Stage, note};
use crate::floor::{floor_at, home_after};

#[derive(Clone, Copy)]
struct Step {
    to: (f32, f32),
    peak: f32,
    seconds: f64,
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value + 0.0)
}

fn coordinate(value: f64, default: f32) -> f32 {
    finite(value).map_or(default, |value| value as f32)
}

fn step_asked(command: &CatCommand, from: (f32, f32)) -> Option<(&'static str, Step)> {
    let (verb, to, peak, seconds) = match *command {
        CatCommand::Move { x, y, seconds } => {
            let to = (coordinate(x, from.0), coordinate(y, 0.0).max(0.0));
            ("runs", to, 0.0, seconds)
        }
        CatCommand::Leap {
            x,
            y,
            seconds,
            peak,
        } => {
            let to = (coordinate(x, from.0), coordinate(y, 0.0).max(0.0));
            ("leaps", to, coordinate(peak, 0.0).max(0.0), seconds)
        }
        CatCommand::Climb { y, seconds } => {
            let to = (from.0, coordinate(y, from.1).max(0.0));
            ("climbs", to, 0.0, seconds)
        }
        _ => return None,
    };
    let seconds = finite(seconds).unwrap_or(0.0).max(0.0);
    Some((verb, Step { to, peak, seconds }))
}

fn run_to(from: (f32, f32), step: Step, at: f64) -> Motion {
    Motion {
        from,
        to: step.to,
        peak: step.peak,
        start: at,
        seconds: step.seconds,
        fall: false,
    }
}

fn drawn(ease: director::Ease) -> Ease {
    match ease {
        director::Ease::Inout => Ease::InOut,
        director::Ease::Back => Ease::Back,
        director::Ease::Out => Ease::Out,
    }
}

impl Stage {
    pub(super) fn apply_command(&mut self, command: &CatCommand, at: f64, ctx: &egui::Context) {
        if self.trace {
            let told = match command {
                CatCommand::Pose { name, .. } => Some(("pose", name.name())),
                CatCommand::Play { name } => Some(("play", name.name())),
                CatCommand::Stop { name } => Some(("stop", name.name())),
                _ => None,
            };
            if let Some((verb, name)) = told {
                note(&format!("cat: {verb} {name} at {at:.1} s"));
            }
        }
        match command {
            CatCommand::Playing => self.start_the_game(ctx),
            CatCommand::YarnPlaying => self.start_the_yarn(),
            CatCommand::Ball { path } => self.roll_the_ball(path, at),
            CatCommand::YarnPlayed { .. } => self.end_the_yarn(at),
            CatCommand::Move { .. } | CatCommand::Leap { .. } | CatCommand::Climb { .. } => {
                if self.yarn.is_some() {
                    self.run_in_the_yarn_game(command, at);
                } else {
                    self.run_in_the_laser_game(command, at);
                }
            }
            CatCommand::Wall { side } => self.lean_on_the_wall(*side, at),
            CatCommand::Face { right } => self.face(*right, at),
            CatCommand::Played { catches, .. } => self.end_the_game(*catches, at, ctx),
            CatCommand::Pose {
                name,
                seconds,
                ease,
            } => self.take_a_pose(name.name(), *seconds, drawn(*ease), at),
            CatCommand::Play { name } => {
                if !self.safe {
                    self.player.play(name.name(), at);
                }
            }
            CatCommand::Stop { name } => self.player.stop(name.name(), at),
            CatCommand::Sound { name } => self.make_a_sound(*name),
            CatCommand::Hush => self.voice.hush(),
        }
        let carried_by_the_window = self.yarn.is_some()
            && matches!(
                command,
                CatCommand::Move { .. }
                    | CatCommand::Leap { .. }
                    | CatCommand::Climb { .. }
                    | CatCommand::Ball { .. }
            );
        if !carried_by_the_window {
            self.dirty = true;
        }
    }

    fn start_the_game(&mut self, ctx: &egui::Context) {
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

    fn start_the_yarn(&mut self) {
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

    fn roll_the_ball(&mut self, points: &[[f64; 3]], at: f64) {
        let trace = self.trace;
        if let Some(yarn) = self.yarn.as_mut() {
            let path: Vec<(f64, f32, f32)> = points
                .iter()
                .filter_map(|&[ms, x, y]| Some((finite(ms)?, finite(x)? as f32, finite(y)? as f32)))
                .collect();
            let seconds = path.last().map_or(0.0, |point| point.0 / 1000.0);
            yarn.roll(at, path);
            if trace {
                note(&format!("ball: rolls for {seconds:.2} s"));
            }
        }
    }

    fn end_the_yarn(&mut self, at: f64) {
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
                .then(|| home_after(&yarn.terrain, &yarn.areas, here, MIDDLE * scale, size.x))
                .flatten()
            {
                self.cat.action(home_action(&home));
                self.home = Some(home);
            }
            self.placed_for = None;
        }
    }

    fn run_in_the_yarn_game(&mut self, command: &CatCommand, at: f64) {
        let trace = self.trace;
        if let Some(yarn) = self.yarn.as_mut() {
            let from = yarn.motion.at(at);
            let Some((verb, step)) = step_asked(command, from) else {
                return;
            };
            yarn.motion = run_to(from, step, at);
            if trace {
                let Motion { to, seconds, .. } = yarn.motion;
                note(&format!(
                    "yarn: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                    from.0, from.1, to.0, to.1
                ));
            }
        }
    }

    fn run_in_the_laser_game(&mut self, command: &CatCommand, at: f64) {
        let trace = self.trace;
        if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
            let from = game.motion.at(at);
            let Some((verb, step)) = step_asked(command, from) else {
                return;
            };
            game.motion = run_to(from, step, at);
            if trace {
                let Motion { to, seconds, .. } = game.motion;
                note(&format!(
                    "game: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                    from.0, from.1, to.0, to.1
                ));
            }
        }
    }

    fn lean_on_the_wall(&mut self, side: Option<Side>, at: f64) {
        if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
            let wall = side.map(|side| side == Side::Right);
            let tilt = tilt_toward(game.tilt.as_ref(), game.wall, wall, at);
            let turned = tilt != game.tilt;
            game.tilt = tilt;
            game.wall = wall;
            self.dirty = true;
            if self.trace {
                let told = match side {
                    Some(Side::Left) => "\"left\"",
                    Some(Side::Right) => "\"right\"",
                    None => "null",
                };
                note(&format!("game: wall {told}"));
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

    fn face(&mut self, right: bool, at: f64) {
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

    fn end_the_game(&mut self, catches: u32, at: f64, ctx: &egui::Context) {
        self.offered = None;
        let size = self.look.window(&self.model);
        let scale = self.look.scale(&self.model);
        if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
            let here = game.x(at);
            let ground = floor_at(&game.terrain.floors, here).map_or(0.0, |floor| floor.ground);
            game.motion = Motion::still((here, ground));
            game.wall = None;
            game.tilt = None;
            game.over = true;
            game.dot = None;
            let moved = (here - game.origin).abs() >= 1.0;
            if self.trace {
                note(&format!(
                    "game: over, {catches} catch(es), cat at {here:.0}{}",
                    if moved { "" } else { " (it did not move)" }
                ));
            }
            if let Some(home) = moved
                .then(|| home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x))
                .flatten()
            {
                self.cat.action(home_action(&home));
                self.home = Some(home);
            }
            self.resize(ctx, size);
        }
    }

    fn take_a_pose(&mut self, name: &str, seconds: f64, ease: Ease, at: f64) {
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.yarn.is_some() {
            self.shape_at = f64::NEG_INFINITY;
        }
        let seconds = if self.safe {
            0.0
        } else {
            finite(seconds).unwrap_or(0.25)
        };
        self.player.set_pose(name, at, seconds, ease);
    }

    fn make_a_sound(&mut self, sound: Sound) {
        let name = sound.name();
        let result = if sound == Sound::Purr {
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
}
