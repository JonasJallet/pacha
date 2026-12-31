use std::f64::consts::TAU;

use super::curve::{clamp, smooth};
use super::moves::Life;
use super::{Glance, Random, Stance};

#[derive(Debug, Clone, Copy)]
struct Weights {
    gaze: f64,
    head: f64,
    blink: f64,
    breath: f64,
    tail: f64,
    hand: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Gaze {
    x: f64,
    y: f64,
    to_x: f64,
    to_y: f64,
    head_x: f64,
    head_y: f64,
    head_x_speed: f64,
    head_y_speed: f64,
    next: f64,
}

#[derive(Debug, Clone, Copy)]
struct Blink {
    next: f64,
    since: Option<f64>,
    slow: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Ear {
    angle: f64,
    speed: f64,
    to: f64,
}

impl Ear {
    fn step(&mut self, h: f64) -> f64 {
        self.speed += (520.0 * (self.to - self.angle) - 26.0 * self.speed) * h;
        self.angle += self.speed * h;
        self.angle
    }
}

#[derive(Debug, Clone)]
pub(super) struct Lively {
    breath: f64,
    rate: f64,
    weights: Weights,
    gaze: Gaze,
    blink: Blink,
    left: Ear,
    right: Ear,
    twitch: f64,
    target: Option<(f64, f64)>,
    hand: Option<(f64, f64)>,
    felt: (f64, f64),
}

impl Lively {
    pub(super) fn new(random: &mut Random) -> Lively {
        Lively {
            breath: random.next() * 6.0,
            rate: 0.3,
            weights: Weights {
                gaze: 1.0,
                head: 1.0,
                blink: 1.0,
                breath: 1.0,
                tail: 1.0,
                hand: 0.0,
            },
            gaze: Gaze {
                next: 0.4,
                ..Gaze::default()
            },
            blink: Blink {
                next: 1.0 + random.next() * 2.0,
                since: None,
                slow: false,
            },
            left: Ear::default(),
            right: Ear::default(),
            twitch: 1.5,
            target: None,
            hand: None,
            felt: (0.0, 0.0),
        }
    }

    pub(super) fn watch(&mut self, target: Option<(f64, f64)>) {
        self.target = target;
    }

    pub(super) fn feel(&mut self, hand: Option<(f64, f64)>) {
        self.hand = hand;
    }

    pub(super) fn step(
        &mut self,
        stance: &mut Stance,
        wanted: &Life,
        random: &mut Random,
        clock: f64,
        h: f64,
    ) {
        self.weigh(wanted, h);
        self.breathe(stance, wanted, clock, h);
        self.look(stance, random, clock, h);
        self.lean(stance, h);
        self.shut(stance, random, clock, h);
        self.listen(stance, random, clock, h);
        let amount =
            self.weights.tail * stance.pose.tail_sway * (0.55 + 0.45 * (clock * 0.23 + 1.0).sin());
        stance.pose.tail_bend += amount * 9.0 * (clock * 1.5).sin();
        stance.pose.tail_curl += amount * 30.0 * (clock * 1.5 - 0.9).sin();
        stance.pose.tail_root += amount * 2.5 * (clock * 1.5 + 0.7).sin();
        stance.pose.tail_wrap += amount * 8.0 * (clock * 0.8).sin() * stance.near();
    }

    fn weigh(&mut self, wanted: &Life, h: f64) {
        let share = 1.0 - (-h * 5.0).exp();
        let weights = &mut self.weights;
        let hand = f64::from(u8::from(wanted.hand && self.hand.is_some()));
        for (weight, to) in [
            (&mut weights.gaze, wanted.gaze),
            (&mut weights.head, wanted.head),
            (&mut weights.blink, wanted.blink),
            (&mut weights.breath, wanted.breath),
            (&mut weights.tail, wanted.tail),
            (&mut weights.hand, hand),
        ] {
            *weight += (to - *weight) * share;
        }
    }

    fn breathe(&mut self, stance: &mut Stance, wanted: &Life, clock: f64, h: f64) {
        self.rate += (wanted.rate - self.rate) * (1.0 - (-h * 2.0).exp());
        self.breath += h * self.rate;
        let near = stance.near();
        let pose = &mut stance.pose;
        let deep = self.weights.breath;
        let chest = (TAU * self.breath).sin();
        let neck = (TAU * (self.breath - 0.12)).sin();
        let head = (TAU * (self.breath - 0.2)).sin();
        pose.mid_r += 1.9 * deep * chest;
        pose.chest_r += 1.5 * deep * neck;
        pose.hip_r += 0.7 * deep * chest;
        pose.mid_y += 1.1 * deep * chest;
        pose.chest_y += 1.3 * deep * neck;
        pose.head_y += 1.7 * deep * head;
        pose.head_f += 0.4 * deep * head;
        let slow = (clock * 0.53).sin() + 0.6 * (clock * 0.91 + 2.0).sin();
        let other = (clock * 0.41 + 1.0).sin() + 0.6 * (clock * 1.07).sin();
        let loose = self.weights.head;
        pose.hip_f += 0.9 * slow * loose;
        pose.tilt += 1.1 * other * loose;
        pose.head_f += 1.1 * slow * loose;
        pose.sway += 1.2 * slow * loose * near;
    }

