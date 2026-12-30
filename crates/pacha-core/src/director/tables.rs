use super::habits::Habit;
use super::input::{CueKind, CueMood};
use super::output::{Animation, Attitude, Pose, Sound};
use crate::engine::SessionState;

pub(super) const PET_MS: f64 = 1500.0;
pub(super) const HOVER_GAP_MS: f64 = 5000.0;
pub(super) const MEOW_GAP_MS: f64 = 5000.0;
pub(super) const LANDING_MS: f64 = 600.0;
pub(super) const LATE_MS: f64 = 2000.0;

pub(super) mod play {
    pub(in crate::director) const RUN: f64 = 600.0;
    pub(in crate::director) const WALK: f64 = 220.0;
    pub(in crate::director) const RUN_FROM: f64 = 320.0;
    pub(in crate::director) const REACH: f64 = 100.0;
    pub(in crate::director) const SAME: f64 = 30.0;
    pub(in crate::director) const FLEE: f64 = 250.0;
    pub(in crate::director) const CROUCH_MS: f64 = 400.0;
    pub(in crate::director) const WIGGLE_MS: f64 = 850.0;
    pub(in crate::director) const LEAP_SECONDS: f64 = 0.5;
    pub(in crate::director) const POUNCE_MS: f64 = 620.0;
    pub(in crate::director) const HOP: f64 = 60.0;
    pub(in crate::director) const HOP_HIGH: f64 = 1.8;
    pub(in crate::director) const REACH_UP: f64 = 120.0;
    pub(in crate::director) const SIT: f64 = 340.0;
    pub(in crate::director) const EDGE: f64 = 300.0;
    pub(in crate::director) const CLIMB_MARGIN: f64 = 0.0;
    pub(in crate::director) const CLIMB: f64 = 180.0;
    pub(in crate::director) const BIG_LEAP_SECONDS: f64 = 0.75;
    pub(in crate::director) const DROP_SECONDS: f64 = 0.3;
    pub(in crate::director) const WATCH_MIN: f64 = 3000.0;
    pub(in crate::director) const WATCH_MAX: f64 = 5000.0;
    pub(in crate::director) const STEP_MIN: f64 = 4.0;
    pub(in crate::director) const STEP_LAND: f64 = 30.0;
    pub(in crate::director) const STEP_DOWN_PEAK: f64 = 20.0;
    pub(in crate::director) const STEP_DOWN_SECONDS: f64 = 0.35;
    pub(in crate::director) const STEP_UP_PEAK: f64 = 30.0;
    pub(in crate::director) const STEP_UP_SECONDS: f64 = 0.45;
    pub(in crate::director) const CLIMB_MAX: f64 = 260.0;
    pub(in crate::director) const CLING_MS: f64 = 350.0;
    pub(in crate::director) const SLIDE_SECONDS: f64 = 0.5;
    pub(in crate::director) const RETRY_MS: f64 = 1500.0;
    pub(in crate::director) const LAND_MS: f64 = 500.0;
}

