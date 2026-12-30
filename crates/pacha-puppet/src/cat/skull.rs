use std::f64::consts::TAU;
use std::sync::LazyLock;

use resvg::tiny_skia::Path;

use super::Stance;
use super::brush::Shape;
use super::curve::{clamp, lerp, smooth};

const RAYS: usize = 48;
const JAW: usize = 5;
const MUZZLE: usize = 6;
const RIM: f64 = 1.2;

type Point = [f64; 3];
type Flat = (f64, f64);

const BALLS: [(Point, f64); 7] = [
    ([-17.0, -11.0, -4.0], 58.0),
    ([17.0, -11.0, -4.0], 58.0),
    ([0.0, -13.0, -18.0], 57.0),
    ([-27.0, 12.0, 8.0], 41.5),
    ([27.0, 12.0, 8.0], 41.5),
    ([0.0, 22.0, 14.0], 41.0),
    ([0.0, 18.0, 57.0], 24.0),
];

const EAR_FOOT: Point = [70.0, -18.0, -21.0];
const EAR_TIP: Point = [63.0, -92.0, -4.0];
const EAR_INSIDE: Point = [13.0, -55.0, 11.0];
const EAR_BEHIND: Point = [44.0, -38.0, -40.0];
const EAR_HINGE: Flat = (42.0, -36.0);

#[derive(Debug, Clone, Copy)]
pub(super) struct Turned {
    pub(super) cos: f64,
    pub(super) sin: f64,
    nod_cos: f64,
    nod_sin: f64,
}

impl Turned {
    pub(super) fn new(stance: &Stance) -> Turned {
        let (sin, cos) = stance.yaw().sin_cos();
        let (nod_sin, nod_cos) = stance.nod().sin_cos();
        Turned {
            cos,
            sin,
            nod_cos,
            nod_sin,
        }
    }

    pub(super) fn point(&self, [x, y, z]: Point) -> Point {
        let down = y * self.nod_cos + z * self.nod_sin;
        let near = z * self.nod_cos - y * self.nod_sin;
        [
            x * self.cos + near * self.sin,
            down,
            near * self.cos - x * self.sin,
        ]
    }
}

#[derive(Debug, Clone)]
pub(super) struct Outline {
    pub(super) path: Option<Path>,
    rays: [f64; RAYS],
}

fn ray(index: usize) -> Flat {
    let (sin, cos) = (TAU * index as f64 / RAYS as f64).sin_cos();
    (cos, sin)
}

fn halfway(a: Flat, b: Flat) -> Flat {
    (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1))
}

impl Outline {
    pub(super) fn new(turned: &Turned, mouth: f64) -> Outline {
        let mut balls = BALLS;
        for (([_, y, _], _), drop) in balls.iter_mut().skip(JAW).zip([9.0, 4.0]) {
            *y += mouth * drop;
        }
        let balls = balls.map(|(point, radius)| {
            let [x, y, _] = turned.point(point);
            (x, y, radius)
        });
        let mut rays = [0.0; RAYS];
        for (index, reach) in rays.iter_mut().enumerate() {
            *reach = edge(&balls, ray(index));
        }
        let points: Vec<Flat> = rays
            .iter()
            .enumerate()
            .map(|(index, reach)| {
                let (x, y) = ray(index);
                (x * reach, y * reach)
            })
            .collect();
        Outline {
            path: rounded(&points),
            rays,
        }
    }

    pub(super) fn reach(&self, (x, y): Flat) -> f64 {
        let turns = y.atan2(x) / TAU;
        let at = (turns - turns.floor()) * RAYS as f64;
        let index = at.floor() as usize;
        let ray = |index: usize| self.rays.get(index % RAYS).copied().unwrap_or_default();
        lerp(ray(index), ray(index + 1), at - at.floor())
    }
}

