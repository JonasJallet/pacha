use crate::basics::serialize_number;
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
        now: bool,
    },
    Play {
        name: Animation,
        now: bool,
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
    Stroll {
        gait: Stroll,
        #[serde(serialize_with = "serialize_number")]
        far: f64,
        #[serde(serialize_with = "serialize_number")]
        toward: f64,
        rest: Pose,
    },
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
    Doze,
    Curl,
    Side,
    Belly,
    Sit,
    Alert,
    Sad,
    Wave,
    Scream,
    Happy,
    Stand,
    Held,
    Crouch,
    Curious,
}

named!(Pose {
    Loaf => "loaf",
    Doze => "doze",
    Curl => "curl",
    Side => "side",
    Belly => "belly",
    Sit => "sit",
    Alert => "alert",
    Sad => "sad",
    Wave => "wave",
    Scream => "scream",
    Happy => "happy",
    Stand => "stand",
    Held => "held",
    Crouch => "crouch",
    Curious => "curious",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroll {
    Walk,
    Trot,
    Stalk,
}

named!(Stroll {
    Walk => "walk",
    Trot => "trot",
    Stalk => "stalk",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animation {
    Groom,
    Chest,
    Scratch,
    Yawn,
    Look,
    Tilt,
    Fly,
    TailWatch,
    Listen,
    Nod,
    Stretch,
    Arch,
    Spin,
    Sniff,
    Quiver,
    Knead,
    Dream,
    Shift,
    SideBat,
    SideStretch,
    Wake,
    Wave,
    Knock,
    Meow,
    Joy,
    Sad,
    Sick,
    Purr,
    Run,
    Walk,
    Climb,
    Wiggle,
    Swat,
    Juggle,
    Nibble,
}

named!(Animation {
    Groom => "groom",
    Chest => "chest",
    Scratch => "scratch",
    Yawn => "yawn",
    Look => "look",
    Tilt => "tilt",
    Fly => "fly",
    TailWatch => "tailWatch",
    Listen => "listen",
    Nod => "nod",
    Stretch => "stretch",
    Arch => "arch",
    Spin => "spin",
    Sniff => "sniff",
    Quiver => "quiver",
    Knead => "knead",
    Dream => "dream",
    Shift => "shift",
    SideBat => "sideBat",
    SideStretch => "sideStretch",
    Wake => "wake",
    Wave => "wave",
    Knock => "knock",
    Meow => "meow",
    Joy => "joy",
    Sad => "sad",
    Sick => "sick",
    Purr => "purr",
    Run => "run",
    Walk => "walk",
    Climb => "climb",
    Wiggle => "wiggle",
    Swat => "swat",
    Juggle => "juggle",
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
