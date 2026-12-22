use crate::js::serialize_number;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CatCommand {
    Pose {
        name: Pose,
        #[serde(serialize_with = "serialize_number")]
        seconds: f64,
        ease: Ease,
    },
    Play {
        name: Animation,
    },
    Stop {
        name: Animation,
    },
    Sound {
        name: Sound,
    },
    Hush,
    Playing,
    YarnPlaying,
    Face {
        right: bool,
    },
    Wall {
        side: Option<Side>,
    },
    Move {
        #[serde(serialize_with = "serialize_number")]
        x: f64,
        #[serde(serialize_with = "serialize_number")]
        y: f64,
        #[serde(serialize_with = "serialize_number")]
        seconds: f64,
    },
    Leap {
        #[serde(serialize_with = "serialize_number")]
        x: f64,
        #[serde(serialize_with = "serialize_number")]
        y: f64,
        #[serde(serialize_with = "serialize_number")]
        seconds: f64,
        #[serde(serialize_with = "serialize_number")]
        peak: f64,
    },
    Climb {
        #[serde(serialize_with = "serialize_number")]
        y: f64,
        #[serde(serialize_with = "serialize_number")]
        seconds: f64,
    },
    Played {
        catches: u32,
        #[serde(serialize_with = "serialize_number")]
        x: f64,
    },
    YarnPlayed {
        #[serde(serialize_with = "serialize_number")]
        x: f64,
    },
    Ball {
        #[serde(serialize_with = "crate::yarn::serialize_path")]
        path: Vec<[f64; 3]>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Pose {
    Loaf,
    Sit,
    Alert,
    Sad,
    Wave,
    Scream,
    Happy,
    Stand,
    Held,
    Crouch,
    SitPlay,
    Belly,
    Curious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ease {
    Inout,
    Back,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Animation {
    Plop,
    Droop,
    Talk,
    Nod,
    Waving,
    Hop,
    Shake,
    Purr,
    Dangle,
    Blink,
    TailSwish,
    EarTwitch,
    EarTwitchL,
    Look,
    HeadTilt,
    Snooze,
    Sway,
    Stretch,
    Run,
    Walk,
    Wiggle,
    Pounce,
    Turn,
    Swat,
    SwatUp,
    Nibble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sound {
    Meow,
    MeowLong,
    MeowDouble,
    MeowSad,
    Mrrp,
    Purr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Attitude {
    Sleep,
    Watch,
    Waiting,
    Pleased,
    Error,
    Lament,
    Sick,
    Speak,
    Call,
    Insist,
    Scream,
    Joy,
    Party,
    Purr,
    PurrAsleep,
    Play,
    YarnNap,
    Held,
    Landed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Left,
    Right,
}
