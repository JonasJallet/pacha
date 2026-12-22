use super::Director;
use super::input::Life;
use super::later::Then;
use super::motion::Phase;
use super::output::{Animation, Attitude, CatCommand, Ease, Sound};
use super::tables::{
    Burst, Entrance, Idle, MEOW_GAP_MS, Rhythm, WAKING, active, awake_ground, manner, pace, rhythm,
};
use crate::engine::Mood;
use crate::js::round_half_up;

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

#[derive(Debug)]
pub(super) struct Played {
    blink: f64,
    tail_swish: f64,
    ear: f64,
    look: f64,
    head_tilt: f64,
    snooze: f64,
    droop: f64,
    sway: f64,
}

impl Played {
    pub(super) const NEVER: Played = Played {
        blink: f64::NEG_INFINITY,
        tail_swish: f64::NEG_INFINITY,
        ear: f64::NEG_INFINITY,
        look: f64::NEG_INFINITY,
        head_tilt: f64::NEG_INFINITY,
        snooze: f64::NEG_INFINITY,
        droop: f64::NEG_INFINITY,
        sway: f64::NEG_INFINITY,
    };

    pub(super) fn of(&mut self, idle: Idle) -> &mut f64 {
        match idle {
            Idle::Blink => &mut self.blink,
            Idle::TailSwish => &mut self.tail_swish,
            Idle::Ear => &mut self.ear,
            Idle::Look => &mut self.look,
            Idle::HeadTilt => &mut self.head_tilt,
            Idle::Snooze => &mut self.snooze,
            Idle::Droop => &mut self.droop,
            Idle::Sway => &mut self.sway,
        }
    }
}

fn purrs(attitude: Attitude) -> bool {
    manner(attitude).looping == Some(Animation::Purr)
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
        if self.spoke {
            self.emit(CatCommand::Stop {
                name: Animation::Talk,
            });
        }
        self.spoke = false;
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

        let moved = Some(manner.pose) != self.pose;
        if moved {
            let first = self.pose.is_none();
            self.pose = Some(manner.pose);
            self.emit(CatCommand::Pose {
                name: manner.pose,
                seconds: if first || self.safe {
                    0.0
                } else {
                    manner.seconds.unwrap_or(0.25)
                },
                ease: manner.ease.unwrap_or(Ease::Back),
            });
        }
        if !self.safe {
            let waking = matches!(
                previous,
                Some(Attitude::Sleep | Attitude::PurrAsleep | Attitude::YarnNap)
            ) && awake_ground(name);
            let entrance: &[Entrance] = if waking {
                WAKING
            } else if previous.is_none() {
                &[]
            } else {
                manner.enter
            };
            for step in entrance {
                if !step.moved || moved {
                    self.later(at + step.after, Then::Play(step.play), at, false);
                }
            }
            if let Some(looping) = manner.looping {
                self.add_loop(looping);
                self.animate(looping);
            }
            if let Some(burst) = manner.burst {
                self.burst(burst, at);
            }
        }
        if let Some((after, attitude)) = manner.then {
            self.later(at + after, Then::BubbleAttitude(attitude), at, false);
        }
        self.schedule(at);
    }

    pub(super) fn burst(&mut self, burst: Burst, at: f64) {
        self.animate(burst.play);
        if burst.lasts > 0.0 {
            self.add_loop(burst.play);
            self.later(at + burst.lasts, Then::EndBurst(burst.play), at, false);
        }
        self.later(at + burst.every, Then::Burst(burst), at, false);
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

    pub(super) fn animate(&mut self, name: Animation) {
        if name == Animation::Talk {
            self.spoke = true;
        }
        self.emit(CatCommand::Play { name });
    }

    pub(super) fn idle(&mut self, idle: Idle, at: f64) {
        *self.played.of(idle) = at;
        let name = match idle {
            Idle::Blink => Animation::Blink,
            Idle::TailSwish => Animation::TailSwish,
            Idle::Ear => self.ear(),
            Idle::Look => Animation::Look,
            Idle::HeadTilt => Animation::HeadTilt,
            Idle::Snooze => Animation::Snooze,
            Idle::Droop => Animation::Droop,
            Idle::Sway => Animation::Sway,
        };
        self.animate(name);
    }

    fn ear(&mut self) -> Animation {
        if self.random.next() < 0.5 {
            Animation::EarTwitch
        } else {
            Animation::EarTwitchL
        }
    }

    pub(super) fn current_rhythm(&self) -> Option<Rhythm> {
        self.attitude.and_then(|attitude| manner(attitude).rhythm)
    }

    pub(super) fn interval(&mut self, idle: Idle) -> Option<f64> {
        let &(_, low, high) = rhythm(self.current_rhythm()?)
            .iter()
            .find(|(name, _, _)| *name == idle)?;
        Some(round_half_up(
            (low + self.random.next() * (high - low)) * pace(self.settings.life),
        ))
    }

    pub(super) fn set_timer(&mut self, idle: Idle, time: f64) {
        if let Some(timer) = self.timers.iter_mut().find(|(name, _)| *name == idle) {
            timer.1 = time;
        } else {
            self.timers.push((idle, time));
        }
    }

    pub(super) fn schedule(&mut self, at: f64) {
        self.timers.clear();
        let Some(life) = self.current_rhythm() else {
            return;
        };
        if self.safe || self.settings.life == Life::Frozen {
            return;
        }
        for &(idle, _, _) in rhythm(life) {
            if let Some(interval) = self.interval(idle) {
                self.set_timer(idle, at + interval);
            }
        }
    }
}
