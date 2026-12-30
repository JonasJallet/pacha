use super::Director;
use super::input::Field;
use super::later::Then;
use super::output::{Animation, Attitude, CatCommand, Pose};
use super::tables::play;
use crate::basics::{self, round_half_up};
use crate::yarn::Floor;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gait {
    Run,
    Walk,
    Climb,
}

impl Gait {
    pub(super) fn animation(self) -> Animation {
        match self {
            Gait::Run => Animation::Run,
            Gait::Walk => Animation::Walk,
            Gait::Climb => Animation::Climb,
        }
    }

    pub(super) fn speed(self) -> f64 {
        match self {
            Gait::Run => play::RUN,
            Gait::Walk => play::WALK,
            Gait::Climb => play::CLIMB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Chase,
    Crouch,
    Pounce,
    Leap,
    Watch,
    ToWall,
    Climb,
    Cling,
    Slide,
    Drop,
    Juggle,
    Nibble,
    Swat,
    Nap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Step {
    pub(super) x: f64,
    pub(super) to: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Halt {
    pub(super) x: f64,
    y: f64,
    ground: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Motion {
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) scale: f64,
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
    pub(super) fn new(field: &Field, at: f64) -> Motion {
        let x = basics::clamp(field.x, field.min, field.max);
        let top = field
            .top
            .filter(|top| top.is_finite())
            .map_or(0.0, |top| basics::max(0.0, top));
        let floors = field.valid_floors().unwrap_or_else(|| {
            vec![Floor {
                left: f64::NEG_INFINITY,
                right: f64::INFINITY,
                ground: 0.0,
                top,
            }]
        });
        let ground = Motion::ground_of(&floors, x);
        Motion {
            min: field.min,
            max: field.max,
            scale: field.scale,
            floors,
            edge_left: field
                .left
                .filter(|left| left.is_finite())
                .map_or(field.min, |left| basics::min(left, field.min)),
            edge_right: field
                .right
                .filter(|right| right.is_finite())
                .map_or(field.max, |right| basics::max(right, field.max)),
            from: x,
            to: x,
            from_y: ground,
            to_y: ground,
            peak: 0.0,
            start_at: at,
            end_at: at,
            right: None,
            gait: None,
            phase: Phase::Idle,
        }
    }

    pub(super) fn position(&self, at: f64) -> f64 {
        if at >= self.end_at || self.end_at <= self.start_at {
            self.to
        } else {
            self.from + (self.to - self.from) * (at - self.start_at) / (self.end_at - self.start_at)
        }
    }

    #[expect(
        clippy::manual_midpoint,
        reason = "adding then halving overflows where midpoint would not, and that result is kept"
    )]
    pub(super) fn height(&self, at: f64) -> f64 {
        if at >= self.end_at || self.end_at <= self.start_at {
            return self.to_y;
        }
        let t = (at - self.start_at) / (self.end_at - self.start_at);
        let lift =
            basics::max(self.from_y, self.to_y) + self.peak - (self.from_y + self.to_y) / 2.0;
        self.from_y
            + (self.to_y - self.from_y) * t
            + if self.peak > 0.0 {
                4.0 * lift * t * (1.0 - t)
            } else {
                0.0
            }
    }

    pub(super) fn halt(&self, at: f64) -> Halt {
        let x = round_half_up(basics::clamp(self.position(at), self.min, self.max));
        Halt {
            x,
            y: self.height(at),
            ground: self.ground_at(x),
        }
    }

    fn floor_of(floors: &[Floor], x: f64) -> Option<Floor> {
        floors
            .iter()
            .find(|floor| x < floor.right)
            .or(floors.last())
            .copied()
    }

    pub(super) fn ground_of(floors: &[Floor], x: f64) -> f64 {
        Motion::floor_of(floors, x).map_or(0.0, |floor| floor.ground)
    }

    pub(super) fn floor(&self, x: f64) -> Option<Floor> {
        Motion::floor_of(&self.floors, x)
    }

    pub(super) fn ground_at(&self, x: f64) -> f64 {
        Motion::ground_of(&self.floors, x)
    }

    pub(super) fn top_at(&self, x: f64) -> f64 {
        self.floor(x).map_or(0.0, |floor| floor.top)
    }

    pub(super) fn hold(
        &mut self,
        x: f64,
        from_y: f64,
        to_y: f64,
        at: f64,
        end_at: f64,
        phase: Phase,
    ) {
        self.from = x;
        self.to = x;
        self.from_y = from_y;
        self.to_y = to_y;
        self.peak = 0.0;
        self.start_at = at;
        self.end_at = end_at;
        self.phase = phase;
    }

    fn step(&self, here: f64, y: f64, target: f64) -> Option<Step> {
        let right = target > here;
        let mut edges: Vec<Step> = self
            .floors
            .iter()
            .skip(1)
            .map(|floor| Step {
                x: floor.left,
                to: if right {
                    floor.ground
                } else {
                    self.ground_at(floor.left - 0.5)
                },
            })
            .filter(|edge| {
                if right {
                    edge.x >= here && edge.x < target
                } else {
                    edge.x <= here && edge.x > target
                }
            })
            .collect();
        edges.sort_by(|a, b| {
            (a.x - here)
                .abs()
                .partial_cmp(&(b.x - here).abs())
                .unwrap_or(Ordering::Equal)
        });
        edges
            .into_iter()
            .find(|edge| (edge.to - y).abs() > play::STEP_MIN)
    }
}

impl Director {
    pub(super) fn motion(&self) -> Option<&Motion> {
        self.laser
            .as_ref()
            .map(|laser| &laser.motion)
            .or_else(|| self.yarn.as_ref().map(|yarn| &yarn.motion))
    }

    pub(super) fn motion_mut(&mut self) -> Option<&mut Motion> {
        match (&mut self.laser, &mut self.yarn) {
            (Some(laser), _) => Some(&mut laser.motion),
            (None, yarn) => yarn.as_mut().map(|yarn| &mut yarn.motion),
        }
    }

    pub(super) fn drop_to_ground(&mut self, halt: Halt, forced: bool, played: CatCommand) {
        if forced || (halt.y - halt.ground).abs() > 0.5 {
            self.emit(CatCommand::Leap {
                x: halt.x,
                y: round_half_up(halt.ground),
                seconds: play::DROP_SECONDS,
                peak: 0.0,
            });
        }
        self.emit(played);
        self.emit(CatCommand::Face { right: false });
        if self.ground == Some(Attitude::Sleep) {
            self.ground = Some(Attitude::Watch);
        }
    }

    pub(super) fn strike(&mut self, pose: Pose, now: bool) {
        if self.pose == Some(pose) {
            return;
        }
        self.pose = Some(pose);
        self.emit(CatCommand::Pose { name: pose, now });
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
            self.pose = Some(Pose::Stand);
            self.add_loop(name.animation());
            self.animate(name.animation(), true);
        }
    }

    pub(super) fn turn(&mut self, right: bool) {
        let Some(motion) = self.motion_mut() else {
            return;
        };
        if motion.right == Some(right) {
            return;
        }
        motion.right = Some(right);
        self.emit(CatCommand::Face { right });
    }

    pub(super) fn go(
        &mut self,
        target: f64,
        gait: Gait,
        seconds: f64,
        at: f64,
        then: Then,
        next: Then,
    ) {
        let Some(motion) = self.motion() else {
            return;
        };
        let here = motion.position(at);
        let y = motion.height(at);
        let scale = motion.scale;
        if let Some(step) = motion.step(here, y, target) {
            let direction = basics::sign(target - here);
            let to_edge = (step.x - here).abs();
            if to_edge < 1.0 {
                self.climb_step(step, direction, at, next);
            } else {
                self.move_to(
                    step.x,
                    y,
                    gait,
                    to_edge / scale / gait.speed(),
                    at,
                    Then::ClimbStep {
                        step,
                        direction,
                        next: Box::new(next),
                    },
                );
            }
            return;
        }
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
        self.pose = Some(Pose::Crouch);
        self.emit(CatCommand::Leap {
            x: round_half_up(x),
            y: round_half_up(y),
            seconds: round_half_up(seconds * 1000.0) / 1000.0,
            peak: round_half_up(peak),
        });
        self.later(end_at, then, at, true);
    }

    pub(super) fn climb_step(&mut self, step: Step, direction: f64, at: f64, next: Then) {
        let Some(motion) = self.motion_mut() else {
            return;
        };
        let scale = motion.scale;
        let up = step.to > motion.height(at);
        let landing = basics::clamp(
            step.x + direction * play::STEP_LAND * scale,
            motion.min,
            motion.max,
        );
        motion.phase = Phase::Leap;
        let (peak, seconds) = if up {
            (play::STEP_UP_PEAK, play::STEP_UP_SECONDS)
        } else {
            (play::STEP_DOWN_PEAK, play::STEP_DOWN_SECONDS)
        };
        self.leap(
            landing,
            step.to,
            peak * scale,
            seconds,
            at,
            Then::Idle(Box::new(next)),
        );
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
        motion.hold(here, y, y, at, at, Phase::Idle);
        self.emit(CatCommand::Move {
            x: here,
            y: round_half_up(y),
            seconds: 0.0,
        });
    }
}