    fn look(&mut self, stance: &mut Stance, random: &mut Random, clock: f64, h: f64) {
        let gaze = &mut self.gaze;
        if let Some((x, y)) = self.target {
            gaze.to_x = clamp(x, -1.0, 1.0);
            gaze.to_y = clamp(y, -1.0, 1.0);
            gaze.next = clock + 0.5;
        } else if clock > gaze.next {
            let far = random.next() < 0.35;
            let reach = if far { 1.0 } else { 0.4 };
            gaze.to_x = (random.next() * 2.0 - 1.0) * reach;
            gaze.to_y = (random.next() * 1.5 - 0.85) * reach * 0.6;
            gaze.next = clock + 0.5 + random.next() * if far { 1.6 } else { 2.6 };
        }
        gaze.head_x_speed += (60.0 * (gaze.to_x - gaze.head_x) - 14.0 * gaze.head_x_speed) * h;
        gaze.head_x += gaze.head_x_speed * h;
        gaze.head_y_speed += (60.0 * (gaze.to_y - gaze.head_y) - 14.0 * gaze.head_y_speed) * h;
        gaze.head_y += gaze.head_y_speed * h;
        let jump = 1.0 - (-h * 32.0).exp();
        gaze.x += (gaze.to_x - gaze.x) * jump;
        gaze.y += (gaze.to_y - gaze.y) * jump;
        let weight = self.weights.gaze;
        stance.glance = Glance {
            turn: weight * gaze.head_x * 0.46,
            nod: weight * gaze.head_y * 0.24,
            eyes_x: weight * (gaze.x * 9.0 - gaze.head_x * 4.5),
            eyes_y: weight * (gaze.y * 7.0 - gaze.head_y * 3.0),
        };
        stance.pose.head_f -= weight * gaze.head_x * 3.0 * stance.face;
        stance.pose.tilt -= weight * gaze.head_x * 2.0 * stance.face;
    }

    fn lean(&mut self, stance: &mut Stance, h: f64) {
        if let Some((x, y)) = self.hand {
            let share = 1.0 - (-h * 9.0).exp();
            self.felt.0 += (clamp(x, -1.4, 1.4) - self.felt.0) * share;
            self.felt.1 += (clamp(y, -1.4, 1.4) - self.felt.1) * share;
        }
        let weight = self.weights.hand;
        if weight <= 0.002 {
            return;
        }
        let (felt_x, felt_y) = self.felt;
        let x = clamp(felt_x, -1.0, 1.0);
        let across = felt_x * stance.face;
        let ear = |side: f64| {
            26.0 * weight * smooth(1.0, 0.25, (across - side * 0.7).hypot(felt_y - 0.8))
        };
        let pose = &mut stance.pose;
        pose.head_f -= weight * x * 10.0 * stance.face;
        pose.tilt -= weight * x * 10.0 * stance.face;
        pose.head_y += weight * (3.0 - 7.0 * smooth(0.3, 1.0, felt_y) * (1.0 - x.abs() * 0.6));
        pose.ear_r += ear(1.0);
        pose.ear_l += ear(-1.0);
    }

    fn shut(&mut self, stance: &mut Stance, random: &mut Random, clock: f64, h: f64) {
        let blink = &mut self.blink;
        if blink.since.is_none() && clock > blink.next {
            blink.since = Some(0.0);
            blink.slow = random.next() < 0.12;
        }
        let Some(since) = blink.since else {
            return;
        };
        let lasts = if blink.slow { 0.95 } else { 0.2 };
        let since = since + h;
        let share = since / lasts;
        if share >= 1.0 {
            blink.since = None;
            blink.next = clock
                + if random.next() < 0.16 {
                    0.12
                } else {
                    1.6 + random.next() * 4.2
                };
            return;
        }
        blink.since = Some(since);
        let shut = if blink.slow {
            smooth(0.0, 0.35, share) * (1.0 - smooth(0.6, 1.0, share))
        } else {
            smooth(0.0, 0.38, share) * (1.0 - smooth(0.45, 1.0, share))
        };
        stance.pose.eyes *= 1.0 - shut * self.weights.blink;
    }

    fn listen(&mut self, stance: &mut Stance, random: &mut Random, clock: f64, h: f64) {
        if clock > self.twitch {
            let left = random.next() < 0.5;
            let kick = (8.0 + random.next() * 12.0) * 26.0;
            if left {
                self.left.speed += kick;
            } else {
                self.right.speed += kick;
            }
            self.left.to = (random.next() - 0.4) * 6.0;
            self.right.to = (random.next() - 0.4) * 6.0;
            self.twitch = clock + 1.2 + random.next() * 4.5;
        }
        stance.pose.ear_l += self.left.step(h);
        stance.pose.ear_r += self.right.step(h);
    }
}
