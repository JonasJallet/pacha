#[expect(clippy::many_single_char_names, reason = "the corners of a curve")]
mod brush;
mod chain;
mod curve;
mod drag;
mod effects;
mod face;
mod icon;
mod life;
#[expect(
    clippy::many_single_char_names,
    reason = "p the pose, t the time, d how long it lasts, a and b how far, w the beat"
)]
mod moves;
#[expect(clippy::many_single_char_names, reason = "the channels of two colours")]
mod outfit;
mod paint;
mod pose;
#[expect(clippy::many_single_char_names, reason = "the corners of a curve")]
mod raster;
#[expect(
    clippy::many_single_char_names,
    reason = "f forwards, y up, s sideways, r the radius, t how far along"
)]
mod skeleton;
#[expect(clippy::many_single_char_names, reason = "the corners of a curve")]
mod skull;
#[cfg(test)]
mod tests;

use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use curve::{clamp, lerp, smooth};
use drag::Drag;
use life::Lively;
use moves::{Move, Score, score, way};
use paint::EDGE;
use pose::{COUNT, Paw, Pose, TRAITS, Values, swapped};
use skeleton::{Frame, Skeleton};

pub(crate) use brush::Rgb;
pub use icon::icon;
pub use moves::{Act, Posture};
pub(crate) use outfit::Palette;
pub use outfit::{Outfit, Pattern};
pub use paint::{View, draw};

const STEP: f64 = 1.0 / 60.0;
const LONGEST: f64 = 0.5;
const SOONEST_CHANGE: f64 = 0.05;
const TURN_PULL: f64 = 26.0;
const TURN_BRAKE: f64 = 0.53;
const TURN_FORCE: f64 = 0.28;
const LEVEL: f64 = 0.4;
const TAKE_OFF: f64 = 0.14;
const TOUCH_DOWN: f64 = 0.74;
const BRISK: f64 = 0.35;
const SLOW: f64 = 0.12;
const UNSEEN: f64 = 0.02;
const CROWN: (f64, f64) = (107.0, -98.0);
const CLEAR: f64 = 6.0;
const SLOPE: f64 = 0.15;

#[derive(Debug, Clone, Copy)]
struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = (self.0 * 48_271) % 2_147_483_647;
        self.0 as f64 / 2_147_483_647.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Stance {
    pose: Pose,
    angle: f64,
    face: f64,
    spin: f64,
    glance: Glance,
    aloft: f64,
    mirrored: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Glance {
    turn: f64,
    nod: f64,
    eyes_x: f64,
    eyes_y: f64,
}

#[derive(Debug, Clone)]
struct Blend {
    gap: Values,
    gap_speed: Values,
    last: Values,
    speed: Values,
}

impl Blend {
    fn new(pose: &Pose) -> Blend {
        Blend {
            gap: [0.0; COUNT],
            gap_speed: [0.0; COUNT],
            last: pose.values(),
            speed: [0.0; COUNT],
        }
    }

    fn enter(&mut self, now: &Pose, soon: &Pose, after: f64) {
        let (now, soon) = (now.values(), soon.values());
        for (gap, (last, now)) in self.gap.iter_mut().zip(self.last.iter().zip(&now)) {
            *gap = last - now;
        }
        let rates = now
            .iter()
            .zip(&soon)
            .map(|(now, soon)| (soon - now) / after);
        for (gap_speed, (speed, rate)) in
            self.gap_speed.iter_mut().zip(self.speed.iter().zip(rates))
        {
            *gap_speed = speed - rate;
        }
    }

    fn step(&mut self, wanted: &Pose, h: f64) -> Pose {
        let wanted = wanted.values();
        let mut shown = [0.0; COUNT];
        let gaps = self.gap.iter_mut().zip(self.gap_speed.iter_mut());
        let lasts = self.last.iter_mut().zip(self.speed.iter_mut());
        for ((((gap, gap_speed), (last, speed)), kind), (value, shown)) in gaps
            .zip(lasts)
            .zip(TRAITS)
            .zip(wanted.iter().zip(shown.iter_mut()))
        {
            let stiffness = kind.stiffness();
            let fade = (-stiffness * h).exp();
            let pull = *gap_speed + stiffness * *gap;
            *gap = (*gap + pull * h) * fade;
            *gap_speed = (*gap_speed - pull * stiffness * h) * fade;
            *shown = value + *gap;
            *speed = (*shown - *last) / h;
            *last = *shown;
        }
        Pose::from_values(shown)
    }

    fn mirror(&mut self) {
        for values in [&mut self.last, &mut self.speed] {
            *values = Pose::from_values(*values).mirrored().values();
        }
    }
}

#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not the phases of one thing"
)]
pub struct Cat {
    random: Random,
    score: &'static Score,
    time: f64,
    clock: f64,
    queue: Vec<Act>,
    blend: Blend,
    ahead: f64,
    kept: bool,
    pinned: bool,
    alive: bool,
    x: f64,
    y: f64,
    aloft: f64,
    right: bool,
    side: f64,
    side_speed: f64,
    whirl: f64,
    pace: f64,
    speed: f64,
    swing: Swing,
    life: Lively,
    drag: Drag,
    stance: Stance,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marks([f64; 36]);

impl Marks {
    pub fn away_from(&self, other: &Marks) -> f64 {
        let pairs = self.0.iter().zip(&other.0);
        pairs
            .map(|(one, other)| (one - other).abs())
            .fold(0.0, f64::max)
    }
}

impl std::fmt::Debug for Cat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Cat")
            .field("act", &self.act())
            .field("time", &self.time)
            .field("queue", &self.queue)
            .field("x", &self.x)
            .field("right", &self.right)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Swing {
    angle: f64,
    speed: f64,
    before: Option<f64>,
    x_speed: f64,
}

impl Swing {
    fn step(&mut self, x: f64, held: bool, h: f64) -> f64 {
        let x_speed = (x - self.before.unwrap_or(x)) / h;
        self.before = Some(x);
        let push = if held {
            clamp(x_speed - self.x_speed, -500.0, 500.0) * 0.5 / (h * 60.0) * 6.0
        } else {
            0.0
        };
        self.speed += (-70.0 * self.angle - 5.0 * self.speed + push) * h;
        self.x_speed = x_speed;
        self.angle = clamp(self.angle + self.speed * h, -32.0, 32.0);
        self.angle
    }
}

impl Cat {
    pub fn new(act: Act, seed: u32) -> Cat {
        let mut random = Random(u64::from(seed.max(1)));
        let score = score(act);
        let pose = score.at(0.0);
        let life = Lively::new(&mut random);
        let mut cat = Cat {
            random,
            score,
            time: 0.0,
            clock: 0.0,
            queue: Vec::new(),
            blend: Blend::new(&pose),
            ahead: 0.0,
            kept: false,
            pinned: false,
            alive: true,
            x: 0.0,
            y: 0.0,
            aloft: 0.0,
            right: false,
            side: 0.0,
            side_speed: 0.0,
            whirl: 1.0,
            pace: 1.0,
            speed: 0.0,
            swing: Swing::default(),
            life,
            drag: Drag::default(),
            stance: Stance {
                pose,
                angle: pose.heading,
                face: pose.heading.cos(),
                spin: 0.0,
                glance: Glance::default(),
                aloft: 0.0,
                mirrored: false,
            },
        };
        cat.step(STEP);
        cat
    }