pub(super) mod yarn_play {
    pub(in crate::director) const REACH: f64 = 100.0;
    pub(in crate::director) const REACTION_MS: f64 = 300.0;
    pub(in crate::director) const WATCH_CHANCE: f64 = 0.25;
    pub(in crate::director) const WATCH_MS: [f64; 2] = [2500.0, 4500.0];
    pub(in crate::director) const PLAY_MS: [f64; 2] = [3000.0, 6000.0];
    pub(in crate::director) const BEAT_MS: f64 = 312.5;
    pub(in crate::director) const STRIDE_MS: f64 = 62.5;
    pub(in crate::director) const HOP: f64 = 74.0;
    pub(in crate::director) const SIT_MS: f64 = 800.0;
    pub(in crate::director) const SETTLE_MS: f64 = 625.0;
    pub(in crate::director) const FALL_MS: f64 = 312.5;
    pub(in crate::director) const WIGGLE: f64 = 2.8;
    pub(in crate::director) const WIGGLE_MS: f64 = 2500.0 / 3.0;
    pub(in crate::director) const LIFT_CHANCE: f64 = 0.3;
    pub(in crate::director) const LIFT: [f64; 2] = [250.0, 500.0];
    pub(in crate::director) const SWAT_HIT_MS: f64 = 280.0;
    pub(in crate::director) const NAP_REACH: f64 = 1.2;
    pub(in crate::director) const POUNCE_SHARE: f64 = 1.0 / 3.0;
    pub(in crate::director) const JUGGLE_SHARE: f64 = 1.0 / 14.0;
    pub(in crate::director) const NIBBLE_SHARE: f64 = 1.0 / 6.0;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Manner {
    pub(super) pose: Pose,
    pub(super) now: bool,
    pub(super) enter: &'static [Animation],
    pub(super) looping: Option<Animation>,
    pub(super) habit: Option<Habit>,
}

const fn usual(pose: Pose, habit: Habit) -> Manner {
    Manner {
        pose,
        now: false,
        enter: &[],
        looping: None,
        habit: Some(habit),
    }
}

const fn sudden(pose: Pose, enter: &'static [Animation], habit: Option<Habit>) -> Manner {
    Manner {
        pose,
        now: true,
        enter,
        looping: None,
        habit,
    }
}

const fn purring(pose: Pose) -> Manner {
    Manner {
        looping: Some(Animation::Purr),
        ..sudden(pose, &[], None)
    }
}

pub(super) const fn manner(attitude: Attitude) -> Manner {
    match attitude {
        Attitude::Sleep | Attitude::YarnNap => usual(Pose::Loaf, Habit::Rest),
        Attitude::Watch | Attitude::Pleased => usual(Pose::Sit, Habit::Work),
        Attitude::Waiting => usual(Pose::Alert, Habit::Wait),
        Attitude::Error => usual(Pose::Sad, Habit::Sorry),
        Attitude::Lament => sudden(Pose::Sad, &[Animation::Sad], Some(Habit::Sorry)),
        Attitude::Sick => sudden(Pose::Sad, &[Animation::Sick], Some(Habit::Sick)),
        Attitude::Speak => sudden(
            Pose::Sit,
            &[Animation::Meow, Animation::Nod],
            Some(Habit::Work),
        ),
        Attitude::Call => sudden(Pose::Wave, &[Animation::Knock], Some(Habit::Call)),
        Attitude::Insist => sudden(Pose::Wave, &[Animation::Knock], Some(Habit::Insist)),
        Attitude::Scream => sudden(
            Pose::Scream,
            &[Animation::Meow, Animation::Knock],
            Some(Habit::Scream),
        ),
        Attitude::Joy => sudden(
            Pose::Happy,
            &[Animation::Joy, Animation::Quiver],
            Some(Habit::Work),
        ),
        Attitude::Party => sudden(
            Pose::Happy,
            &[Animation::Joy, Animation::Joy, Animation::Quiver],
            Some(Habit::Work),
        ),
        Attitude::Purr => purring(Pose::Happy),
        Attitude::PurrAsleep => purring(Pose::Loaf),
        Attitude::Play => sudden(Pose::Stand, &[], None),
        Attitude::Held => sudden(Pose::Held, &[], None),
        Attitude::Landed => sudden(Pose::Crouch, &[], None),
    }
}

pub(super) fn bubble_attitude(mood: CueMood) -> Attitude {
    match mood {
        CueMood::Waiting => Attitude::Call,
        CueMood::Insisting => Attitude::Insist,
        CueMood::Shouting => Attitude::Scream,
        CueMood::Error => Attitude::Lament,
        CueMood::Happy => Attitude::Joy,
        CueMood::Party => Attitude::Party,
        CueMood::Sick => Attitude::Sick,
        CueMood::Other => Attitude::Speak,
    }
}

pub(super) fn active(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Busy | SessionState::Permission | SessionState::Question
    )
}

pub(super) fn awake_ground(attitude: Attitude) -> bool {
    matches!(
        attitude,
        Attitude::Watch | Attitude::Waiting | Attitude::Pleased
    )
}

pub fn sound_for(kind: CueKind, mood: CueMood) -> Option<Sound> {
    match kind {
        CueKind::Permission | CueKind::Question => Some(call_sound(mood)),
        CueKind::Failed => Some(Sound::MeowSad),
        CueKind::Done | CueKind::DoneMany | CueKind::Test => Some(Sound::Mrrp),
        CueKind::Other => None,
    }
}

fn call_sound(mood: CueMood) -> Sound {
    match mood {
        CueMood::Insisting => Sound::MeowLong,
        CueMood::Shouting => Sound::MeowDouble,
        _ => Sound::Meow,
    }
}
