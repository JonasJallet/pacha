use crate::basics;
use serde::Serialize;

pub const RADIUS: f64 = 30.0;
const FRICTION: f64 = 900.0;
const RESTITUTION: f64 = 0.5;
const GRAVITY: f64 = 2500.0;
const LAND_BOUNCE: f64 = 0.3;
pub const STEP_MS: f64 = 40.0;
pub const ROLL_MIN: f64 = 150.0;
pub const ROLL_MAX: f64 = 400.0;

const TICK: f64 = 0.004;
const LIMIT_SECONDS: f64 = 20.0;
const SETTLE: f64 = 0.5;
const SLOW_LANDING: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    #[serde(serialize_with = "basics::serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "basics::serialize_number")]
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floor {
    pub left: f64,
    pub right: f64,
    pub ground: f64,
    pub top: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Push {
    pub distance: f64,
    pub direction: f64,
    pub lift: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub floors: Vec<Floor>,
    pub left: f64,
    pub right: f64,
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Roll {
    #[serde(serialize_with = "serialize_path")]
    pub path: Vec<[f64; 3]>,
    pub end: Point,
}

#[expect(clippy::ptr_arg, reason = "serde hands the field as it is declared")]
pub fn serialize_path<S: serde::Serializer>(
    path: &Vec<[f64; 3]>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(path.iter().map(|point| point.map(basics::number)))
}

pub(crate) fn tenth(value: f64) -> f64 {
    basics::round_half_up(value * 10.0) / 10.0
}

fn floor_at(floors: &[Floor], x: f64) -> Option<&Floor> {
    floors
        .iter()
        .find(|floor| x < floor.right)
        .or(floors.last())
}

fn ground_at(floors: &[Floor], x: f64) -> f64 {
    floor_at(floors, x).map_or(0.0, |floor| floor.ground)
}

fn blocked(floors: &[Floor], x: f64, y: f64, radius: f64, direction: f64) -> Option<f64> {
    let edge = x + direction * radius;
    for floor in floors {
        let boundary = if direction > 0.0 {
            floor.left
        } else {
            floor.right
        };
        if !boundary.is_finite() {
            continue;
        }
        let crossed = if direction > 0.0 {
            x < boundary && edge > boundary
        } else {
            x > boundary && edge < boundary
        };
        if crossed && floor.ground > y + SETTLE {
            return Some(boundary);
        }
    }
    None
}

struct Terrain<'a> {
    floors: &'a [Floor],
    radius: f64,
    low: f64,
    high: f64,
}

impl Terrain<'_> {
    #[expect(clippy::float_cmp, reason = "the same position, not a close one")]
    fn place(&self, value: f64) -> f64 {
        let near = basics::clamp(tenth(value), self.low, self.high);
        if ground_at(self.floors, near) == ground_at(self.floors, value) {
            return near;
        }
        basics::clamp(
            if near > value {
                (value * 10.0).floor() / 10.0
            } else {
                (value * 10.0).ceil() / 10.0
            },
            self.low,
            self.high,
        )
    }

    fn record(&self, path: &mut Vec<[f64; 3]>, time: f64, ball: &Ball) {
        let px = self.place(ball.x);
        path.push([
            basics::round_half_up(time * 1000.0),
            px,
            basics::max(tenth(ball.y), ground_at(self.floors, px)),
        ]);
    }
}

struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    bounced: bool,
}

impl Ball {
    fn advance(&mut self, terrain: &Terrain<'_>, flying: bool) -> f64 {
        let speed = self.vx.abs();
        let stop = speed / FRICTION;
        let dt = if flying {
            TICK
        } else {
            basics::min(TICK, stop)
        };
        let travelled = if dt >= stop {
            speed * stop / 2.0
        } else {
            speed * dt - FRICTION * dt * dt / 2.0
        };
        let direction = basics::sign(self.vx);
        self.x += direction * travelled;
        let slower = basics::max(0.0, speed - FRICTION * dt);
        self.vx = direction * slower;
        if flying {
            self.y += self.vy * dt - GRAVITY * dt * dt / 2.0;
            self.vy -= GRAVITY * dt;
        }
        if self.x < terrain.low {
            self.x = 2.0 * terrain.low - self.x;
            self.vx = -self.vx * RESTITUTION;
        } else if self.x > terrain.high {
            self.x = 2.0 * terrain.high - self.x;
            self.vx = -self.vx * RESTITUTION;
        }
        if self.vx != 0.0 {
            let wall = blocked(
                terrain.floors,
                self.x,
                self.y,
                terrain.radius,
                basics::sign(self.vx),
            );
            if let Some(wall) = wall {
                self.x = if basics::sign(self.vx) > 0.0 {
                    2.0 * (wall - terrain.radius) - self.x
                } else {
                    2.0 * (wall + terrain.radius) - self.x
                };
                self.vx = -self.vx * RESTITUTION;
            }
        }
        let under = ground_at(terrain.floors, self.x);
        if self.y <= under {
            self.y = under;
            if self.vy < 0.0 && !self.bounced && -self.vy > SLOW_LANDING {
                self.vy = -self.vy * LAND_BOUNCE;
                self.bounced = true;
            } else {
                self.vy = 0.0;
            }
        }
        dt
    }
}

#[expect(clippy::float_cmp, reason = "the same position, not a close one")]
pub fn roll(from: Point, push: Push, ground: &Ground) -> Roll {
    let fallback = [Floor {
        left: f64::NEG_INFINITY,
        right: f64::INFINITY,
        ground: 0.0,
        top: 0.0,
    }];
    let floors: &[Floor] = if ground.floors.is_empty() {
        &fallback
    } else {
        &ground.floors
    };
    let radius = RADIUS * ground.scale;
    let low = ground.left + radius;
    let high = basics::max(low, ground.right - radius);
    let terrain = Terrain {
        floors,
        radius,
        low,
        high,
    };
    let x = basics::clamp(if from.x.is_finite() { from.x } else { low }, low, high);
    let y = basics::max(
        if from.y.is_finite() { from.y } else { 0.0 },
        ground_at(floors, x),
    );
    let distance = basics::max(0.0, push.distance);
    let mut ball = Ball {
        x,
        y,
        vx: (if push.direction < 0.0 { -1.0 } else { 1.0 }) * (2.0 * FRICTION * distance).sqrt(),
        vy: basics::max(0.0, push.lift),
        bounced: false,
    };
    let mut path = vec![[0.0, tenth(x), tenth(y)]];
    let mut next = STEP_MS;
    let mut time = 0.0;

    while time < LIMIT_SECONDS {
        let support = ground_at(floors, ball.x);
        let flying = ball.vy > 0.0 || ball.y > support + 1e-9;
        if !flying && ball.vx == 0.0 {
            break;
        }
        time += ball.advance(&terrain, flying);
        if time * 1000.0 >= next - 1e-6 {
            terrain.record(&mut path, time, &ball);
            next += STEP_MS;
        }
    }
    if path
        .last()
        .is_none_or(|&[ms, _, _]| ms != basics::round_half_up(time * 1000.0))
    {
        terrain.record(&mut path, time, &ball);
    }
    let end = path.last_mut().map_or(
        Point {
            x: ball.x,
            y: ball.y,
        },
        |[_, x, y]| {
            *y = ground_at(floors, *x);
            Point { x: *x, y: *y }
        },
    );
    Roll { path, end }
}
