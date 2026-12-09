use super::Director;
use super::later::Then;
use super::output::{Animation, CatCommand, Ease, Pose};
use super::tables::play;
use crate::js::{self, round_half_up};
use crate::yarn::Floor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gait {
    Run,
    Walk,
}

impl Gait {
    pub(super) fn animation(self) -> Animation {
        match self {
            Gait::Run => Animation::Run,
            Gait::Walk => Animation::Walk,
        }
    }

    pub(super) fn speed(self) -> f64 {
        match self {
            Gait::Run => play::RUN,
            Gait::Walk => play::WALK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Chase,
    Crouch,
    Pounce,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Motion {
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) scale: f64,
    pub(super) top: f64,
    pub(super) floors: Vec<Floor>,
    pub(super) edge_left: f64,
    pub(super) edge_right: f64,
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) from_y: f64,
    pub(super) to_y: f64,
    pub(super) peak: f64,
    pub(super) start_at: f64,
    pub(super) end_at: f64,
    pub(super) right: Option<bool>,
    pub(super) gait: Option<Gait>,
    pub(super) phase: Phase,
}

impl Motion {
    pub(super) fn position(&self, at: f64) -> f64 {
        if at >= self.end_at || self.end_at <= self.start_at {
            self.to
        } else {
            self.from + (self.to - self.from) * (at - self.start_at) / (self.end_at - self.start_at)
        }
    }

    #[expect(
        clippy::manual_midpoint,
        reason = "JavaScript adds then halves, and overflows where midpoint would not"
    )]
    pub(super) fn height(&self, at: f64) -> f64 {
        if at >= self.end_at || self.end_at <= self.start_at {
            return self.to_y;
        }
        let t = (at - self.start_at) / (self.end_at - self.start_at);
        let lift = js::max(self.from_y, self.to_y) + self.peak - (self.from_y + self.to_y) / 2.0;
        self.from_y
            + (self.to_y - self.from_y) * t
            + if self.peak > 0.0 {
                4.0 * lift * t * (1.0 - t)
            } else {
                0.0
            }
    }

    pub(super) fn floor(&self, x: f64) -> Option<Floor> {
        self.floors
            .iter()
            .find(|floor| x < floor.right)
            .or(self.floors.last())
            .copied()
    }

    pub(super) fn ground_at(&self, x: f64) -> f64 {
        self.floor(x).map_or(0.0, |floor| floor.ground)
    }

    pub(super) fn top_at(&self, x: f64) -> f64 {
        self.floor(x).map_or(0.0, |floor| floor.top)
    }
}

impl Director {
    pub(super) fn motion(&self) -> Option<&Motion> {
        self.laser.as_ref().map(|laser| &laser.motion)
    }

    pub(super) fn motion_mut(&mut self) -> Option<&mut Motion> {
        self.laser.as_mut().map(|laser| &mut laser.motion)
    }

    pub(super) fn strike(&mut self, pose: Pose, seconds: f64, ease: Ease) {
        if self.pose == Some(pose) {
            return;
        }
        self.pose = Some(pose);
        self.emit(CatCommand::Pose {
            name: pose,
            seconds,
            ease,
        });
    }

    pub(super) fn gait(&mut self, name: Option<Gait>) {
        let Some(motion) = self.motion_mut() else {
            return;
        };
        let previous = motion.gait;
        if previous == name {
            return;
        }
        motion.gait = name;
        if let Some(previous) = previous {
            let animation = previous.animation();
            self.loops.retain(|looping| *looping != animation);
            self.emit(CatCommand::Stop { name: animation });
        }
        if let Some(name) = name {
            self.add_loop(name.animation());
            self.animate(name.animation());
        }
    }

    pub(super) fn turn(&mut self, right: bool) {
        let Some(motion) = self.motion_mut() else {
            return;
        };
        if motion.right == Some(right) {
            return;
        }
        let turned = motion.right.is_some();
        motion.right = Some(right);
        if turned {
            self.animate(Animation::Turn);
        }
        self.emit(CatCommand::Face { right });
    }

    pub(super) fn go(&mut self, target: f64, gait: Gait, seconds: f64, at: f64, then: Then) {
        let Some(motion) = self.motion() else {
            return;
        };
        let y = motion.height(at);
        self.move_to(target, y, gait, seconds, at, then);
    }

    pub(super) fn move_to(
        &mut self,
        target: f64,
        y: f64,
        gait: Gait,
        seconds: f64,
        at: f64,
        then: Then,
    ) {
        let Some(motion) = self.motion() else {
            return;
        };
        let from = motion.position(at);
        self.forget_game();
        let Some(motion) = self.motion_mut() else {
            return;
        };
        motion.from = from;
        motion.to = target;
        motion.from_y = y;
        motion.to_y = y;
        motion.peak = 0.0;
        motion.start_at = at;
        motion.end_at = at + seconds * 1000.0;
        let end_at = motion.end_at;
        self.gait(Some(gait));
        self.emit(CatCommand::Move {
            x: target,
            y: round_half_up(y),
            seconds: round_half_up(seconds * 1000.0) / 1000.0,
        });
        self.later(end_at, then, at, true);
    }

    pub(super) fn leap(&mut self, x: f64, y: f64, peak: f64, seconds: f64, at: f64, then: Then) {
        let Some(motion) = self.motion() else {
            return;
        };
        let from = motion.position(at);
        let from_y = motion.height(at);
        self.forget_game();
        self.gait(None);
        let Some(motion) = self.motion_mut() else {
            return;
        };
        motion.from = from;
        motion.from_y = from_y;
        motion.to = x;
        motion.to_y = y;
        motion.peak = peak;
        motion.start_at = at;
        motion.end_at = at + seconds * 1000.0;
        let end_at = motion.end_at;
        self.emit(CatCommand::Leap {
            x: round_half_up(x),
            y: round_half_up(y),
            seconds: round_half_up(seconds * 1000.0) / 1000.0,
            peak: round_half_up(peak),
        });
        self.later(end_at, then, at, true);
    }

    pub(super) fn halt(&mut self, at: f64) {
        let Some(motion) = self.motion() else {
            return;
        };
        let here = round_half_up(motion.position(at));
        let y = motion.height(at);
        self.forget_game();
        self.gait(None);
        let Some(motion) = self.motion_mut() else {
            return;
        };
        motion.from = here;
        motion.to = here;
        motion.from_y = y;
        motion.to_y = y;
        motion.peak = 0.0;
        motion.start_at = at;
        motion.end_at = at;
        motion.phase = Phase::Idle;
        self.emit(CatCommand::Move {
            x: here,
            y: round_half_up(y),
            seconds: 0.0,
        });
    }
}
