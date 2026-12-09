use super::Director;
use super::output::{Animation, Attitude, CatCommand};
use super::tables::Burst;
use crate::yarn::Point;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Later {
    pub(super) at: f64,
    pub(super) then: Then,
    pub(super) game: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Then {
    Play(Animation),
    BubbleAttitude(Attitude),
    EndBurst(Animation),
    Burst(Burst),
    ChaseArrived,
    Pounce,
    PounceLanded {
        grounded: bool,
        spot: Point,
        apex: f64,
    },
    Nothing,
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
                self.bubble_attitude = Some(attitude);
                self.resolve(at, false);
            }
            Then::EndBurst(name) => {
                self.loops.retain(|looping| *looping != name);
                self.emit(CatCommand::Stop { name });
            }
            Then::Burst(burst) => self.burst(burst, at),
            Then::ChaseArrived => self.chase_arrived(at),
            Then::Pounce => self.pounce(at),
            Then::PounceLanded {
                grounded,
                spot,
                apex,
            } => self.pounce_landed(grounded, spot, apex, at),
            Then::Nothing => {}
        }
    }
}
