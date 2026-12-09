use super::input::{CueKind, CueMood, Life};
use super::output::{Animation, Attitude, Ease, Pose, Sound};
use crate::engine::SessionState;

pub(super) const PET_MS: f64 = 1500.0;
pub(super) const HOVER_GAP_MS: f64 = 5000.0;
pub(super) const LATE_MS: f64 = 2000.0;

pub(super) mod play {
    pub(in crate::director) const RUN: f64 = 600.0;
    pub(in crate::director) const WALK: f64 = 220.0;
    pub(in crate::director) const RUN_FROM: f64 = 320.0;
    pub(in crate::director) const REACH: f64 = 100.0;
    pub(in crate::director) const SAME: f64 = 30.0;
    pub(in crate::director) const FLEE: f64 = 250.0;
    pub(in crate::director) const CROUCH_MS: f64 = 180.0;
    pub(in crate::director) const WIGGLE_MS: f64 = 620.0;
    pub(in crate::director) const LEAP_SECONDS: f64 = 0.32;
    pub(in crate::director) const POUNCE_MS: f64 = 420.0;
    pub(in crate::director) const HOP: f64 = 60.0;
    pub(in crate::director) const HOP_HIGH: f64 = 1.8;
    pub(in crate::director) const REACH_UP: f64 = 120.0;
    pub(in crate::director) const SIT: f64 = 340.0;
    pub(in crate::director) const EDGE: f64 = 300.0;
    pub(in crate::director) const CLIMB_MARGIN: f64 = 0.0;
    pub(in crate::director) const CLIMB: f64 = 220.0;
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
    pub(in crate::director) const LAND_MS: f64 = 250.0;
}

