use super::Director;
use super::input::Field;
use super::later::Then;
use super::motion::{Gait, Motion, Phase};
use super::output::{Animation, Attitude, CatCommand, Ease, Pose};
use super::tables::play;
use crate::js::{self, round_half_up};
use crate::yarn::{Floor, Point};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Laser {
    pub(super) motion: Motion,
    pub(super) dot: Option<Point>,
    pub(super) caught: Option<Point>,
    pub(super) catches: u32,
    pub(super) started_at: f64,
    pub(super) moved_at: f64,
}

impl Laser {
    fn new(field: &Field, at: f64) -> Laser {
        let x = js::clamp(field.x, field.min, field.max);
        let top = field
            .top
            .filter(|top| top.is_finite())
            .map_or(0.0, |top| js::max(0.0, top));
        let floors = field.valid_floors().unwrap_or_else(|| {
            vec![Floor {
                left: f64::NEG_INFINITY,
                right: f64::INFINITY,
                ground: 0.0,
                top,
            }]
        });
        let mut motion = Motion {
            min: field.min,
            max: field.max,
            scale: field.scale,
            top,
            floors,
            edge_left: field
                .left
                .filter(|left| left.is_finite())
                .map_or(field.min, |left| js::min(left, field.min)),
            edge_right: field
                .right
                .filter(|right| right.is_finite())
                .map_or(field.max, |right| js::max(right, field.max)),
            from: x,
            to: x,
            from_y: 0.0,
            to_y: 0.0,
            peak: 0.0,
            start_at: at,
            end_at: at,
            right: None,
            gait: None,
            phase: Phase::Idle,
        };
        let ground = motion.ground_at(x);
        motion.from_y = ground;
        motion.to_y = ground;
        Laser {
            motion,
            dot: None,
            caught: None,
            catches: 0,
            started_at: at,
            moved_at: at,
        }
    }

    fn big_leap(&self, x: f64) -> f64 {
        js::min(
            2.0 * play::SIT * self.motion.scale,
            js::max(0.0, self.motion.top_at(x) - self.motion.ground_at(x)),
        )
    }
}

impl Director {
    pub fn play(&mut self, on: bool, field: Option<&Field>, at: f64) {
        if !on {
            if self.stop_game(at) {
                self.resolve(at, false);
            }
            return;
        }
        if self.laser.is_some()
            || self.safe
            || self.attitude.is_none()
            || self.scene.as_ref().is_some_and(|scene| scene.sick)
        {
            return;
        }
        let Some(field) = field.filter(|field| field.usable()) else {
            return;
        };
        self.laser = Some(Laser::new(field, at));
        self.pet_until = None;
        self.emit(CatCommand::Playing);
        self.resolve(at, false);
    }

    pub fn pointer(&mut self, x: Option<f64>, y: Option<f64>, at: f64) {
        let Some(laser) = &mut self.laser else {
            return;
        };
        let Some(x) = x.filter(|x| x.is_finite()) else {
            laser.dot = None;
            if laser.motion.phase == Phase::Chase {
                self.halt(at);
            }
            return;
        };
        laser.moved_at = at;
        let ground = laser.motion.ground_at(x);
        let top = laser.motion.top_at(x);
        let y = y.filter(|y| y.is_finite()).unwrap_or(ground);
        laser.dot = Some(Point {
            x,
            y: js::clamp(y, ground, js::max(ground, top)),
        });
        self.chase(at);
    }

    pub(super) fn game_end(&self) -> Option<f64> {
        self.laser.as_ref().map(|laser| {
            js::min(
                laser.moved_at + self.settings.play_idle_stop_ms,
                laser.started_at + self.settings.play_max_ms,
            )
        })
    }

    pub(super) fn stop_game(&mut self, at: f64) -> bool {
        let Some(laser) = &self.laser else {
            return false;
        };
        let motion = &laser.motion;
        let x = round_half_up(js::clamp(motion.position(at), motion.min, motion.max));
        let y = motion.height(at);
        let ground = motion.ground_at(x);
        let catches = laser.catches;
        self.laser = None;
        if (y - ground).abs() > 0.5 {
            self.emit(CatCommand::Leap {
                x,
                y: round_half_up(ground),
                seconds: play::DROP_SECONDS,
                peak: 0.0,
            });
        }
        self.last_catches = catches;
        self.emit(CatCommand::Played { catches, x });
        self.emit(CatCommand::Face { right: false });
        if self.ground == Some(Attitude::Sleep) {
            self.ground = Some(Attitude::Watch);
        }
        true
    }

    fn set_phase(&mut self, phase: Phase) {
        if let Some(laser) = &mut self.laser {
            laser.motion.phase = phase;
        }
    }

