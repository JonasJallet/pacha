mod changes;
mod lying;
mod moving;
mod playing;
mod postures;
mod rhythm;
mod sitting;
mod standing;
mod telling;

use std::collections::VecDeque;
use std::sync::LazyLock;

use super::curve::Tracks;
use super::pose::Pose;

pub(super) use rhythm::KNOCKS;

macro_rules! acts {
    ($($act:ident),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Act {
            $($act,)*
        }

        impl Act {
            pub const ALL: &[Act] = &[$(Act::$act,)*];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Act::$act => stringify!($act),)*
                }
            }
        }
    };
}

acts! {
    Sit, Stand, Loaf, Doze, Curl, Side, Belly, Crouch, Held,
    SitToStand, StandToSit, SitToLoaf, LoafToSit, LoafToStand, StandToLoaf, LoafToDoze, DozeToLoaf,
    DozeToCurl, CurlToLoaf, LoafToSide, SideToLoaf, SideToBelly, BellyToSide, SitToCrouch,
    CrouchToSit, StandToCrouch, CrouchToStand, HeldToCrouch, SitToHeld,
    Groom, Chest, Scratch, Yawn, Look, Tilt, Fly, TailWatch, Listen, Nod,
    Stretch, Arch, Spin, Sniff, Quiver,
    Knead, Purr, Dream, Shift, SideBat, SideStretch, Wake,
    Wave, Knock, Meow, Joy, Sad, Sick, Pet,
    Walk, Trot, Gallop, Stalk, Wiggle, Pounce, Swat, Land, Climb,
    Juggle, Nibble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Posture {
    Sit,
    Stand,
    Loaf,
    Doze,
    Curl,
    Side,
    Belly,
    Crouch,
    Held,
}

impl Posture {
    pub const fn act(self) -> Act {
        match self {
            Posture::Sit => Act::Sit,
            Posture::Stand => Act::Stand,
            Posture::Loaf => Act::Loaf,
            Posture::Doze => Act::Doze,
            Posture::Curl => Act::Curl,
            Posture::Side => Act::Side,
            Posture::Belly => Act::Belly,
            Posture::Crouch => Act::Crouch,
            Posture::Held => Act::Held,
        }
    }

    pub const fn is_lying(self) -> bool {
        matches!(
            self,
            Posture::Loaf | Posture::Doze | Posture::Curl | Posture::Side | Posture::Belly
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Repeats {
    Once,
    Loops,
    Still,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hold {
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) leave: f64,
}

const PET_HOLD: Hold = Hold {
    from: 0.9,
    to: 0.9 + rhythm::STROKE,
    leave: 5.25,
};

const PURR_HOLD: Hold = Hold {
    from: 1.1,
    to: 1.1 + 1.0 / 0.55,
    leave: 3.2,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Life {
    pub(super) gaze: f64,
    pub(super) head: f64,
    pub(super) blink: f64,
    pub(super) breath: f64,
    pub(super) rate: f64,
    pub(super) tail: f64,
    pub(super) hand: bool,
}

impl Life {
    const PLAIN: Life = Life {
        gaze: 1.0,
        head: 1.0,
        blink: 1.0,
        breath: 1.0,
        rate: 0.3,
        tail: 1.0,
        hand: false,
    };
}

pub(super) struct Move {
    pub(super) act: Act,
    pub(super) from: Posture,
    pub(super) to: Posture,
    pub(super) lasts: f64,
    pub(super) repeats: Repeats,
    pub(super) speed: f64,
    pub(super) spins: bool,
    pub(super) hold: Option<Hold>,
    pub(super) life: Life,
    keys: &'static [(f64, Pose)],
    rhythm: Option<fn(&mut Pose, f64, f64)>,
}

impl Move {
    const PLAIN: Move = Move {
        act: Act::Sit,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 4.0,
        repeats: Repeats::Once,
        speed: 0.0,
        spins: false,
        hold: None,
        life: Life::PLAIN,
        keys: &[],
        rhythm: None,
    };

    pub(super) fn is_still(&self) -> bool {
        self.repeats == Repeats::Still
    }

    pub(super) fn loops(&self) -> bool {
        self.repeats != Repeats::Once
    }
}

pub(super) struct Score {
    pub(super) plan: &'static Move,
    tracks: Tracks,
}

impl Score {
    fn new(plan: &'static Move) -> Score {
        Score {
            plan,
            tracks: Tracks::new(plan.keys, plan.lasts, plan.loops()),
        }
    }

    pub(super) fn at(&self, time: f64) -> Pose {
        let mut pose = self.tracks.at(time);
        if let Some(rhythm) = self.plan.rhythm {
            let turns = (time / self.plan.lasts).floor();
            let time = if self.plan.repeats == Repeats::Loops {
                time - turns * self.plan.lasts
            } else {
                time
            };
            rhythm(&mut pose, time, self.plan.lasts);
        }
        pose
    }
}

struct Book {
    resting: Score,
    others: Vec<Score>,
}

static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let others = [
        postures::MOVES,
        changes::MOVES,
        sitting::MOVES,
        standing::MOVES,
        lying::MOVES,
        telling::MOVES,
        moving::MOVES,
        playing::MOVES,
    ]
    .into_iter()
    .flatten()
    .map(Score::new)
    .collect();
    Book {
        resting: Score::new(&postures::SITTING),
        others,
    }
});

pub(super) fn score(act: Act) -> &'static Score {
    let book = &*BOOK;
    book.others
        .iter()
        .find(|score| score.plan.act == act)
        .unwrap_or(&book.resting)
}

impl Act {
    pub fn lasts(self) -> f64 {
        score(self).plan.lasts
    }
}

pub(super) fn way(from: Posture, to: Posture) -> Vec<Act> {
    let mut ways = VecDeque::from([(from, Vec::new())]);
    let mut seen = vec![from];
    while let Some((at, way)) = ways.pop_front() {
        if at == to {
            return way;
        }
        for change in changes::MOVES.iter().filter(|change| change.from == at) {
            if !seen.contains(&change.to) {
                seen.push(change.to);
                let mut further = way.clone();
                further.push(change.act);
                ways.push_back((change.to, further));
            }
        }
    }
    Vec::new()
}