    pub fn act(&self) -> Act {
        self.score.plan.act
    }

    pub fn is_still(&self) -> bool {
        self.score.plan.is_still() && self.queue.is_empty()
    }

    pub fn is_settled(&self) -> bool {
        !self.alive && self.queue.is_empty() && (self.pace == 0.0 || self.score.plan.is_still())
    }

    pub fn awaits(&self) -> usize {
        self.queue.len()
    }

    pub fn posture(&self) -> Posture {
        self.score.plan.to
    }

    pub fn lift(&self) -> f64 {
        self.stance.pose.lift
    }

    pub fn upright(&self) -> f64 {
        let leaning = self.stance.pose.pitch.to_radians().sin();
        clamp((leaning - LEVEL) / (1.0 - LEVEL), 0.0, 1.0)
    }

    pub fn head(&self) -> (f64, f64) {
        let pose = &self.stance.pose;
        let head = Frame::new(&self.stance).dot(pose.head_f, pose.head_y - 4.0, pose.head_s, 0.0);
        (head.x, head.y)
    }

    pub fn crown(&self, radius: f64) -> (f64, f64) {
        let (x, y) = self.head();
        let aside = radius * FRAC_1_SQRT_2;
        let (x, y) = (x + CROWN.0 + aside, y + CROWN.1 - aside);
        let skeleton = Skeleton::new(&self.stance);
        let above = skeleton.body.iter().chain(&skeleton.tail).map(|dot| {
            let apart = dot.r + EDGE + CLEAR + radius;
            let across = (dot.x - x) / apart;
            dot.y - apart * (1.0 - across * across * SLOPE)
        });
        (x, above.fold(y, f64::min))
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn is_right(&self) -> bool {
        self.right
    }

    fn stance(&self) -> &Stance {
        &self.stance
    }

    pub fn play(&mut self, act: Act, now: bool) {
        let plan = self.score.plan;
        if now {
            self.queue.clear();
        }
        let from = match self.queue.last() {
            Some(last) => score(*last).plan.to,
            None if plan.is_still() => plan.from,
            None if now && self.time < plan.lasts * 0.5 => plan.from,
            None => plan.to,
        };
        self.queue.extend(way(from, score(act).plan.from));
        self.queue.push(act);
        if now || plan.loops() {
            self.next();
        }
    }

    pub fn dash(&mut self, act: Act) {
        self.queue.clear();
        self.start(score(act), 0.0);
    }

    pub fn leap(&mut self, seconds: f64) {
        let leap = score(Act::Pounce);
        let lasts = leap.plan.lasts;
        self.queue.clear();
        self.start(leap, TAKE_OFF * lasts);
        self.pace = clamp(
            (TOUCH_DOWN - TAKE_OFF) * lasts / seconds.max(0.05),
            0.4,
            2.5,
        );
    }

    pub fn portray(&mut self, act: Act, moment: f64) {
        self.queue.clear();
        self.start(score(act), moment);
        self.pace = 0.0;
    }

    pub fn face(&mut self, right: bool) {
        self.right = right;
    }

    pub fn go_at(&mut self, units_per_second: f64) {
        let usual = self.score.plan.speed;
        self.pace = if usual <= 0.0 {
            1.0
        } else if units_per_second <= 0.0 {
            0.0
        } else {
            clamp(units_per_second / usual, 0.5, 2.0)
        };
    }

    pub fn pin(&mut self, pinned: bool) {
        self.pinned = pinned;
    }

    pub fn enliven(&mut self, alive: bool) {
        self.alive = alive;
    }

    pub fn carry_to(&mut self, x: f64, y: f64) {
        self.x = x;
        self.y = y;
    }

    pub fn hang(&mut self, aloft: f64) {
        self.aloft = clamp(aloft, 0.0, 70.0);
    }

    pub fn watch(&mut self, target: Option<(f64, f64)>) {
        self.life.watch(target);
    }

    pub fn stroke(&mut self, hand: Option<(f64, f64)>) {
        self.life.feel(hand);
        self.keep(hand.is_some());
    }

    pub fn keep(&mut self, on: bool) {
        if on {
            self.kept = true;
            return;
        }
        if !std::mem::take(&mut self.kept) {
            return;
        }
        self.queue.retain(|act| score(*act).plan.hold.is_none());
        if let Some(hold) = self.score.plan.hold
            && self.time < hold.leave
        {
            self.start(self.score, hold.leave);
        }
    }

    pub fn land(&mut self, fall: f64) {
        self.queue.clear();
        self.start(score(Act::Land), 0.0);
        let mut speed = Pose::from_values(self.blend.gap_speed);
        speed.hip_y -= fall * 0.12;
        speed.chest_y -= fall * 0.1;
        speed.head_y -= fall * 0.12;
        self.blend.gap_speed = speed.values();
    }

    fn start(&mut self, score: &'static Score, at: f64) {
        self.score = score;
        self.time = at;
        self.ahead = 0.0;
        self.pace = 1.0;
        self.whirl = -self.facing();
        self.glide();
    }

    fn glide(&mut self) {
        const SOON: f64 = 1.0 / 120.0;
        let now = self.score.at(self.time);
        let soon = self.score.at(self.time + SOON * self.pace);
        self.blend.enter(&now, &soon, SOON);
    }

    fn show_the_other_side(&mut self) {
        self.stance.mirrored = !self.stance.mirrored;
        self.blend.mirror();
        self.drag.mirror();
        self.glide();
    }

    fn next(&mut self) {
        let act = if self.queue.is_empty() {
            self.score.plan.to.act()
        } else {
            self.queue.remove(0)
        };
        self.start(score(act), 0.0);
    }

    pub fn advance(&mut self, seconds: f64) {
        let mut left = clamp(seconds, 0.0, LONGEST);
        while left > 1e-6 {
            let h = left.min(STEP);
            self.step(h);
            left -= h;
        }
    }

    pub fn rest(&self, scale: f64, longest: f64) -> f64 {
        let shown = self.marks();
        let mut soon = self.clone();
        let mut jump = || {
            soon.step(STEP);
            soon.marks().away_from(&shown) * scale
        };
        jump();
        if jump() > BRISK {
            return STEP;
        }
        if jump() > SLOW {
            return 2.0 * STEP;
        }
        let mut time = 3.0 * STEP;
        while time < longest && jump() <= UNSEEN {
            time += STEP;
        }
        time
    }

    pub fn marks(&self) -> Marks {
        let stance = &self.stance;
        let pose = &stance.pose;
        let frame = Frame::new(stance);
        let head = frame.dot(pose.head_f, pose.head_y, pose.head_s, 0.0);
        let hip = frame.dot(pose.hip_f, pose.hip_y, pose.sway, 0.0);
        let mid = frame.dot(pose.mid_f, pose.mid_y, 0.0, 0.0);
        let chest = frame.dot(pose.chest_f, pose.chest_y, 0.0, 0.0);
        let feet = Paw::ALL.map(|paw| {
            let foot = pose.foot(paw);
            frame.dot(foot.f, foot.y, foot.s, 0.0)
        });
        let feet = if stance.mirrored { swapped(feet) } else { feet };
        let [left_fore, right_fore, left_hind, right_hind] = feet;
        let (middle, tip) = skeleton::tail_marks(stance, &frame);
        let flight = match self.act() {
            Act::Fly | Act::Knock => self.time * 40.0,
            _ => 0.0,
        };
        Marks([
            head.x,
            head.y,
            62.0 * stance.yaw(),
            62.0 * stance.nod(),
            62.0 * stance.roll(),
            stance.glance.eyes_x + pose.look_x,
            stance.glance.eyes_y + pose.look_y,
            22.0 * pose.eyes,
            22.0 * pose.lids,
            26.0 * pose.mouth,
            20.0 * pose.tongue,
            0.6 * pose.ear_l,
            0.6 * pose.ear_r,
            hip.x,
            hip.y,
            pose.hip_r,
            mid.x,
            mid.y,
            pose.mid_r,
            chest.x,
            chest.y,
            pose.chest_r,
            left_fore.x,
            left_fore.y,
            right_fore.x,
            right_fore.y,
            left_hind.x,
            left_hind.y,
            right_hind.x,
            right_hind.y,
            middle.x,
            middle.y,
            tip.x,
            tip.y,
            flight,
            self.x,
        ])
    }

    fn step(&mut self, h: f64) {
        if self.stance.mirrored != (self.side > 0.5) {
            self.show_the_other_side();
        }
        self.clock += h;
        self.time += h * self.pace;
        if self.score.plan.is_still() && !self.queue.is_empty() && self.time > SOONEST_CHANGE {
            self.next();
        }
        if let Some(hold) = self.score.plan.hold
            && self.kept
            && self.time >= hold.to
        {
            self.time -= hold.to - hold.from;
        }
        let plan = self.score.plan;
        if plan.act == Act::Pounce && self.time >= TOUCH_DOWN * plan.lasts {
            self.pace = 1.0;
        }
        if !plan.loops() && self.time >= plan.lasts {
            let over = self.time - plan.lasts;
            let end = self.score.at(plan.lasts);
            if !self.pinned {
                self.x += (end.ahead - self.ahead) * self.facing();
            }
            self.next();
            self.time = over;
        }
        let plan = self.score.plan;
        let wanted = self.score.at(self.time);
        let ahead = wanted.ahead;
        let mut pose = self.blend.step(&wanted, h);
        pose.ahead = ahead;
        pose.eyes = pose.eyes.max(0.0);
        pose.mouth = pose.mouth.max(0.0);
        pose.tongue = pose.tongue.max(0.0);
        self.travel(&pose, plan, h);
        if self.alive {
            self.life.step(
                &mut self.stance,
                &plan.life,
                &mut self.random,
                self.clock,
                h,
            );
        } else {
            self.stance.glance = Glance::default();
        }
        self.drag.step(
            &mut self.stance,
            drag::World {
                x: self.x,
                y: self.y,
                walks: plan.speed > 0.0,
            },
            h,
        );
    }

    fn facing(&self) -> f64 {
        if self.side > 0.5 { 1.0 } else { -1.0 }
    }

    fn travel(&mut self, pose: &Pose, plan: &Move, h: f64) {
        let wanted = f64::from(u8::from(self.right));
        let pull = TURN_PULL * TURN_PULL * (wanted - self.side) * TURN_FORCE
            - 2.0 * TURN_PULL * TURN_BRAKE * self.side_speed;
        self.side_speed += pull * h;
        self.side = clamp(self.side + self.side_speed * h, -0.02, 1.02);
        let spin = if plan.spins {
            self.whirl * smooth(0.1, 0.8, self.time / plan.lasts)
        } else {
            0.0
        };
        let idle = if self.alive { 0.06 } else { 0.0 };
        let heading = pose.heading + idle * (self.clock * 0.31).sin();
        let angle = lerp(heading, PI - heading, self.side) + spin * TAU;
        let face = angle.cos();
        self.stance = Stance {
            pose: *pose,
            angle,
            face,
            spin,
            glance: self.stance.glance,
            aloft: self.aloft,
            mirrored: self.stance.mirrored,
        };
        self.speed += (plan.speed * self.pace - self.speed) * (1.0 - (-h * 9.0).exp());
        if self.speed > 0.5 && !self.pinned {
            self.x -= face * self.speed * h;
        }
        if !self.pinned {
            self.x += (pose.ahead - self.ahead) * self.facing();
        }
        self.ahead = pose.ahead;
        let swing = self.swing.step(self.x, plan.act == Act::Held, h);
        if swing.abs() > 0.01 {
            self.stance.pose.pitch -= swing * self.facing();
        }
    }
}
