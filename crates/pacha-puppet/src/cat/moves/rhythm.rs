pub(super) use std::f64::consts::TAU;

use super::super::curve::smooth;
use super::super::pose::{Paw, Pose};

pub(super) const STROKE: f64 = 3.8;
pub(in crate::cat) const KNOCKS: [f64; 4] = [1.5, 1.8, 3.15, 3.45];

pub(super) fn swing(t: f64, hz: f64, phase: f64) -> f64 {
    (TAU * (t * hz - phase)).sin()
}

pub(super) fn bell(t: f64, from: f64, to: f64, soft: f64) -> f64 {
    smooth(from, from + soft, t) * (1.0 - smooth(to - soft, to, t))
}

pub(super) fn hump(u: f64, from: f64, to: f64) -> f64 {
    if u <= from || u >= to {
        0.0
    } else {
        (std::f64::consts::PI * (u - from) / (to - from))
            .sin()
            .powi(2)
    }
}

pub(super) fn stroke(t: f64) -> f64 {
    let turns = (t - 0.4) / STROKE;
    (turns - turns.floor()) * 2.0
}

pub(super) fn hit(t: f64) -> f64 {
    KNOCKS
        .iter()
        .map(|knock| smooth(-0.12, 0.0, t - knock) * (1.0 - smooth(0.05, 0.22, t - knock)))
        .fold(0.0, f64::max)
}

pub(super) fn step(
    pose: &mut Pose,
    paw: Paw,
    phase: f64,
    stride: f64,
    duty: f64,
    lift: f64,
    rest: f64,
) {
    let phase = phase - phase.floor();
    let mut foot = pose.foot(paw);
    if phase < duty {
        foot.f = rest + stride * (0.5 - phase / duty);
    } else {
        let u = (phase - duty) / (1.0 - duty);
        let raised = (std::f64::consts::PI * u).sin();
        foot.f = rest + stride * (u * u * (3.0 - 2.0 * u) - 0.5);
        foot.y += lift * raised;
        if !paw.is_fore() {
            foot.angle += 26.0 * raised;
        }
    }
    pose.set_foot(paw, foot);
}

pub(super) fn stepping(pose: &mut Pose, t: f64, hz: f64, stride: f64, lift: f64) {
    for (paw, phase) in [
        (Paw::NearHind, 0.0),
        (Paw::NearFore, 0.25),
        (Paw::FarHind, 0.5),
        (Paw::FarFore, 0.75),
    ] {
        let rest = pose.foot(paw).f;
        step(pose, paw, t * hz + phase, stride, 0.62, lift, rest);
    }
}
