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
                if self.yarn.is_some() {
                    self.yarn_serve(at);
                } else {
                    self.chase(at);
                }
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

#[cfg(test)]
mod tests {
    use super::super::{Director, DirectorSettings, Field, Life, Scene, YarnPoints};
    use crate::engine::{Mood, SessionState};
    use crate::yarn::Floor;

    const T0: f64 = 1_800_000_000_000.0;

    fn flat() -> Field {
        Field {
            x: 700.0,
            min: 100.0,
            max: 1880.0,
            scale: 0.5,
            top: Some(600.0),
            left: Some(0.0),
            right: Some(2000.0),
            floors: vec![Floor {
                left: 0.0,
                right: 2000.0,
                ground: 0.0,
                top: 600.0,
            }],
            yarn_points: Some(YarnPoints {
                near: [-60.0, 40.0],
                far: [-66.0, 44.0],
                belly: [-70.0, 0.0],
            }),
        }
    }

    fn watching() -> Director {
        let mut director = Director::new(
            DirectorSettings {
                life: Life::Frozen,
                ..DirectorSettings::default()
            },
            3,
            false,
        );
        director.view(
            &Scene {
                sessions: vec![SessionState::Busy],
                badge: false,
                mood: Mood::Calm,
                sick: false,
            },
            T0,
        );
        director
    }

    fn has_pending_moves(director: &Director) -> bool {
        director.queue.iter().any(|item| item.game)
    }

    #[test]
    fn stopping_a_game_forgets_its_pending_moves() {
        let mut laser = watching();
        laser.play(true, Some(&flat()), T0 + 1000.0);
        laser.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
        assert!(has_pending_moves(&laser));
        assert!(laser.stop_game(T0 + 2100.0));
        assert!(!has_pending_moves(&laser), "laser: {:?}", laser.queue);

        let mut yarn = watching();
        yarn.yarn(true, Some(&flat()), T0 + 1000.0);
        assert!(has_pending_moves(&yarn));
        assert!(yarn.stop_yarn(T0 + 1100.0));
        assert!(!has_pending_moves(&yarn), "yarn: {:?}", yarn.queue);
    }
}
