use super::Director;
use super::habits::Habit;
use super::motion::Phase;
use super::output::{Animation, Attitude, CatCommand, Pose, Sound};
use super::tables::{MEOW_GAP_MS, active, awake_ground, manner};
use crate::engine::Mood;

#[derive(Debug, Clone, Copy)]
enum Family {
    Meow,
    Mrrp,
}

impl Family {
    fn of(sound: Sound) -> Family {
        if sound == Sound::Mrrp {
            Family::Mrrp
        } else {
            Family::Meow
        }
    }
}

#[derive(Debug)]
pub(super) struct SoundAt {
    meow: f64,
    mrrp: f64,
}

impl SoundAt {
    pub(super) const NEVER: SoundAt = SoundAt {
        meow: f64::NEG_INFINITY,
        mrrp: f64::NEG_INFINITY,
    };

    fn of(&mut self, family: Family) -> &mut f64 {
        match family {
            Family::Meow => &mut self.meow,
            Family::Mrrp => &mut self.mrrp,
        }
    }
}

fn purrs(attitude: Attitude) -> bool {
    manner(attitude).looping == Some(Animation::Purr)
}

fn asleep(attitude: Attitude) -> bool {
    matches!(
        attitude,
        Attitude::Sleep | Attitude::PurrAsleep | Attitude::YarnNap
    )
}

impl Director {
    fn wanted(&self) -> Attitude {
        let Some(scene) = &self.scene else {
            return Attitude::Sleep;
        };
        if scene.sick {
            return Attitude::Sick;
        }
        if scene.badge {
            if scene.mood == Mood::Error {
                return Attitude::Error;
            }
            return if scene.mood == Mood::Happy {
                Attitude::Pleased
            } else {
                Attitude::Waiting
            };
        }
        if scene.sessions.iter().any(|state| active(*state)) {
            Attitude::Watch
        } else {
            Attitude::Sleep
        }
    }

    pub(super) fn doze_at(&self) -> Option<f64> {
        match (self.calm_at, self.pet_until) {
            (Some(calm_at), None) => Some(calm_at + self.settings.doze_ms),
            _ => None,
        }
    }

    pub(super) fn resolve(&mut self, at: f64, restart: bool) {
        let mut ground = self.wanted();
        if ground == Attitude::Sleep
            && self
                .ground
                .is_some_and(|previous| previous != Attitude::Sleep)
        {
            if self.calm_at.is_none() {
                self.calm_at = Some(at);
            }
            if self.doze_at().is_none_or(|doze| at < doze) {
                ground = Attitude::Watch;
            } else {
                self.calm_at = None;
            }
        } else {
            self.calm_at = None;
        }
        self.ground = Some(ground);

        let mut attitude = ground;
        if self.carried {
            attitude = Attitude::Held;
        } else if self.landing_until.is_some() {
            attitude = Attitude::Landed;
        } else if self.laser.is_some() {
            attitude = Attitude::Play;
        } else if let Some(yarn) = &self.yarn {
            attitude = if yarn.motion.phase == Phase::Nap {
                Attitude::YarnNap
            } else {
                Attitude::Play
            };
        } else if self.pet_until.is_some() {
            attitude = if ground == Attitude::Sleep {
                Attitude::PurrAsleep
            } else {
                Attitude::Purr
            };
        } else if let Some((_, bubble_attitude)) = self.bubble {
            attitude = bubble_attitude;
        }
        if Some(attitude) != self.attitude
            || (restart
                && matches!(self.bubble, Some((_, bubble_attitude)) if bubble_attitude == attitude))
        {
            self.enter(attitude, at);
        }
    }

    fn enter(&mut self, name: Attitude, at: f64) {
        let previous = self.attitude;
        let manner = manner(name);
        self.attitude = Some(name);
        self.queue.clear();
        for looping in std::mem::take(&mut self.loops) {
            self.emit(CatCommand::Stop { name: looping });
        }
        let purring = purrs(name);
        let was_purring = previous.is_some_and(purrs);
        if purring && !was_purring {
            self.emit(CatCommand::Sound { name: Sound::Purr });
        } else if was_purring && !purring {
            self.emit(CatCommand::Hush);
        }

        let slept = previous.is_some_and(asleep);
        let from = self.pose;
        let mut busy = 0.0;
        if !slept
            && asleep(name)
            && previous.is_some()
            && let Some(turn) = self.turns_around()
        {
            busy += self.gesture_of(turn, false);
        }
        let wakes = slept && awake_ground(name) && !self.safe;
        if wakes && from == Some(Pose::Curl) {
            busy += self.gesture_of(Animation::Wake, false);
        }
        self.strike(manner.pose, manner.now || previous.is_none());
        if wakes && from != Some(Pose::Curl) {
            busy += self.gesture_of(Animation::Stretch, false);
        }
        if previous.is_some() {
            for (index, gesture) in manner.enter.iter().enumerate() {
                busy += self.gesture_of(*gesture, index == 0);
            }
        }
        if let Some(looping) = manner.looping {
            self.add_loop(looping);
            self.animate(looping, true);
        }
        self.settle_down(busy, at);
    }

    pub(super) fn gesture_of(&mut self, gesture: Animation, now: bool) -> f64 {
        self.animate(gesture, now);
        gesture.lasts() + gesture.way()
    }

    pub(super) fn add_loop(&mut self, name: Animation) {
        if !self.loops.contains(&name) {
            self.loops.push(name);
        }
    }

    pub(super) fn voice(&mut self, name: Sound, at: f64) {
        let heard = self.sound_at.of(Family::of(name));
        if at - *heard >= MEOW_GAP_MS {
            *heard = at;
            self.emit(CatCommand::Sound { name });
        }
    }

    pub(super) fn emit(&mut self, command: CatCommand) {
        if self.safe && !matches!(command, CatCommand::Pose { .. }) {
            return;
        }
        self.commands.push(command);
    }

    pub(super) fn animate(&mut self, name: Animation, now: bool) {
        self.emit(CatCommand::Play { name, now });
    }

    pub(super) fn habit(&self) -> Option<Habit> {
        self.attitude.and_then(|attitude| manner(attitude).habit)
    }
}
