use super::Director;
use super::output::{Animation, Attitude, CatCommand};
use super::tables::Burst;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Later {
    pub(super) at: f64,
    pub(super) then: Then,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Then {
    Play(Animation),
    BubbleAttitude(Attitude),
    EndBurst(Animation),
    Burst(Burst),
}

impl Director {
    pub(super) fn later(&mut self, time: f64, then: Then, at: f64) {
        if time <= at {
            self.run(then, at);
        } else {
            self.queue.push(Later { at: time, then });
        }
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
        }
    }
}