fn edge(balls: &[(f64, f64, f64)], (dx, dy): Flat) -> f64 {
    let mut low: f64 = 30.0;
    for (x, y, radius) in balls {
        let along = x * dx + y * dy;
        let left = radius * radius - x * x - y * y + along * along;
        if left > 0.0 {
            low = low.max(along + left.sqrt());
        }
    }
    let mut high = low + 12.0;
    for _ in 0..6 {
        let reach = f64::midpoint(low, high);
        if depth(balls, (dx * reach, dy * reach)) < 0.0 {
            low = reach;
        } else {
            high = reach;
        }
    }
    low
}

fn depth(balls: &[(f64, f64, f64)], (x, y): Flat) -> f64 {
    let mut depth: f64 = 1e9;
    for (index, (ball_x, ball_y, radius)) in balls.iter().enumerate() {
        let (across, down) = (x - ball_x, y - ball_y);
        let away = (across * across + down * down).sqrt() - radius;
        let melt = if index == MUZZLE { 18.0 } else { 22.0 };
        let near = (melt - (depth - away).abs()).max(0.0) / melt;
        depth = depth.min(away) - near * near * melt / 4.0;
    }
    depth
}

fn rounded(points: &[Flat]) -> Option<Path> {
    let (first, last) = (points.first()?, points.last()?);
    let mut shape = Shape::new();
    shape.move_to(halfway(*first, *last));
    let after = points.iter().skip(1).chain(std::iter::once(first));
    for (point, next) in points.iter().zip(after) {
        shape.quad_to(*point, halfway(*point, *next));
    }
    shape.close();
    shape.done()
}

#[derive(Debug, Clone, Copy)]
pub(super) struct OnFace {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) seen: f64,
}

fn skin(x: f64, y: f64) -> f64 {
    let round = 1.0 - (x / 86.0).powi(2) - ((y - 2.0) / 78.0).powi(2);
    let bump = (x / 24.0).powi(2) + ((y - 13.0) / 25.0).powi(2);
    62.0 * round.max(0.05).sqrt() + 20.0 * (-bump).exp()
}

impl Turned {
    pub(super) fn on_face(&self, x: f64, y: f64) -> OnFace {
        let (x, y) = (x * 0.9, y * 0.92 + 11.0);
        let z = skin(x, y);
        let outward = (z / 62.0).max(0.1) / 62.0;
        let [_, _, facing] = self.point([x / 7396.0, (y - 2.0) / 6084.0, outward]);
        let [x, y, _] = self.point([x, y, z]);
        OnFace {
            x,
            y,
            seen: clamp(facing / outward, 0.0, 1.12),
        }
    }

