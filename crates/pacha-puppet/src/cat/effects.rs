use super::Cat;
use super::brush::{Brush, Rgb, Shape, WHITE};
use super::curve::{clamp, lerp, smooth};
use super::moves::{Act, KNOCKS};
use super::skeleton::Skeleton;

const INK: Rgb = [0x4a, 0x3a, 0x3f];
const FLY: Rgb = [0x2b, 0x1f, 0x23];
const FLIGHT: [(f64, f64, f64); 9] = [
    (0.0, -222.0, -350.0),
    (0.1, -140.0, -236.0),
    (0.32, 80.0, -306.0),
    (0.46, -70.0, -296.0),
    (0.53, -128.0, -270.0),
    (0.6, -84.0, -304.0),
    (0.66, -140.0, -262.0),
    (0.78, -214.0, -326.0),
    (1.0, -226.0, -358.0),
];

pub(super) fn draw(brush: &mut Brush<'_>, cat: &Cat, skeleton: &Skeleton) {
    match cat.act() {
        Act::Fly => fly(brush, cat),
        Act::Knock => knock(brush, cat.time, skeleton),
        _ => {}
    }
}

fn slope(before: (f64, f64), at: (f64, f64), after: (f64, f64)) -> f64 {
    let rise = (at.1 - before.1) / (at.0 - before.0);
    let next = (after.1 - at.1) / (after.0 - at.0);
    if rise * next <= 0.0 {
        0.0
    } else {
        2.0 * rise * next / (rise + next)
    }
}

fn along(path: &[(f64, f64)], at: f64) -> f64 {
    let ends = |index: usize| path.get(index).copied();
    let after = path
        .iter()
        .position(|(time, _)| *time >= at)
        .unwrap_or(path.len().saturating_sub(1))
        .max(1);
    let (Some(from), Some(to)) = (ends(after - 1), ends(after)) else {
        return 0.0;
    };
    let leaving = after
        .checked_sub(2)
        .and_then(ends)
        .map_or(0.0, |before| slope(before, from, to));
    let arriving = ends(after + 1).map_or(0.0, |next| slope(from, to, next));
    let span = to.0 - from.0;
    let u = clamp((at - from.0) / span, 0.0, 1.0);
    let (u2, u3) = (u * u, u * u * u);
    (2.0 * u3 - 3.0 * u2 + 1.0) * from.1
        + (u3 - 2.0 * u2 + u) * span * leaving
        + (3.0 * u2 - 2.0 * u3) * to.1
        + (u3 - u2) * span * arriving
}

fn fly(brush: &mut Brush<'_>, cat: &Cat) {
    let at = cat.time / cat.score.plan.lasts;
    if at > 1.0 {
        return;
    }
    let tremble = cat.clock * 9.0;
    let across = FLIGHT.map(|(time, x, _)| (time, x));
    let down = FLIGHT.map(|(time, _, y)| (time, y));
    let x = along(&across, at) + 9.0 * tremble.sin() + 5.0 * (tremble * 1.7).sin();
    let y = along(&down, at) + 8.0 * (tremble * 1.3).cos();
    let shown = smooth(0.0, 0.08, at) * (1.0 - smooth(0.86, 1.0, at));
    let kept = brush.save();
    brush.translate(-x * cat.facing(), y);
    let beat = 0.5 + 0.5 * (cat.clock * 90.0).sin();
    for side in [-1.0, 1.0] {
        let wing = brush.save();
        brush.translate(5.0 * side, -6.0);
        brush.rotate(-0.7 * side);
        let mut shape = Shape::new();
        shape.oval((0.0, 0.0), (6.0, 3.0 + 3.0 * beat));
        brush.set_alpha(0.85 * shown);
        brush.fill(shape.done().as_ref(), WHITE);
        brush.restore(wing);
    }
    let mut body = Shape::new();
    body.oval((0.0, 0.0), (5.4, 4.4));
    brush.set_alpha(shown);
    brush.fill(body.done().as_ref(), FLY);
    brush.restore(kept);
}

fn knock(brush: &mut Brush<'_>, time: f64, skeleton: &Skeleton) {
    let since = KNOCKS
        .iter()
        .map(|knock| time - knock + 0.02)
        .filter(|since| (0.0..0.32).contains(since))
        .fold(0.32, f64::min)
        / 0.32;
    let [near, ..] = &skeleton.legs;
    if since >= 1.0 {
        return;
    }
    let foot = near.foot;
    let out = if foot.x > 0.0 { 1.0 } else { -1.0 };
    let from = 27.0 + 13.0 * smooth(0.0, 0.8, since);
    let to = from + 13.0 * (1.0 - since * 0.6);
    let mut marks = Shape::new();
    for angle in [-1.5_f64, -0.86, -0.22, 0.42] {
        let (sin, cos) = angle.sin_cos();
        marks.move_to((foot.x + cos * out * from, foot.y + sin * from));
        marks.line_to((foot.x + cos * out * to, foot.y + sin * to));
    }
    let marks = marks.done();
    brush.set_alpha(1.0 - smooth(0.55, 1.0, since));
    for (color, width) in [(WHITE, 10.0), (INK, 4.6)] {
        brush.stroke(marks.as_ref(), color, lerp(width, width * 0.3, since));
    }
    brush.set_alpha(1.0);
}
