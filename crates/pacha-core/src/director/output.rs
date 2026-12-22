use crate::js::serialize_number;
use crate::named::named;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

named!(Pose {
    Loaf => "loaf",
    Sit => "sit",
    Alert => "alert",
    Sad => "sad",
    Wave => "wave",
    Scream => "scream",
    Happy => "happy",
    Stand => "stand",
    Held => "held",
    Crouch => "crouch",
    SitPlay => "sitPlay",
    Belly => "belly",
    Curious => "curious",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    Inout,
    Back,
    Out,
}

named!(Ease {
    Inout => "inout",
    Back => "back",
    Out => "out",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

named!(Animation {
    Plop => "plop",
    Droop => "droop",
    Talk => "talk",
    Nod => "nod",
    Waving => "waving",
    Hop => "hop",
    Shake => "shake",
    Purr => "purr",
    Dangle => "dangle",
    Blink => "blink",
    TailSwish => "tailSwish",
    EarTwitch => "earTwitch",
    EarTwitchL => "earTwitchL",
    Look => "look",
    HeadTilt => "headTilt",
    Snooze => "snooze",
    Sway => "sway",
    Stretch => "stretch",
    Run => "run",
    Walk => "walk",
    Wiggle => "wiggle",
    Pounce => "pounce",
    Turn => "turn",
    Swat => "swat",
    SwatUp => "swatUp",
    Nibble => "nibble",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Meow,
    MeowLong,
    MeowDouble,
    MeowSad,
    Mrrp,
    Purr,
}

named!(Sound {
    Meow => "meow",
    MeowLong => "meowLong",
    MeowDouble => "meowDouble",
    MeowSad => "meowSad",
    Mrrp => "mrrp",
    Purr => "purr",
});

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

named!(Side {
    Left => "left",
    Right => "right",
});