    pub(super) fn on_visible_face(&self, x: f64, y: f64) -> Flat {
        let mut point = self.on_face(x, y);
        if point.seen < 0.08 {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..7 {
                let share = f64::midpoint(low, high);
                if self.on_face(x * share, y).seen < 0.08 {
                    high = share;
                } else {
                    low = share;
                }
            }
            point = self.on_face(x * low, y);
        }
        (point.x, point.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Front,
    Back,
}

use Half::{Back, Front};

const DARK: [(f64, f64, Half); 18] = [
    (0.2, -0.97, Front),
    (0.25, -0.82, Front),
    (0.35, -0.65, Front),
    (0.5, -0.5, Front),
    (0.63, -0.35, Front),
    (0.68, -0.18, Front),
    (0.645, 0.0, Front),
    (0.64, 0.16, Front),
    (0.7, 0.33, Front),
    (0.8, 0.45, Front),
    (0.86, 0.5, Front),
    (0.76, 0.56, Back),
    (0.5, 0.5, Back),
    (0.28, 0.32, Back),
    (0.16, 0.02, Back),
    (0.12, -0.36, Back),
    (0.1, -0.75, Back),
    (0.12, -0.95, Back),
];

const PALE: [(f64, f64, Half); 13] = [
    (-0.19, -0.97, Front),
    (-0.28, -0.81, Front),
    (-0.43, -0.64, Front),
    (-0.57, -0.5, Front),
    (-0.71, -0.33, Front),
    (-0.84, -0.17, Front),
    (-0.96, -0.07, Front),
    (-0.93, 0.03, Back),
    (-0.68, 0.06, Back),
    (-0.42, -0.1, Back),
    (-0.24, -0.42, Back),
    (-0.14, -0.78, Back),
    (-0.12, -0.95, Back),
];

#[derive(Debug)]
pub(super) struct Patch {
    points: Vec<Point>,
    heart: Point,
}

pub(super) static DARK_PATCH: LazyLock<Patch> = LazyLock::new(|| Patch::new(&DARK));
pub(super) static PALE_PATCH: LazyLock<Patch> = LazyLock::new(|| Patch::new(&PALE));

fn unit([x, y, z]: Point) -> Point {
    let length = x.hypot(y).hypot(z);
    let length = if length == 0.0 { 1.0 } else { length };
    [x / length, y / length, z / length]
}

impl Patch {
    fn new(outline: &[(f64, f64, Half)]) -> Patch {
        let corners: Vec<Point> = outline
            .iter()
            .map(|(x, y, half)| {
                let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                [*x, *y, if *half == Back { -z } else { z }]
            })
            .collect();
        let count = corners.len();
        let corner = |index: usize| corners.get(index % count).copied().unwrap_or_default();
        let points: Vec<Point> = (0..count)
            .flat_map(|index| {
                let around = [
                    corner(index + count - 1),
                    corner(index),
                    corner(index + 1),
                    corner(index + 2),
                ];
                (0..7).map(move |step| unit(between(around, f64::from(step) / 7.0)))
            })
            .collect();
        let sum = points
            .iter()
            .fold([0.0; 3], |[a, b, c], [x, y, z]| [a + x, b + y, c + z]);
        Patch {
            points,
            heart: unit(sum),
        }
    }

    pub(super) fn seen(&self, turned: &Turned, outline: &Outline) -> Option<Path> {
        let line = self.line(turned);
        let [x, y, z] = turned.point(self.heart);
        let side = if z < 0.0 { -1.0 } else { 1.0 };
        let covers = is_inside(&line, (x * side * 0.97, y * side * 0.97));
        let mut shape = Shape::new();
        if covers != (side > 0.0) {
            shape.disc((0.0, 0.0), 400.0);
        }
        let points: Vec<Flat> = line
            .into_iter()
            .map(|(x, y)| {
                let reach = outline.reach((x, y));
                (x * reach, y * reach)
            })
            .collect();
        shape.push_polygon(&points);
        shape.done()
    }

    fn line(&self, turned: &Turned) -> Vec<Flat> {
        let mut line = Vec::with_capacity(self.points.len() + 24);
        let rim = |angle: f64| (angle.cos() * RIM, angle.sin() * RIM);
        let place = |point: &Point| {
            let [x, y, z] = turned.point(*point);
            (x, y, z < 0.0, y.atan2(x))
        };
        let Some((_, _, mut was_behind, mut before)) = self.points.last().map(place) else {
            return line;
        };
        for point in &self.points {
            let (x, y, behind, angle) = place(point);
            if behind && was_behind {
                let turn = angle - before;
                let turn = turn - TAU * (turn / TAU).round();
                let steps = (turn.abs() / 0.3).ceil() as usize;
                line.extend((1..steps).map(|step| rim(before + turn * step as f64 / steps as f64)));
            }
            line.push(if behind { rim(angle) } else { (x, y) });
            was_behind = behind;
            before = angle;
        }
        line
    }
}

fn between([a, b, c, d]: [Point; 4], t: f64) -> Point {
    let blend = |a: f64, b: f64, c: f64, d: f64| {
        0.5 * (2.0 * b
            + (c - a) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
            + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    };
    let ([ax, ay, az], [bx, by, bz], [cx, cy, cz], [dx, dy, dz]) = (a, b, c, d);
    [
        blend(ax, bx, cx, dx),
        blend(ay, by, cy, dy),
        blend(az, bz, cz, dz),
    ]
}

fn is_inside(line: &[Flat], (x, y): Flat) -> bool {
    let before = line.last().into_iter().chain(line);
    line.iter().zip(before).fold(false, |inside, (a, b)| {
        let crosses = (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0;
        inside != crosses
    })
}

#[derive(Debug, Clone)]
pub(super) struct Ear {
    pub(super) skin: Option<Path>,
    pub(super) inner: Option<Path>,
    pub(super) sides: Option<Path>,
    pub(super) near: f64,
    pub(super) seen: f64,
}

impl Ear {
    pub(super) fn new(side: f64, angle: f64, turned: &Turned, outline: &Outline) -> Ear {
        let (sin, cos) = angle.to_radians().sin_cos();
        let tip = {
            let [x, y, z] = EAR_TIP;
            let (dx, dy) = (x - EAR_HINGE.0, y - EAR_HINGE.1);
            let [x, y, _] = turned.point([
                side * (EAR_HINGE.0 + dx * cos - dy * sin),
                EAR_HINGE.1 + dx * sin + dy * cos,
                z - sin.abs() * 26.0,
            ]);
            (x, y)
        };
        let [foot, inside, behind] = [EAR_FOOT, EAR_INSIDE, EAR_BEHIND].map(|[x, y, z]| {
            let [x, y, _] = turned.point([side * x, y, z]);
            let length = x.hypot(y);
            let far = outline.reach((x, y)) - 8.0;
            if length > far {
                (x * far / length, y * far / length)
            } else {
                (x, y)
            }
        });
        let area = -side
            * ((tip.0 - foot.0) * (inside.1 - foot.1) - (tip.1 - foot.1) * (inside.0 - foot.0))
            / 3300.0;
        let heart = (
            (foot.0 * 0.9 + tip.0 + inside.0 * 1.1) / 3.0,
            (foot.1 + tip.1 + inside.1) / 3.0,
        );
        let toward = |point: Flat, share: f64| {
            (lerp(point.0, heart.0, share), lerp(point.1, heart.1, share))
        };
        let mut sides = Shape::new();
        taper(&mut sides, tip, foot);
        taper(&mut sides, tip, inside);
        let near = clamp((-side * turned.sin - 0.26) / 0.58, 0.0, 1.0);
        let feet = lerp(0.44, 0.54, near);
        Ear {
            skin: Shape::polygon(&hull(vec![foot, tip, inside, behind])),
            inner: Shape::polygon(&[toward(foot, feet), toward(tip, 0.3), toward(inside, feet)]),
            sides: sides.done(),
            near,
            seen: smooth(0.08, 0.42, area),
        }
    }
}

fn hull(mut points: Vec<Flat>) -> Vec<Flat> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let half = |points: &mut dyn Iterator<Item = Flat>| {
        let mut half: Vec<Flat> = Vec::new();
        for point in points {
            while let [.., before, last] = half.as_slice() {
                let turn = (last.0 - before.0) * (point.1 - before.1)
                    - (last.1 - before.1) * (point.0 - before.0);
                if turn > 0.0 {
                    break;
                }
                half.pop();
            }
            half.push(point);
        }
        half.pop();
        half
    };
    let mut around = half(&mut points.iter().copied());
    around.extend(half(&mut points.iter().rev().copied()));
    around
}

fn taper(shape: &mut Shape, from: Flat, to: Flat) {
    const WIDE: f64 = 9.5;
    const THIN: f64 = 3.8;
    let middle = halfway(from, to);
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx.hypot(dy);
    let length = if length == 0.0 { 1.0 } else { length };
    let (nx, ny) = (dy / length, -dx / length);
    for (point, radius) in [(from, WIDE), (middle, WIDE), (to, THIN)] {
        shape.disc(point, radius);
    }
    for (a, r, b, s) in [(from, WIDE, middle, WIDE), (middle, WIDE, to, THIN)] {
        shape.push_polygon(&[
            (a.0 + nx * r, a.1 + ny * r),
            (b.0 + nx * s, b.1 + ny * s),
            (b.0 - nx * s, b.1 - ny * s),
            (a.0 - nx * r, a.1 - ny * r),
        ]);
    }
}