pub(super) mod yarn_play {
    pub(in crate::director) const REACH: f64 = 100.0;
    pub(in crate::director) const REACTION_MS: f64 = 300.0;
    pub(in crate::director) const WATCH_CHANCE: f64 = 0.25;
    pub(in crate::director) const WATCH_MS: [f64; 2] = [2000.0, 4000.0];
    pub(in crate::director) const PLAY_MS: [f64; 2] = [3000.0, 6000.0];
    pub(in crate::director) const BEAT_MS: f64 = 300.0;
    pub(in crate::director) const STRIDE_MS: f64 = 50.0;
    pub(in crate::director) const HOP: f64 = 48.0;
    pub(in crate::director) const SETTLE_MS: f64 = 300.0;
    pub(in crate::director) const WIGGLE: f64 = 3.0;
    pub(in crate::director) const WIGGLE_MS: f64 = 900.0;
    pub(in crate::director) const LIFT_CHANCE: f64 = 0.3;
    pub(in crate::director) const LIFT: [f64; 2] = [250.0, 500.0];
    pub(in crate::director) const SWAT_HIT_MS: f64 = 140.0;
    pub(in crate::director) const NAP_REACH: f64 = 1.2;
    pub(in crate::director) const POUNCE_SHARE: f64 = 1.0 / 3.0;
    pub(in crate::director) const JUGGLE_SHARE: f64 = 1.0 / 14.0;
    pub(in crate::director) const NIBBLE_SHARE: f64 = 1.0 / 6.0;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Idle {
    Blink,
    TailSwish,
    Ear,
    Look,
    HeadTilt,
    Snooze,
    Droop,
    Sway,
}

impl Idle {
    pub(super) fn slot(self) -> usize {
        match self {
            Idle::Blink => 0,
            Idle::TailSwish => 1,
            Idle::Ear => 2,
            Idle::Look => 3,
            Idle::HeadTilt => 4,
            Idle::Snooze => 5,
            Idle::Droop => 6,
            Idle::Sway => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rhythm {
    Awake,
    Sleep,
    Slow,
    Sick,
}

pub(super) fn rhythm(rhythm: Rhythm) -> &'static [(Idle, f64, f64)] {
    match rhythm {
        Rhythm::Awake => &[
            (Idle::Blink, 2500.0, 6500.0),
            (Idle::TailSwish, 9000.0, 22000.0),
            (Idle::Ear, 12000.0, 30000.0),
            (Idle::Look, 25000.0, 60000.0),
            (Idle::HeadTilt, 40000.0, 90000.0),
        ],
        Rhythm::Sleep => &[
            (Idle::Snooze, 6500.0, 10500.0),
            (Idle::Ear, 35000.0, 80000.0),
        ],
        Rhythm::Slow => &[
            (Idle::Blink, 4000.0, 8000.0),
            (Idle::Droop, 14000.0, 24000.0),
        ],
        Rhythm::Sick => &[(Idle::Sway, 9000.0, 16000.0)],
    }
}

pub(super) fn pace(life: Life) -> f64 {
    match life {
        Life::Lively => 1.0,
        Life::Calm => 2.5,
        Life::Frozen => f64::NAN,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Entrance {
    pub(super) play: Animation,
    pub(super) after: f64,
    pub(super) moved: bool,
}

const fn step(play: Animation, after: f64) -> Entrance {
    Entrance {
        play,
        after,
        moved: false,
    }
}

const PLOP: &[Entrance] = &[Entrance {
    play: Animation::Plop,
    after: 0.0,
    moved: true,
}];
const DROOP: &[Entrance] = &[step(Animation::Droop, 300.0)];
const SPEAK: &[Entrance] = &[step(Animation::Talk, 150.0), step(Animation::Nod, 900.0)];
const CALL: &[Entrance] = &[step(Animation::Talk, 200.0)];
const INSIST: &[Entrance] = &[step(Animation::Hop, 0.0), step(Animation::Talk, 600.0)];
const JOY: &[Entrance] = &[step(Animation::Hop, 120.0)];
const PARTY: &[Entrance] = &[step(Animation::Hop, 120.0), step(Animation::Hop, 720.0)];
pub(super) const WAKING: &[Entrance] = &[step(Animation::Stretch, 250.0)];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Burst {
    pub(super) play: Animation,
    pub(super) lasts: f64,
    pub(super) every: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Manner {
    pub(super) pose: Pose,
    pub(super) seconds: Option<f64>,
    pub(super) ease: Option<Ease>,
    pub(super) enter: &'static [Entrance],
    pub(super) looping: Option<Animation>,
    pub(super) burst: Option<Burst>,
    pub(super) then: Option<(f64, Attitude)>,
    pub(super) rhythm: Option<Rhythm>,
}

const fn plain(pose: Pose, rhythm: Option<Rhythm>) -> Manner {
    Manner {
        pose,
        seconds: None,
        ease: None,
        enter: &[],
        looping: None,
        burst: None,
        then: None,
        rhythm,
    }
}

pub(super) fn manner(attitude: Attitude) -> Manner {
    match attitude {
        Attitude::Sleep | Attitude::YarnNap => Manner {
            seconds: Some(0.45),
            ease: Some(Ease::Inout),
            enter: PLOP,
            ..plain(Pose::Loaf, Some(Rhythm::Sleep))
        },
        Attitude::Watch | Attitude::Pleased => plain(Pose::Sit, Some(Rhythm::Awake)),
        Attitude::Waiting => plain(Pose::Alert, Some(Rhythm::Awake)),
        Attitude::Error => plain(Pose::Sad, Some(Rhythm::Slow)),
        Attitude::Lament => Manner {
            enter: DROOP,
            ..plain(Pose::Sad, Some(Rhythm::Slow))
        },
        Attitude::Sick => plain(Pose::Sad, Some(Rhythm::Sick)),
        Attitude::Speak => Manner {
            enter: SPEAK,
            ..plain(Pose::Sit, Some(Rhythm::Awake))
        },
        Attitude::Call => Manner {
            enter: CALL,
            burst: Some(Burst {
                play: Animation::Waving,
                lasts: 1800.0,
                every: 7000.0,
            }),
            ..plain(Pose::Wave, Some(Rhythm::Awake))
        },
        Attitude::Insist => Manner {
            enter: INSIST,
            burst: Some(Burst {
                play: Animation::Waving,
                lasts: 1800.0,
                every: 4500.0,
            }),
            ..plain(Pose::Wave, Some(Rhythm::Awake))
        },
        Attitude::Scream => Manner {
            burst: Some(Burst {
                play: Animation::Shake,
                lasts: 0.0,
                every: 2600.0,
            }),
            ..plain(Pose::Scream, None)
        },
        Attitude::Joy => Manner {
            enter: JOY,
            then: Some((1400.0, Attitude::Speak)),
            ..plain(Pose::Happy, None)
        },
        Attitude::Party => Manner {
            enter: PARTY,
            then: Some((1900.0, Attitude::Speak)),
            ..plain(Pose::Happy, None)
        },
        Attitude::Purr => Manner {
            looping: Some(Animation::Purr),
            ..plain(Pose::Happy, None)
        },
        Attitude::PurrAsleep => Manner {
            looping: Some(Animation::Purr),
            ..plain(Pose::Loaf, None)
        },
        Attitude::Play => Manner {
            seconds: Some(0.22),
            ease: Some(Ease::Out),
            ..plain(Pose::Stand, None)
        },
        Attitude::Held => Manner {
            looping: Some(Animation::Dangle),
            seconds: Some(0.15),
            ease: Some(Ease::Out),
            ..plain(Pose::Held, None)
        },
        Attitude::Landed => Manner {
            seconds: Some(0.1),
            ease: Some(Ease::Out),
            ..plain(Pose::Crouch, None)
        },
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
