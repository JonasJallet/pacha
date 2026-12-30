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

const EAR: Point = [40.0, -40.0, -8.0];
const EAR_TALL: f64 = 43.0;
const EAR_LEAN: f64 = 16.0;
const EAR_DEEP: f64 = 5.0;
const EAR_BELLY: f64 = 1.12;
const EAR_SEAM: f64 = 2.4;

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

fn toward(a: Flat, b: Flat, share: f64) -> Flat {
    (lerp(a.0, b.0, share), lerp(a.1, b.1, share))
}

fn halfway(a: Flat, b: Flat) -> Flat {
    toward(a, b, 0.5)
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

    fn rim(&self, angle: f64, inside: f64) -> Flat {
        let (y, x) = angle.sin_cos();
        let reach = self.reach((x, y)) - inside;
        (x * reach, y * reach)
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
    pub(super) root: Option<Path>,
    pub(super) inner: Option<Path>,
    pub(super) near: f64,
    pub(super) seen: f64,
}

impl Ear {
    pub(super) fn new(side: f64, angle: f64, turned: &Turned, outline: &Outline) -> Ear {
        const CENTRE: Flat = (0.0, 0.0);
        let [x, y, z] = EAR;
        let [x, y, near] = turned.point([side * x, y, z]);
        let at = y.atan2(x);
        let yaw = turned.sin.atan2(turned.cos);
        let (sin, cos) = (yaw - 0.45 * turned.sin).sin_cos();
        let wide = (57.0 * cos - side * 32.0 * sin).hypot(37.0) / 68.0;
        let half = clamp(wide, 0.66, 1.06) * 0.35;
        let outward = if turned.cos < 0.0 { -side } else { side };
        let foot = |half: f64, inside: f64| {
            (
                outline.rim(at + outward * half, inside),
                outline.rim(at - outward * half, inside),
            )
        };
        let (outer, inner) = foot(half, EAR_DEEP);
        let base = halfway(outer, inner);
        let lean = side * EAR_LEAN * cos + 3.0 * sin;
        let rise = -(EAR_TALL * EAR_TALL - lean * lean).sqrt();
        let tall = 0.98 * (1.0 - 0.3 * turned.nod_sin.abs()) * (1.0 - 0.08 * turned.sin.abs());
        let (tilt_sin, tilt_cos) = (angle.to_radians() * side).sin_cos();
        let tip = (
            base.0 + (lean * tilt_cos - rise * tilt_sin) * tall,
            base.1 + (lean * tilt_sin + rise * tilt_cos) * tall,
        );
        let buried = |point: Flat| toward(toward(point, base, 0.3), CENTRE, 0.35);
        let mut whole = leaf(outer, tip, inner);
        whole.line_to(buried(inner));
        whole.line_to(buried(outer));
        whole.close();
        let (from, to) = foot(half + 0.05, 0.2);
        let seam = EAR_SEAM * smooth(0.1, 0.45, turned.cos.abs());
        let mut root = Shape::new();
        root.move_to(from);
        root.quad_to(toward(halfway(from, to), CENTRE, 0.3), to);
        for step in -4..=4 {
            let along = f64::from(step) / 4.0;
            let over = seam * (1.0 - along * along);
            root.line_to(outline.rim(at + outward * half * along, -over));
        }
        root.close();
        let seen = smooth(0.0, 0.5, (yaw + side * 0.25).cos());
        let above = tip.0.hypot(tip.1) - outline.reach(tip) + EAR_DEEP;
        let covered = clamp((EAR_DEEP + 1.0) / above.max(12.0), 0.0, 0.8);
        Ear {
            skin: whole.done(),
            root: root.done(),
            inner: pink(
                toward(outer, tip, covered),
                tip,
                toward(inner, tip, covered),
                seen,
            ),
            near,
            seen,
        }
    }
}

fn middle(a: Flat, b: Flat, c: Flat) -> Flat {
    ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0)
}

fn leaf(outer: Flat, tip: Flat, inner: Flat) -> Shape {
    let heart = middle(outer, tip, inner);
    let belly = |foot: Flat| toward(heart, halfway(foot, tip), EAR_BELLY);
    let mut shape = Shape::new();
    shape.move_to(outer);
    shape.quad_to(belly(outer), tip);
    shape.quad_to(belly(inner), inner);
    shape
}

fn pink(outer: Flat, tip: Flat, inner: Flat, seen: f64) -> Option<Path> {
    let heart = middle(outer, tip, inner);
    let small = |point: Flat, share: f64| toward(heart, point, share * seen);
    let mut shape = leaf(small(outer, 0.56), small(tip, 0.62), small(inner, 0.56));
    shape.close();
    shape.done()
}
