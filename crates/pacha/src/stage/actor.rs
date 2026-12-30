use pacha_core::director::{Animation, Pose, Stroll};
use pacha_puppet::cat::{Act, Cat, Marks, Outfit, Posture, View, draw};
use pacha_puppet::tiny_skia::Pixmap;

use super::motion::Rise;

const RANGE: f64 = 400.0;
const SMALLEST_WAY: f64 = 24.0;
const NARROW: f64 = 80.0;
const HUNT_ROOM: f64 = 330.0;
const STALK_SECONDS: f64 = 1.6;
const REST_AFTER_HUNT: f64 = 0.5;
const HUNG: f64 = 70.0;
const QUEUE: usize = 3;
const AT_REST: f64 = 0.5;
const QUICK: f64 = 1.0 / 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Room {
    pub(super) left: f64,
    pub(super) right: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Walk {
    Going {
        gait: Act,
        to: f64,
        right: bool,
        rest: Act,
    },
    Stalking {
        left: f64,
    },
    Pouncing,
    Pounced {
        left: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Carried {
    from: (f64, f64),
    offset: f64,
}

#[derive(Debug)]
pub(super) struct Actor {
    cat: Cat,
    time: Option<f64>,
    origin: f64,
    game: Option<Carried>,
    walk: Option<Walk>,
    hand: Option<(f64, f64)>,
    portrait: bool,
}

fn held(pose: Pose) -> Act {
    match pose {
        Pose::Loaf => Act::Loaf,
        Pose::Doze => Act::Doze,
        Pose::Curl => Act::Curl,
        Pose::Side => Act::Side,
        Pose::Belly => Act::Belly,
        Pose::Stand => Act::Stand,
        Pose::Held => Act::Held,
        Pose::Crouch => Act::Crouch,
        Pose::Sit
        | Pose::Alert
        | Pose::Sad
        | Pose::Wave
        | Pose::Scream
        | Pose::Happy
        | Pose::Curious => Act::Sit,
    }
}

fn portrait(pose: Pose) -> (Act, f64) {
    match pose {
        Pose::Alert => (Act::Listen, 1.4),
        Pose::Sad => (Act::Sad, 2.2),
        Pose::Wave => (Act::Wave, 1.7),
        Pose::Scream => (Act::Meow, 0.9),
        Pose::Happy => (Act::Pet, 2.6),
        _ => (held(pose), 0.0),
    }
}

pub(super) fn act_of(animation: Animation) -> Act {
    match animation {
        Animation::Groom => Act::Groom,
        Animation::Chest => Act::Chest,
        Animation::Scratch => Act::Scratch,
        Animation::Yawn => Act::Yawn,
        Animation::Look => Act::Look,
        Animation::Tilt => Act::Tilt,
        Animation::Fly => Act::Fly,
        Animation::TailWatch => Act::TailWatch,
        Animation::Listen => Act::Listen,
        Animation::Nod => Act::Nod,
        Animation::Stretch => Act::Stretch,
        Animation::Arch => Act::Arch,
        Animation::Spin => Act::Spin,
        Animation::Sniff => Act::Sniff,
        Animation::Quiver => Act::Quiver,
        Animation::Knead => Act::Knead,
        Animation::Dream => Act::Dream,
        Animation::Shift => Act::Shift,
        Animation::SideBat => Act::SideBat,
        Animation::SideStretch => Act::SideStretch,
        Animation::Wake => Act::Wake,
        Animation::Wave => Act::Wave,
        Animation::Knock => Act::Knock,
        Animation::Meow => Act::Meow,
        Animation::Joy => Act::Joy,
        Animation::Sad => Act::Sad,
        Animation::Sick => Act::Sick,
        Animation::Purr => Act::Pet,
        Animation::Run => Act::Gallop,
        Animation::Walk => Act::Trot,
        Animation::Climb => Act::Climb,
        Animation::Wiggle => Act::Wiggle,
        Animation::Swat => Act::Swat,
        Animation::Juggle => Act::Juggle,
        Animation::Nibble => Act::Nibble,
    }
}

impl Actor {
    pub(super) fn new(seed: u32) -> Actor {
        Actor {
            cat: Cat::new(Act::Sit, seed),
            time: None,
            origin: 0.0,
            game: None,
            walk: None,
            hand: None,
            portrait: false,
        }
    }

    #[cfg(test)]
    pub(super) fn act(&self) -> Act {
        self.cat.act()
    }

    pub(super) fn is_right(&self) -> bool {
        self.cat.is_right()
    }

    pub(super) fn be_still(&mut self, still: bool, portrait: bool) {
        self.portrait = portrait;
        self.cat.enliven(!still && !portrait);
        if still && self.cat.posture() == Posture::Belly {
            self.cat.play(Act::Loaf, true);
        }
    }

    pub(super) fn pose(&mut self, pose: Pose, now: bool) {
        let now = self.walk.take().is_some() || now;
        if self.portrait {
            let (act, moment) = portrait(pose);
            self.cat.portray(act, moment);
            return;
        }
        let act = held(pose);
        let landing = act == Act::Crouch && self.cat.act() == Act::Land;
        self.cat.play(act, now && !landing);
    }

    pub(super) fn play(&mut self, animation: Animation, now: bool) {
        if self.portrait {
            return;
        }
        if !now && (self.walk.is_some() || self.cat.awaits() >= QUEUE) {
            return;
        }
        self.walk = None;
        let act = act_of(animation);
        match animation {
            Animation::Run | Animation::Walk | Animation::Climb => self.cat.dash(act),
            Animation::Purr => {
                let act = if self.cat.posture().is_lying() {
                    Act::Purr
                } else {
                    act
                };
                self.cat.play(act, true);
                self.hand = Some(self.hand.unwrap_or((0.0, 0.9)));
                self.cat.stroke(self.hand);
            }
            Animation::Juggle | Animation::Nibble => {
                self.cat.play(act, true);
                self.cat.keep(true);
            }
            _ => self.cat.play(act, now),
        }
    }

    pub(super) fn stop(&mut self, animation: Animation) {
        match animation {
            Animation::Run | Animation::Walk => self.cat.play(Act::Stand, true),
            Animation::Climb => self.cat.go_at(0.0),
            Animation::Purr => {
                self.hand = None;
                self.cat.stroke(None);
            }
            Animation::Juggle | Animation::Nibble => self.cat.keep(false),
            _ => {}
        }
    }

    pub(super) fn go_at(&mut self, units_per_second: f64) {
        self.cat.go_at(units_per_second);
    }

    pub(super) fn leap(&mut self, seconds: f64) {
        self.cat.leap(seconds);
    }

    pub(super) fn land(&mut self, fall: f64) {
        self.cat.land(fall);
    }

    pub(super) fn stand_up(&mut self) {
        self.cat.dash(Act::Land);
    }

    pub(super) fn face(&mut self, right: bool) {
        self.cat.face(right);
    }

    pub(super) fn watch(&mut self, target: Option<(f64, f64)>) {
        self.cat.watch(target);
    }

    pub(super) fn feel(&mut self, hand: Option<(f64, f64)>) {
        if self.hand.is_some() && hand.is_some() {
            self.hand = hand;
            self.cat.stroke(hand);
        }
    }

    pub(super) fn stroll(&mut self, asked: (Stroll, f64, f64), rest: Pose, room: Room) {
        let (gait, far, toward) = asked;
        if self.portrait || self.walk.is_some() || self.game.is_some() {
            return;
        }
        let here = self.offset();
        let left = (here - room.left.max(-RANGE)).max(0.0);
        let right = (room.right.min(RANGE) - here).max(0.0);
        if gait == Stroll::Stalk {
            let goes_right = right > left;
            if left.max(right) < HUNT_ROOM {
                self.cat.play(Act::TailWatch, false);
                return;
            }
            self.set_off(Act::Stalk, goes_right);
            self.walk = Some(Walk::Stalking {
                left: STALK_SECONDS,
            });
            return;
        }
        let mut goes_right = toward * (left + right) < right;
        if (if goes_right { right } else { left }) < NARROW {
            goes_right = !goes_right;
        }
        let far = far.min(if goes_right { right } else { left });
        if far < SMALLEST_WAY {
            self.cat.play(Act::Look, false);
            return;
        }
        let gait = if gait == Stroll::Trot {
            Act::Trot
        } else {
            Act::Walk
        };
        self.set_off(gait, goes_right);
        self.walk = Some(Walk::Going {
            gait,
            to: self.cat.x() + if goes_right { far } else { -far },
            right: goes_right,
            rest: held(rest),
        });
    }

    fn set_off(&mut self, gait: Act, right: bool) {
        self.cat.play(Act::Stand, false);
        self.cat.play(gait, false);
        self.cat.face(right);
    }

    pub(super) fn is_away(&self) -> bool {
        self.walk.is_some()
    }

    pub(super) fn stay(&mut self) {
        if self.walk.take().is_some() {
            self.cat.play(Act::Stand, true);
            self.cat.play(Act::Sit, false);
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.cat.x() - self.origin
    }

    pub(super) fn is_home(&mut self) {
        self.origin = self.cat.x();
    }

    pub(super) fn stay_in(&mut self, room: Room) {
        self.stay();
        let offset = self.offset();
        let kept = offset.clamp(room.left.min(0.0), room.right.max(0.0));
        self.origin += offset - kept;
    }

    pub(super) fn carry_to(&mut self, x: f64, y: f64) {
        let here = Carried {
            from: (self.cat.x() - x, -y),
            offset: self.offset(),
        };
        let (from_x, from_y) = self.game.get_or_insert(here).from;
        self.walk = None;
        self.cat.pin(true);
        self.cat.carry_to(from_x + x, from_y + y);
    }

    pub(super) fn hang(&mut self, hung: bool) {
        self.cat.hang(if hung { HUNG } else { 0.0 });
    }

    pub(super) fn put_down(&mut self) {
        if let Some(carried) = self.game.take() {
            self.origin = self.cat.x() - carried.offset;
            self.cat.pin(false);
            self.cat.hang(0.0);
        }
    }

    pub(super) fn advance(&mut self, at: f64) {
        let since = at - self.time.unwrap_or(at);
        self.time = Some(at);
        if since <= 0.0 {
            return;
        }
        self.cat.advance(since);
        self.walk_on(since);
    }

    fn walk_on(&mut self, since: f64) {
        let Some(walk) = self.walk else {
            return;
        };
        self.walk = match walk {
            Walk::Going {
                gait,
                to,
                right,
                rest,
            } => {
                let left = if right {
                    to - self.cat.x()
                } else {
                    self.cat.x() - to
                };
                let brakes = if gait == Act::Trot { 34.0 } else { 10.0 };
                if self.cat.act() == gait && left <= brakes {
                    self.cat.play(Act::Stand, true);
                    self.cat.play(rest, false);
                    None
                } else {
                    Some(walk)
                }
            }
            Walk::Stalking { left } => {
                let left = if self.cat.act() == Act::Stalk {
                    left - since
                } else {
                    left
                };
                if left <= 0.0 {
                    self.cat.play(Act::Wiggle, true);
                    self.cat.play(Act::Pounce, false);
                    Some(Walk::Pouncing)
                } else {
                    Some(Walk::Stalking { left })
                }
            }
            Walk::Pouncing => Some(if self.cat.is_still() {
                Walk::Pounced {
                    left: REST_AFTER_HUNT,
                }
            } else {
                walk
            }),
            Walk::Pounced { left } if left <= since => {
                self.cat.play(Act::Sit, false);
                None
            }
            Walk::Pounced { left } => Some(Walk::Pounced { left: left - since }),
        };
    }

    pub(super) fn rise(&self) -> Rise {
        Rise {
            upright: self.cat.upright() as f32,
            lift: self.cat.lift() as f32,
        }
    }

    pub(super) fn head(&self) -> (f64, f64) {
        self.cat.head()
    }

    pub(super) fn crown(&self, radius: f64) -> (f64, f64) {
        self.cat.crown(radius)
    }

    pub(super) fn marks(&self) -> Marks {
        self.cat.marks()
    }

    pub(super) fn is_settled(&self) -> bool {
        self.cat.is_settled()
    }

    pub(super) fn next_change(&self, pixels_per_unit: f64) -> Option<f64> {
        let wait = self.cat.rest(pixels_per_unit, AT_REST);
        if wait < AT_REST {
            return Some(wait.max(QUICK));
        }
        (!self.is_settled()).then_some(AT_REST)
    }

    pub(super) fn draw(&self, pixmap: &mut Pixmap, outfit: &Outfit, view: View) {
        draw(pixmap, &self.cat, outfit, view);
    }
}
