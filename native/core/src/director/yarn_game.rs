use super::Director;
use super::input::{Field, YarnPoints};
use super::later::Then;
use super::motion::{Gait, Motion, Phase};
use super::output::{Animation, Attitude, CatCommand, Ease, Pose};
use super::tables::play;
use super::tables::yarn_play::{
    BEAT_MS, HOP, JUGGLE_SHARE, LIFT, LIFT_CHANCE, NAP_REACH, NIBBLE_SHARE, PLAY_MS, POUNCE_SHARE,
    REACH, REACTION_MS, SETTLE_MS, STRIDE_MS, SWAT_HIT_MS, WATCH_CHANCE, WATCH_MS, WIGGLE,
    WIGGLE_MS,
};
use crate::js::{self, round_half_up};
use crate::yarn::{Ground, Point, Push, RADIUS, ROLL_MAX, ROLL_MIN, Roll, roll, tenth};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Ball {
    x: f64,
    y: f64,
    until: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct YarnGame {
    pub(super) motion: Motion,
    ball: Ball,
    started_at: f64,
    bouts: u32,
    watched: bool,
    points: Option<YarnPoints>,
}

#[derive(Debug, Clone, Copy)]
enum Contact {
    Near,
    Far,
    Belly,
}

impl Contact {
    fn of(self, points: &YarnPoints) -> [f64; 2] {
        match self {
            Contact::Near => points.near,
            Contact::Far => points.far,
            Contact::Belly => points.belly,
        }
    }
}

impl YarnGame {
    fn new(field: &Field, at: f64) -> YarnGame {
        let motion = Motion::new(field, at);
        let ball = Ball {
            x: motion.to,
            y: motion.to_y,
            until: at,
        };
        YarnGame {
            motion,
            ball,
            started_at: at,
            bouts: 0,
            watched: false,
            points: field.points(),
        }
    }

    fn ball_range(&self) -> (f64, f64) {
        let radius = RADIUS * self.motion.scale;
        (
            self.motion.edge_left + radius,
            js::max(
                self.motion.edge_left + radius,
                self.motion.edge_right - radius,
            ),
        )
    }

    fn away(&self, x: f64, side: f64) -> f64 {
        let (low, high) = self.ball_range();
        let room = if side > 0.0 { high - x } else { x - low };
        if room < ROLL_MIN { -side } else { side }
    }

    fn side(&self) -> f64 {
        if self.motion.right == Some(true) {
            1.0
        } else {
            -1.0
        }
    }

    fn ball_point(&self) -> Point {
        Point {
            x: self.ball.x,
            y: self.ball.y,
        }
    }
}

fn glide(from: Point, to: Point, ms: f64) -> Vec<[f64; 3]> {
    let mut points = Vec::new();
    let mut time = 0.0;
    while time <= ms {
        let share = time / ms;
        points.push([
            time,
            from.x + (to.x - from.x) * share,
            from.y + (to.y - from.y) * share,
        ]);
        time += STRIDE_MS;
    }
    points
}

impl Director {
    pub fn yarn(&mut self, on: bool, field: Option<&Field>, at: f64) {
        if !on {
            if self.stop_yarn(at) {
                self.resolve(at, false);
            }
            return;
        }
        if self.yarn.is_some()
            || self.laser.is_some()
            || self.carried
            || self.safe
            || self.bubble.is_some()
            || self.attitude.is_none()
            || self.scene.as_ref().is_some_and(|scene| scene.sick)
        {
            return;
        }
        let Some(field) = field.filter(|field| field.usable()) else {
            return;
        };
        self.yarn = Some(YarnGame::new(field, at));
        self.pet_until = None;
        self.emit(CatCommand::YarnPlaying);
        self.resolve(at, false);
        self.yarn_serve(at);
    }

    pub(super) fn stop_yarn(&mut self, at: f64) -> bool {
        let Some(yarn) = &self.yarn else {
            return false;
        };
        let motion = &yarn.motion;
        let x = round_half_up(js::clamp(motion.position(at), motion.min, motion.max));
        let y = motion.height(at);
        let ground = motion.ground_at(x);
        self.forget_game();
        self.yarn = None;
        if (y - ground).abs() > 0.5 {
            self.emit(CatCommand::Leap {
                x,
                y: round_half_up(ground),
                seconds: play::DROP_SECONDS,
                peak: 0.0,
            });
        }
        self.emit(CatCommand::YarnPlayed { x });
        self.emit(CatCommand::Face { right: false });
        if self.ground == Some(Attitude::Sleep) {
            self.ground = Some(Attitude::Watch);
        }
        true
    }

    fn roll_ball(&mut self, from: Point, direction: f64, at: f64, lift: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        let distance = ROLL_MIN + self.random.next() * (ROLL_MAX - ROLL_MIN);
        let ground = Ground {
            floors: yarn.motion.floors.clone(),
            left: yarn.motion.edge_left,
            right: yarn.motion.edge_right,
            scale: yarn.motion.scale,
        };
        let Roll { path, end } = roll(
            from,
            Push {
                distance,
                direction,
                lift,
            },
            &ground,
        );
        let lasts = path.last().map_or(0.0, |&[ms, _, _]| ms);
        yarn.ball = Ball {
            x: end.x,
            y: end.y,
            until: at + lasts,
        };
        self.emit(CatCommand::Ball { path });
    }

    fn yarn_serve(&mut self, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let here = yarn.motion.position(at);
        let side = yarn.away(here, if self.random.next() < 0.5 { -1.0 } else { 1.0 });
        let from = Point {
            x: here + side * REACH * yarn.motion.scale,
            y: yarn.motion.ground_at(here),
        };
        self.roll_ball(from, side, at, 0.0);
        self.later(at + REACTION_MS, Then::YarnNext, at, true);
    }

    fn yarn_run(&mut self, target: f64, side: f64, gait: Option<Gait>, at: f64, then: Then) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let units = (target - yarn.motion.position(at)).abs() / yarn.motion.scale;
        let pace = gait.unwrap_or(if units > play::RUN_FROM {
            Gait::Run
        } else {
            Gait::Walk
        });
        self.strike(Pose::Stand, 0.14, Ease::Out);
        self.turn(side > 0.0);
        if let Some(yarn) = &mut self.yarn {
            yarn.motion.phase = Phase::Chase;
        }
        self.go(target, pace, units / pace.speed(), at, then.clone(), then);
    }

    pub(super) fn yarn_next(&mut self, at: f64) {
        if self.yarn.is_none() {
            return;
        }
        self.gait(None);
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Idle;
        if at - yarn.started_at >= self.settings.yarn_awake_ms {
            self.yarn_nap(at);
            return;
        }
        let motion = &yarn.motion;
        let here = motion.position(at);
        let ball = yarn.ball;
        let side = if ball.x >= here { 1.0 } else { -1.0 };
        let target = round_half_up(js::clamp(
            ball.x - side * REACH * motion.scale,
            motion.min,
            motion.max,
        ));
        if (target - here).abs() >= 2.0 {
            self.yarn_run(target, side, None, at, Then::YarnNext);
            return;
        }
        self.turn(side > 0.0);
        if at < ball.until {
            self.later(ball.until, Then::YarnNext, at, true);
            return;
        }
        self.bout(at);
    }

    fn bout(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        if yarn.bouts > 0 && !yarn.watched && self.random.next() < WATCH_CHANCE {
            self.yarn_watch(at);
            return;
        }
        yarn.watched = false;
        yarn.bouts = yarn.bouts.saturating_add(1);
        let pick = self.random.next();
        if pick < POUNCE_SHARE {
            self.yarn_pounce(at);
            return;
        }
        let on_the_spot = 1.0 - JUGGLE_SHARE - NIBBLE_SHARE;
        if pick >= on_the_spot {
            let juggling = pick < on_the_spot + JUGGLE_SHARE;
            let contacts: &[Contact] = if juggling {
                &[Contact::Near, Contact::Far]
            } else {
                &[Contact::Belly]
            };
            if self.on_the_spot(contacts, at) {
                if juggling {
                    self.yarn_juggle(at);
                } else {
                    self.yarn_nibble(at);
                }
                return;
            }
        }
        self.yarn_swat(at);
    }

    fn spot(&self, contact: Contact, at: f64) -> Option<Point> {
        let yarn = self.yarn.as_ref()?;
        let [dx, dy] = contact.of(&yarn.points?);
        let motion = &yarn.motion;
        let here = motion.position(at);
        Some(Point {
            x: here + if motion.right == Some(true) { -dx } else { dx },
            y: motion.ground_at(here) + dy,
        })
    }

    #[expect(
        clippy::float_cmp,
        reason = "numbers compare as with === in JavaScript"
    )]
    fn on_the_spot(&self, contacts: &[Contact], at: f64) -> bool {
        let Some(yarn) = &self.yarn else {
            return false;
        };
        if yarn.points.is_none() {
            return false;
        }
        let (low, high) = yarn.ball_range();
        let motion = &yarn.motion;
        let floor = motion.ground_at(motion.position(at));
        let margin = WIGGLE * motion.scale;
        let width = RADIUS * motion.scale + margin;
        contacts.iter().all(|contact| {
            self.spot(*contact, at).is_some_and(|spot| {
                [spot.x - margin, spot.x + margin]
                    .into_iter()
                    .all(|x| x >= low && x <= high)
                    && [spot.x - width, spot.x + width]
                        .into_iter()
                        .all(|x| motion.ground_at(x) == floor)
            })
        })
    }

    fn play_ms(&mut self) -> f64 {
        let [low, high] = PLAY_MS;
        low + self.random.next() * (high - low)
    }

    fn ball_path(&mut self, points: &[[f64; 3]], at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        let path: Vec<[f64; 3]> = points
            .iter()
            .map(|&[ms, x, y]| [round_half_up(ms), tenth(x), tenth(y)])
            .collect();
        if let Some(&[ms, x, y]) = path.last() {
            yarn.ball = Ball {
                x,
                y,
                until: at + ms,
            };
        }
        self.emit(CatCommand::Ball { path });
    }

    fn yarn_juggle(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Juggle;
        let ball = yarn.ball_point();
        let (Some(near), Some(far)) = (self.spot(Contact::Near, at), self.spot(Contact::Far, at))
        else {
            return;
        };
        self.strike(Pose::SitPlay, 0.3, Ease::Out);
        self.ball_path(&glide(ball, near, SETTLE_MS), at);
        self.later(at + SETTLE_MS, Then::JuggleStart { near, far }, at, true);
    }

    pub(super) fn juggle_start(&mut self, near: Point, far: Point, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let scale = yarn.motion.scale;
        let strokes = round_half_up(self.play_ms() / (2.0 * BEAT_MS));
        let hop = HOP * scale;
        let mut points = Vec::new();
        let mut beat = 0.0;
        while beat < 2.0 * strokes {
            let (from, to) = if beat % 2.0 == 0.0 {
                (near, far)
            } else {
                (far, near)
            };
            let mut time = 0.0;
            while time < BEAT_MS {
                let share = time / BEAT_MS;
                points.push([
                    beat * BEAT_MS + time,
                    from.x + (to.x - from.x) * share,
                    from.y + (to.y - from.y) * share + 4.0 * hop * share * (1.0 - share),
                ]);
                time += STRIDE_MS;
            }
            beat += 1.0;
        }
        let lasts = 2.0 * strokes * BEAT_MS;
        points.push([lasts, near.x, near.y]);
        self.add_loop(Animation::SwatUp);
        self.animate(Animation::SwatUp);
        self.ball_path(&points, at);
        self.later(at + lasts, Then::JuggleEnd { near }, at, true);
    }

    pub(super) fn juggle_end(&mut self, near: Point, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let floor = yarn.motion.ground_at(near.x);
        self.loops.retain(|looping| *looping != Animation::SwatUp);
        self.emit(CatCommand::Stop {
            name: Animation::SwatUp,
        });
        self.strike(Pose::Stand, 0.3, Ease::Back);
        let mut fall = Vec::new();
        let mut ms = 0.0;
        while ms <= SETTLE_MS {
            let share = ms / SETTLE_MS;
            fall.push([ms, near.x, near.y + (floor - near.y) * share * share]);
            ms += STRIDE_MS;
        }
        self.ball_path(&fall, at);
        self.later(at + SETTLE_MS + REACTION_MS / 2.0, Then::YarnSwat, at, true);
    }

    fn yarn_nibble(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Nibble;
        let ball = yarn.ball_point();
        let scale = yarn.motion.scale;
        let Some(spot) = self.spot(Contact::Belly, at) else {
            return;
        };
        self.strike(Pose::Belly, 0.3, Ease::Out);
        let lasts = round_half_up(self.play_ms() / STRIDE_MS) * STRIDE_MS;
        let wiggle = WIGGLE * scale;
        let mut points = glide(ball, spot, SETTLE_MS);
        let mut time = STRIDE_MS;
        while time <= lasts {
            points.push([
                SETTLE_MS + time,
                spot.x + wiggle * (2.0 * PI * time / WIGGLE_MS).sin(),
                spot.y,
            ]);
            time += STRIDE_MS;
        }
        self.ball_path(&points, at);
        self.later(at + SETTLE_MS, Then::NibbleStart, at, true);
        self.later(at + SETTLE_MS + lasts, Then::NibbleEnd, at, true);
    }

    pub(super) fn nibble_start(&mut self) {
        self.add_loop(Animation::Nibble);
        self.animate(Animation::Nibble);
    }

    pub(super) fn nibble_end(&mut self, at: f64) {
        self.loops.retain(|looping| *looping != Animation::Nibble);
        self.emit(CatCommand::Stop {
            name: Animation::Nibble,
        });
        self.strike(Pose::Stand, 0.3, Ease::Back);
        self.later(at + SETTLE_MS, Then::YarnSwat, at, true);
    }

    pub(super) fn yarn_swat(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Swat;
        let side = yarn.side();
        self.strike(Pose::Stand, 0.14, Ease::Out);
        self.animate(Animation::Swat);
        self.later(at + SWAT_HIT_MS, Then::SwatHit { side }, at, true);
    }

    pub(super) fn swat_hit(&mut self, side: f64, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let lifted = self.random.next() < LIFT_CHANCE;
        let lift = if lifted {
            let [low, high] = LIFT;
            low + self.random.next() * (high - low)
        } else {
            0.0
        };
        let from = yarn.ball_point();
        let direction = yarn.away(from.x, side);
        self.roll_ball(from, direction, at, lift);
        self.later(at + REACTION_MS, Then::YarnNext, at, true);
    }

    fn yarn_pounce(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Crouch;
        self.strike(Pose::Crouch, 0.16, Ease::Out);
        self.later(
            at + play::CROUCH_MS,
            Then::Play(Animation::Wiggle),
            at,
            true,
        );
        self.later(
            at + play::CROUCH_MS + play::WIGGLE_MS,
            Then::YarnLeap,
            at,
            true,
        );
    }

    pub(super) fn yarn_leap(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Pounce;
        let side = yarn.side();
        self.strike(Pose::Stand, 0.1, Ease::Out);
        self.animate(Animation::Pounce);
        let Some(yarn) = &self.yarn else {
            return;
        };
        let motion = &yarn.motion;
        let landing = round_half_up(js::clamp(
            yarn.ball.x - side * REACH * motion.scale * 0.4,
            motion.min,
            motion.max,
        ));
        let hop = if self.random.next() < 1.0 / 3.0 {
            play::HOP_HIGH
        } else {
            1.0
        };
        let peak = play::HOP * motion.scale * hop;
        let ground = motion.ground_at(landing);
        self.leap(
            landing,
            ground,
            peak,
            play::LEAP_SECONDS,
            at,
            Then::YarnLanded { side },
        );
    }

    pub(super) fn yarn_landed(&mut self, side: f64, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let from = yarn.ball_point();
        let direction = yarn.away(from.x, side);
        self.roll_ball(from, direction, at, 0.0);
        self.later(at + REACTION_MS, Then::YarnNext, at, true);
    }

    fn yarn_watch(&mut self, at: f64) {
        let Some(yarn) = &mut self.yarn else {
            return;
        };
        yarn.motion.phase = Phase::Watch;
        yarn.watched = true;
        self.strike(Pose::Sit, 0.25, Ease::Back);
        self.later(at + 400.0, Then::Play(Animation::TailSwish), at, true);
        let [low, high] = WATCH_MS;
        let wait = low + self.random.next() * (high - low);
        self.later(at + wait, Then::YarnWatchEnd, at, true);
    }

    pub(super) fn yarn_watch_end(&mut self, at: f64) {
        self.strike(Pose::Stand, 0.2, Ease::Out);
        self.yarn_next(at);
    }

    pub(super) fn yarn_nap(&mut self, at: f64) {
        let Some(yarn) = &self.yarn else {
            return;
        };
        let ball = yarn.ball;
        if at < ball.until {
            self.later(ball.until, Then::YarnNap, at, true);
            return;
        }
        let motion = &yarn.motion;
        let here = motion.position(at);
        let side = if ball.x >= here { 1.0 } else { -1.0 };
        let target = round_half_up(js::clamp(
            ball.x - side * REACH * motion.scale * NAP_REACH,
            motion.min,
            motion.max,
        ));
        if (target - here).abs() >= 2.0 {
            self.yarn_run(target, side, Some(Gait::Walk), at, Then::YarnNap);
            return;
        }
        self.gait(None);
        self.turn(side > 0.0);
        if let Some(yarn) = &mut self.yarn {
            yarn.motion.phase = Phase::Nap;
        }
        self.resolve(at, false);
    }
}
