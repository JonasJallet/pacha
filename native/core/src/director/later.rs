use super::Director;
use super::motion::{Phase, Step};
use super::output::{Animation, Attitude, CatCommand};
use super::tables::Burst;
use crate::yarn::Point;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Later {
    pub(super) at: f64,
    pub(super) then: Then,
    pub(super) game: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Then {
    Play(Animation),
    BubbleAttitude(Attitude),
    EndBurst(Animation),
    Burst(Burst),
    Landed,
    ChaseArrived,
    Pounce,
    PounceLanded {
        grounded: bool,
        spot: Point,
        apex: f64,
    },
    Nothing,
    Chase,
    ClimbStep {
        step: Step,
        direction: f64,
        next: Box<Then>,
    },
    Idle(Box<Then>),
    Hope,
    ClimbDone,
    Slide,
    SlideDown,
    SlideLanded {
        since: f64,
    },
    YarnNext,
    YarnSwat,
    JuggleStart {
        near: Point,
        far: Point,
    },
    JuggleEnd {
        near: Point,
    },
    NibbleStart,
    NibbleEnd,
    SwatHit {
        side: f64,
    },
    YarnLeap,
    YarnLanded {
        side: f64,
    },
    YarnWatchEnd,
    YarnNap,
}

impl Director {
    pub(super) fn later(&mut self, time: f64, then: Then, at: f64, game: bool) {
        if time <= at {
            self.run(then, at);
        } else {
            self.queue.push(Later {
                at: time,
                then,
                game,
            });
        }
    }

    pub(super) fn forget_game(&mut self) {
        self.queue.retain(|item| !item.game);
    }

    pub(super) fn run(&mut self, then: Then, at: f64) {
        match then {
            Then::Play(name) => self.animate(name),
            Then::BubbleAttitude(attitude) => {
                if let Some((_, bubble_attitude)) = &mut self.bubble {
                    *bubble_attitude = attitude;
                }
                self.resolve(at, false);
            }
            Then::EndBurst(name) => {
                self.loops.retain(|looping| *looping != name);
                self.emit(CatCommand::Stop { name });
            }
            Then::Burst(burst) => self.burst(burst, at),
            Then::Landed => {
                self.landing_until = None;
                self.resolve(at, false);
            }
            Then::ChaseArrived => self.chase_arrived(at),
            Then::Pounce => self.pounce(at),
            Then::PounceLanded {
                grounded,
                spot,
                apex,
            } => self.pounce_landed(grounded, spot, apex, at),
            Then::Nothing => {}
            Then::Chase => self.chase(at),
            Then::ClimbStep {
                step,
                direction,
                next,
            } => self.climb_step(step, direction, at, *next),
            Then::Idle(next) => {
                if let Some(motion) = self.motion_mut() {
                    motion.phase = Phase::Idle;
                }
                self.run(*next, at);
            }
            Then::Hope => self.hoped(at),
            Then::ClimbDone => self.climb_done(at),
            Then::Slide => self.slide(at),
            Then::SlideDown => self.slide_down(at),
            Then::SlideLanded { since } => self.slide_landed(since, at),
            Then::YarnNext => self.yarn_next(at),
            Then::YarnSwat => self.yarn_swat(at),
            Then::JuggleStart { near, far } => self.juggle_start(near, far, at),
            Then::JuggleEnd { near } => self.juggle_end(near, at),
            Then::NibbleStart => self.nibble_start(),
            Then::NibbleEnd => self.nibble_end(at),
            Then::SwatHit { side } => self.swat_hit(side, at),
            Then::YarnLeap => self.yarn_leap(at),
            Then::YarnLanded { side } => self.yarn_landed(side, at),
            Then::YarnWatchEnd => self.yarn_watch_end(at),
            Then::YarnNap => self.yarn_nap(at),
        }
    }
}