    pub(super) fn chase(&mut self, at: f64) {
        let Some(laser) = &self.laser else {
            return;
        };
        let Some(dot) = laser.dot else {
            return;
        };
        if laser.motion.phase == Phase::Pounce {
            return;
        }
        let scale = laser.motion.scale;
        let here = laser.motion.position(at);
        let gap = dot.x - here;
        let reach = play::REACH * scale;
        if laser.motion.phase == Phase::Crouch {
            if gap.abs() <= play::FLEE * scale {
                return;
            }
            self.forget_game();
            self.set_phase(Phase::Idle);
            self.strike(Pose::Stand, 0.14, Ease::Out);
        }
        let Some(laser) = &self.laser else {
            return;
        };
        let side = if gap < 0.0 { -1.0 } else { 1.0 };
        let target = round_half_up(js::clamp(
            dot.x - side * reach,
            laser.motion.min,
            laser.motion.max,
        ));
        let travel = (target - here).abs();
        let phase = laser.motion.phase;
        let running = laser.motion.gait == Some(Gait::Run);
        let caught = laser.caught;
        if gap.abs() <= reach * 1.15 || (travel < 2.0 && gap.abs() <= play::FLEE * scale) {
            if phase == Phase::Chase {
                self.halt(at);
            }
            if caught.is_none_or(|caught| {
                (dot.x - caught.x).abs() > play::SAME * scale
                    || (dot.y - caught.y).abs() > play::SAME * scale
            }) {
                self.crouch(at);
            }
            return;
        }
        if travel < 2.0 {
            if phase == Phase::Chase {
                self.halt(at);
            }
            return;
        }
        self.turn(side > 0.0);
        let units = travel / scale;
        let gait = if units > play::RUN_FROM || (phase == Phase::Chase && running) {
            Gait::Run
        } else {
            Gait::Walk
        };
        self.set_phase(Phase::Chase);
        self.go(target, gait, units / gait.speed(), at, Then::ChaseArrived);
    }

    pub(super) fn chase_arrived(&mut self, at: f64) {
        if self.laser.is_none() {
            return;
        }
        self.gait(None);
        self.set_phase(Phase::Idle);
        self.chase(at);
    }

    fn crouch(&mut self, at: f64) {
        let Some(laser) = &mut self.laser else {
            return;
        };
        laser.motion.phase = Phase::Crouch;
        self.strike(Pose::Crouch, 0.16, Ease::Out);
        self.later(
            at + play::CROUCH_MS,
            Then::Play(Animation::Wiggle),
            at,
            true,
        );
        self.later(
            at + play::CROUCH_MS + play::WIGGLE_MS,
            Then::Pounce,
            at,
            true,
        );
    }

    #[expect(
        clippy::float_cmp,
        reason = "numbers compare as with === in JavaScript"
    )]
    pub(super) fn pounce(&mut self, at: f64) {
        let Some(laser) = &self.laser else {
            return;
        };
        let motion = &laser.motion;
        let here = motion.position(at);
        let scale = motion.scale;
        let gives_up = |dot: &Point| {
            (dot.x - here).abs() > play::FLEE * scale
                || dot.y - motion.ground_at(dot.x) > laser.big_leap(dot.x)
        };
        let Some(spot) = laser.dot.filter(|dot| !gives_up(dot)) else {
            self.set_phase(Phase::Idle);
            self.strike(Pose::Stand, 0.14, Ease::Out);
            self.chase(at);
            return;
        };
        if spot.x != here {
            self.turn(spot.x > here);
        }
        self.set_phase(Phase::Pounce);
        self.strike(Pose::Stand, 0.1, Ease::Out);
        self.animate(Animation::Pounce);
        let Some(laser) = &self.laser else {
            return;
        };
        let motion = &laser.motion;
        let reach_up = play::REACH_UP * scale;
        let landing = js::clamp(spot.x, motion.min, motion.max);
        let land_y = motion.ground_at(landing);
        let high = js::max(motion.height(at), land_y);
        let grounded = spot.y - motion.ground_at(spot.x) <= reach_up;
        let ceiling = if motion.top_at(spot.x) > 0.0 {
            motion.top_at(spot.x) - high
        } else {
            f64::INFINITY
        };
        let (peak, seconds) = if grounded {
            let hop = if self.random.next() < 1.0 / 3.0 {
                play::HOP_HIGH
            } else {
                1.0
            };
            (
                js::max(0.0, js::min(play::HOP * scale * hop, ceiling)),
                play::LEAP_SECONDS,
            )
        } else {
            let peak = js::max(0.0, js::min(spot.y - high, ceiling));
            (
                peak,
                play::LEAP_SECONDS
                    + (play::BIG_LEAP_SECONDS - play::LEAP_SECONDS)
                        * (peak / js::max(1.0, laser.big_leap(spot.x))),
            )
        };
        let apex = high + peak;
        self.leap(landing, land_y, peak, seconds, at, Then::Nothing);
        self.later(
            at + js::max(play::POUNCE_MS, seconds * 1000.0),
            Then::PounceLanded {
                grounded,
                spot,
                apex,
            },
            at,
            true,
        );
    }

    pub(super) fn pounce_landed(&mut self, grounded: bool, spot: Point, apex: f64, at: f64) {
        let Some(laser) = &mut self.laser else {
            return;
        };
        let scale = laser.motion.scale;
        let reach_up = play::REACH_UP * scale;
        if grounded
            || laser.dot.is_some_and(|now| {
                (now.x - spot.x).abs() <= play::FLEE * scale && (now.y - apex).abs() <= reach_up
            })
        {
            laser.catches = laser.catches.saturating_add(1);
            laser.caught = Some(spot);
        }
        laser.motion.phase = Phase::Idle;
        self.chase(at);
    }
}
