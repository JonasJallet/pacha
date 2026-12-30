use super::Director;
use super::input::Life;
use super::output::{Animation, CatCommand, Pose, Stroll};
use super::tables::{LATE_MS, active};

const FIRST_MS: f64 = 1200.0;
const CALM_PACE: f64 = 5.0;
const LAZY_MS: f64 = 2500.0;
const REMEMBERED: usize = 6;

const FAR: [f64; 2] = [130.0, 460.0];
const TROT_CHANCE: f64 = 0.25;
const LOAF_CHANCE: f64 = 0.3;
const WALK_SPEED: f64 = 78.0;
const TROT_SPEED: f64 = 230.0;
const STROLL_MS: f64 = 3600.0;
const HUNT_MS: f64 = 6500.0;

const SPIN_CHANCE: f64 = 0.5;
const SIDE_CHANCE: f64 = 0.22;
const SETTLE_MS: f64 = 5000.0;
const BELLY_MS: f64 = 3500.0;
const REST_MS: [f64; 2] = [8000.0, 24_000.0];
const PLACE_TURNS: u32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Habit {
    Work,
    Call,
    Insist,
    Scream,
    Wait,
    Sorry,
    Sick,
    Rest,
}

impl Habit {
    pub(super) fn is_signal(self) -> bool {
        matches!(self, Habit::Call | Habit::Insist | Habit::Scream)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Deed {
    Play(Animation),
    Roam,
    Hunt,
}

use Animation::{
    Arch, Chest, Dream, Fly, Groom, Knead, Knock, Listen, Look, Quiver, Sad, Scratch, Shift,
    SideBat, SideStretch, Sniff, Spin, Stretch, TailWatch, Tilt, Wave, Yawn,
};

const WORK: &[(Deed, f64)] = &[
    (Deed::Play(Groom), 3.0),
    (Deed::Play(Look), 2.2),
    (Deed::Play(Fly), 1.6),
    (Deed::Play(TailWatch), 1.6),
    (Deed::Play(Listen), 1.5),
    (Deed::Play(Tilt), 1.3),
    (Deed::Play(Chest), 1.4),
    (Deed::Play(Scratch), 1.5),
    (Deed::Play(Yawn), 0.8),
    (Deed::Roam, 3.0),
    (Deed::Play(Stretch), 1.3),
    (Deed::Play(Arch), 0.7),
    (Deed::Play(Quiver), 0.8),
    (Deed::Play(Sniff), 1.0),
    (Deed::Play(Knead), 1.5),
    (Deed::Hunt, 1.1),
];

const CALM: &[(Deed, f64)] = &[
    (Deed::Play(Groom), 3.0),
    (Deed::Play(Look), 2.0),
    (Deed::Play(TailWatch), 1.6),
    (Deed::Play(Listen), 1.5),
    (Deed::Play(Tilt), 1.3),
    (Deed::Play(Chest), 1.4),
    (Deed::Play(Yawn), 0.8),
    (Deed::Play(Knead), 1.0),
];

const QUIET: &[(Deed, f64)] = &[
    (Deed::Play(Look), 2.0),
    (Deed::Play(Listen), 1.5),
    (Deed::Play(Tilt), 1.5),
    (Deed::Play(TailWatch), 1.0),
];

const SORRY: &[(Deed, f64)] = &[
    (Deed::Play(Sad), 2.0),
    (Deed::Play(Look), 1.0),
    (Deed::Play(Listen), 1.0),
    (Deed::Play(Tilt), 1.0),
    (Deed::Play(Groom), 1.0),
    (Deed::Play(Chest), 1.0),
];

const CURLED: &[(Deed, f64)] = &[(Deed::Play(Dream), 2.0), (Deed::Play(Shift), 1.4)];
const ON_THE_SIDE: &[(Deed, f64)] = &[(Deed::Play(SideStretch), 1.6), (Deed::Play(SideBat), 1.0)];

impl Animation {
    pub fn lasts(self) -> f64 {
        match self {
            Animation::Groom => 5800.0,
            Animation::Knock => 5200.0,
            Animation::Knead | Animation::Sick => 5000.0,
            Animation::Look | Animation::TailWatch => 4800.0,
            Animation::Dream | Animation::Wake => 4600.0,
            Animation::Sad => 4400.0,
            Animation::Fly => 4200.0,
            Animation::Chest => 3800.0,
            Animation::Stretch | Animation::Shift | Animation::SideBat | Animation::Wave => 3400.0,
            Animation::Scratch => 3200.0,
            Animation::Listen | Animation::Sniff | Animation::SideStretch => 3000.0,
            Animation::Yawn | Animation::Tilt => 2600.0,
            Animation::Spin | Animation::Quiver => 2400.0,
            Animation::Arch => 2300.0,
            Animation::Meow | Animation::Joy => 1900.0,
            Animation::Swat => 1300.0,
            Animation::Nod => 1200.0,
            Animation::Wiggle => 1150.0,
            Animation::Purr
            | Animation::Run
            | Animation::Walk
            | Animation::Climb
            | Animation::Juggle
            | Animation::Nibble => 0.0,
        }
    }

    pub(super) fn way(self) -> f64 {
        match self {
            Animation::Stretch
            | Animation::Arch
            | Animation::Spin
            | Animation::Sniff
            | Animation::Quiver => 800.0,
            Animation::Knead => 1100.0,
            _ => 0.0,
        }
    }
}

fn lerp(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

impl Director {
    pub(super) fn next_gesture(&self) -> Option<f64> {
        self.gesture_at
    }

    pub(super) fn settle_down(&mut self, busy: f64, at: f64) {
        self.gesture_at = None;
        self.turns = 0;
        let Some(habit) = self.habit() else {
            return;
        };
        if self.safe || (self.settings.life == Life::Frozen && !habit.is_signal()) {
            return;
        }
        let wait = match habit {
            Habit::Rest => SETTLE_MS,
            _ => FIRST_MS,
        };
        self.gesture_at = Some(at + busy + wait);
    }

    pub(super) fn put_off(&mut self, busy: f64, at: f64) {
        if self.gesture_at.is_some() {
            self.gesture_at = Some(at + busy + FIRST_MS);
        }
    }

    pub(super) fn gesture_due(&mut self, at: f64) {
        let Some(due) = self.gesture_at.filter(|due| *due <= at) else {
            return;
        };
        let Some(habit) = self.habit() else {
            self.gesture_at = None;
            return;
        };
        let busy = if at - due <= LATE_MS {
            self.act_by(habit)
        } else {
            0.0
        };
        self.turns = self.turns.saturating_add(1);
        let wait = self.pause(habit);
        self.gesture_at = Some(at + (busy + wait).round());
    }

    fn act_by(&mut self, habit: Habit) -> f64 {
        match habit {
            Habit::Work => {
                let deed = self.pick(if self.settings.life == Life::Lively {
                    WORK
                } else {
                    CALM
                });
                self.act(deed)
            }
            Habit::Scream => self.call(),
            Habit::Call | Habit::Insist => {
                let eager = if habit == Habit::Call { 4 } else { 8 };
                let frozen = self.settings.life == Life::Frozen;
                if frozen || self.turns < eager || self.turns.is_multiple_of(3) {
                    self.call()
                } else {
                    let deed = self.pick(QUIET);
                    self.act(deed)
                }
            }
            Habit::Wait => {
                if self.turns.is_multiple_of(4) {
                    self.call()
                } else {
                    let deed = self.pick(QUIET);
                    self.act(deed)
                }
            }
            Habit::Sorry => {
                let deed = self.pick(SORRY);
                self.act(deed)
            }
            Habit::Sick => self.act(Deed::Play(Animation::Sick)),
            Habit::Rest => self.rest(),
        }
    }

    fn pause(&mut self, habit: Habit) -> f64 {
        let draw = self.random.next();
        let wait = match habit {
            Habit::Work => {
                let sessions = self.scene.as_ref().map_or(0, |scene| {
                    scene
                        .sessions
                        .iter()
                        .filter(|state| active(**state))
                        .count()
                });
                let busy = f64::from(u8::try_from(sessions.min(4)).unwrap_or(4)) / 4.0;
                lerp(1600.0, 500.0, busy)
                    + draw * lerp(2400.0, 1100.0, busy)
                    + if sessions == 0 { LAZY_MS } else { 0.0 }
            }
            Habit::Call if self.turns < 4 => 2200.0,
            Habit::Insist if self.turns < 8 => 1200.0,
            Habit::Scream => 400.0,
            Habit::Call | Habit::Insist | Habit::Wait => lerp(3000.0, 7000.0, draw),
            Habit::Sorry => lerp(2500.0, 6000.0, draw),
            Habit::Sick => lerp(3000.0, 8000.0, draw),
            Habit::Rest => match self.pose {
                Some(Pose::Loaf | Pose::Doze) => SETTLE_MS,
                Some(Pose::Belly) => BELLY_MS,
                _ => lerp(REST_MS[0], REST_MS[1], draw),
            },
        };
        if self.settings.life == Life::Calm && !habit.is_signal() {
            wait * CALM_PACE
        } else {
            wait
        }
    }

    fn call(&mut self) -> f64 {
        let gesture = if self.turns.is_multiple_of(2) {
            Wave
        } else {
            Knock
        };
        self.act(Deed::Play(gesture))
    }

    fn act(&mut self, deed: Deed) -> f64 {
        match deed {
            Deed::Play(gesture) => self.gesture_of(gesture, false),
            Deed::Roam => {
                let far = lerp(FAR[0], FAR[1], self.random.next()).round();
                let (gait, speed) = if self.random.next() < TROT_CHANCE {
                    (Stroll::Trot, TROT_SPEED)
                } else {
                    (Stroll::Walk, WALK_SPEED)
                };
                let rest = if self.random.next() < LOAF_CHANCE {
                    Pose::Loaf
                } else {
                    Pose::Sit
                };
                self.stroll(gait, far, rest);
                STROLL_MS + far / speed * 1000.0
            }
            Deed::Hunt => {
                self.stroll(Stroll::Stalk, 0.0, Pose::Sit);
                HUNT_MS
            }
        }
    }

    fn stroll(&mut self, gait: Stroll, far: f64, rest: Pose) {
        let toward = self.random.next();
        self.emit(CatCommand::Stroll {
            gait,
            far,
            toward,
            rest,
        });
    }

    fn rest(&mut self) -> f64 {
        let place = self.pose.unwrap_or(Pose::Loaf);
        match place {
            Pose::Doze => self.lie(Pose::Curl),
            Pose::Belly => self.lie(Pose::Side),
            Pose::Curl | Pose::Side if self.turns >= PLACE_TURNS => {
                self.turns = 0;
                self.lie(Pose::Loaf)
            }
            Pose::Curl => {
                let deed = self.pick(CURLED);
                self.act(deed)
            }
            Pose::Side if self.random.next() < SIDE_CHANCE => self.lie(Pose::Belly),
            Pose::Side => {
                let deed = self.pick(ON_THE_SIDE);
                self.act(deed)
            }
            _ if self.random.next() < SIDE_CHANCE => self.lie(Pose::Side),
            _ => self.lie(Pose::Doze),
        }
    }

    fn lie(&mut self, place: Pose) -> f64 {
        self.strike(place, false);
        match place {
            Pose::Doze => 3400.0,
            _ => 1500.0,
        }
    }

    pub(super) fn turns_around(&mut self) -> Option<Animation> {
        (self.settings.life == Life::Lively && self.random.next() < SPIN_CHANCE).then_some(Spin)
    }

    fn pick(&mut self, deeds: &[(Deed, f64)]) -> Deed {
        let fresh: Vec<(Deed, f64)> = deeds
            .iter()
            .copied()
            .filter(|(deed, _)| !self.recent.contains(deed))
            .collect();
        let whole: f64 = fresh.iter().map(|(_, weight)| weight).sum();
        let mut left = self.random.next() * whole;
        let mut picked = fresh.first().or(deeds.first()).map(|(deed, _)| *deed);
        for (deed, weight) in fresh {
            picked = Some(deed);
            left -= weight;
            if left <= 0.0 {
                break;
            }
        }
        let deed = picked.unwrap_or(Deed::Play(Look));
        self.recent.push(deed);
        while self.recent.len() > REMEMBERED.min(deeds.len().saturating_sub(1)) {
            self.recent.remove(0);
        }
        deed
    }
}
