use super::Stance;
use super::curve::{clamp, lerp, smooth};
use super::pose::{Paw, Pose};

pub(super) const SPINE: usize = 22;
const NECK: usize = 9;
const TAIL: usize = 34;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Dot {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) z: f64,
    pub(super) r: f64,
    pub(super) u: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Bone {
    pub(super) dot: Dot,
    pub(super) f: f64,
    pub(super) y: f64,
}

#[derive(Debug, Clone, Copy)]
struct Spot {
    f: f64,
    y: f64,
    s: f64,
}

#[derive(Debug, Clone)]
pub(super) struct Leg {
    pub(super) paw: Paw,
    pub(super) dots: Vec<Dot>,
    pub(super) foot: Dot,
    pub(super) height: f64,
    pub(super) roll: f64,
    pub(super) sit: f64,
    pub(super) z: f64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    pub(super) along: f64,
    pub(super) across: f64,
    pitch: Option<(f64, f64)>,
    lift: f64,
    near: f64,
}

impl Frame {
    pub(super) fn new(stance: &Stance) -> Frame {
        let (across, along) = stance.angle.sin_cos();
        let pitch = stance.pose.pitch;
        Frame {
            along,
            across,
            pitch: (pitch != 0.0).then(|| pitch.to_radians().sin_cos()),
            lift: stance.pose.lift,
            near: stance.near(),
        }
    }

    pub(super) fn dot(&self, f: f64, y: f64, s: f64, r: f64) -> Dot {
        let (f, y) = match self.pitch {
            Some((sin, cos)) => {
                let (f, y) = (f + 10.0, y - 70.0);
                (f * cos - y * sin - 10.0, f * sin + y * cos + 70.0)
            }
            None => (f, y),
        };
        let s = s * self.near;
        let z = f * self.across + s * self.along;
        Dot {
            x: -f * self.along + s * self.across,
            y: -(y + self.lift) + z * 0.1,
            z,
            r,
            u: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Skeleton {
    pub(super) frame: Frame,
    pub(super) body: Vec<Dot>,
    pub(super) spine: Vec<Bone>,
    pub(super) legs: [Leg; 4],
    pub(super) tail: Vec<Dot>,
    pub(super) head: Dot,
}

fn bend(from: f64, by: f64, to: f64, t: f64) -> f64 {
    (1.0 - t) * (1.0 - t) * from + 2.0 * t * (1.0 - t) * by + t * t * to
}

fn joint(from: Spot, to: Spot, upper: f64, lower: f64, toward: Spot) -> Spot {
    let (df, dy, ds) = (to.f - from.f, to.y - from.y, to.s - from.s);
    let far = df.hypot(dy).hypot(ds).max(1.0);
    let full = (upper + lower) * 0.995;
    let stretch = if far > full { far / full } else { 1.0 };
    let (upper, lower) = (upper * stretch, lower * stretch);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let aside = (upper * upper - along * along).max(0.0).sqrt();
    let (uf, uy, us) = (df / far, dy / far, ds / far);
    let dot = toward.f * uf + toward.y * uy + toward.s * us;
    let (nf, ny, ns) = (
        toward.f - dot * uf,
        toward.y - dot * uy,
        toward.s - dot * us,
    );
    let length = nf.hypot(ny).hypot(ns);
    let length = if length == 0.0 { 1.0 } else { length };
    Spot {
        f: from.f + uf * along + nf / length * aside,
        y: from.y + uy * along + ny / length * aside,
        s: from.s + us * along + ns / length * aside,
    }
}

impl Skeleton {
    pub(super) fn new(stance: &Stance) -> Skeleton {
        let pose = &stance.pose;
        let frame = Frame::new(stance);
        let spine = spine(pose, &frame);
        let mut body: Vec<Dot> = spine.iter().map(|bone| bone.dot).collect();
        body.extend((1..=NECK).map(|i| {
            let t = i as f64 / 10.0;
            frame.dot(
                lerp(pose.chest_f, pose.head_f, t),
                lerp(pose.chest_y, pose.head_y - 14.0, t),
                pose.head_s * t,
                lerp(pose.chest_r, 33.0, smooth(0.0, 0.9, t)),
            )
        }));
        Skeleton {
            legs: Paw::ALL.map(|paw| leg(pose, &frame, paw)),
            tail: tail(pose, &frame, stance.aloft),
            head: frame.dot(pose.head_f, pose.head_y - 4.0, pose.head_s, 0.0),
            frame,
            body,
            spine,
        }
    }
}

fn spine(pose: &Pose, frame: &Frame) -> Vec<Bone> {
    let through = |hip: f64, mid: f64, chest: f64, t: f64| {
        bend(hip, 2.0 * mid - f64::midpoint(hip, chest), chest, t)
    };
    (0..=SPINE)
        .map(|i| {
            let t = i as f64 / SPINE as f64;
            let f = through(pose.hip_f, pose.mid_f, pose.chest_f, t);
            let y = through(pose.hip_y, pose.mid_y, pose.chest_y, t);
            let r = through(pose.hip_r, pose.mid_r, pose.chest_r, t);
            let s = through(pose.sway, pose.sway * 0.4, 0.0, t);
            let dot = frame.dot(f, y, s, r);
            Bone {
                dot: Dot { u: t, ..dot },
                f,
                y,
            }
        })
        .collect()
}

fn leg(pose: &Pose, frame: &Frame, paw: Paw) -> Leg {
    let roll = 1.0 - (pose.belly * pose.belly).min(1.0);
    let near = if paw.is_near() { 1.0 } else { -1.0 };
    let dots = if paw.is_fore() {
        foreleg(pose, frame, paw, near, roll)
    } else {
        hindleg(pose, frame, paw, near, roll)
    };
    let depth = if paw.is_fore() {
        16.0
    } else {
        lerp(14.0, -14.0, smooth(66.0, 92.0, pose.hip_y))
    };
    let (height, sit) = (pose.foot(paw).y, smooth(92.0, 66.0, pose.hip_y));
    let raised = paw == Paw::NearHind && height > 24.0 && sit > 0.5;
    Leg {
        paw,
        foot: dots.last().copied().unwrap_or_default(),
        dots,
        height,
        roll,
        sit,
        z: near * 18.0 * frame.near * frame.along
            + roll * 44.0
            + depth * frame.across
            + if raised { 12.0 } else { 0.0 },
    }
}

fn between(from: Spot, to: Spot, share: f64) -> Spot {
    Spot {
        f: lerp(from.f, to.f, share),
        y: lerp(from.y, to.y, share),
        s: lerp(from.s, to.s, share),
    }
}

fn against_the_glass(pose: &Pose, end: Spot, near: f64, leg: [Spot; 3]) -> [Spot; 2] {
    let [root, bone, by] = leg;
    let share = clamp(pose.glass, 0.0, 1.0);
    let shoulder = Spot {
        f: pose.chest_f + 10.0,
        y: pose.chest_y + 4.0,
        s: near * 25.0,
    };
    let root = between(root, shoulder, share);
    let down = Spot {
        f: 0.0,
        y: -1.0,
        s: near * 0.5,
    };
    let bone = between(bone, joint(root, end, 46.0, 54.0, down), share);
    let more = 0.8 * share;
    let pulled = Spot {
        f: bone.f,
        y: bone.y * (1.0 + more) - (root.y + end.y) * more / 2.0,
        s: bone.s * (1.0 + more) - (root.s + end.s) * more / 2.0,
    };
    [root, between(by, pulled, share)]
}

fn foreleg(pose: &Pose, frame: &Frame, paw: Paw, near: f64, roll: f64) -> Vec<Dot> {
    let foot = pose.foot(paw);
    let end = Spot {
        f: foot.f,
        y: foot.y,
        s: foot.s,
    };
    let elbow = pose.elbow_at(foot.y);
    let low = (pose.chest_y + pose.belly * pose.chest_r * 0.5).max(19.0);
    let raised = clamp((foot.y - low - 40.0) * 0.42, 0.0, 24.0) * (1.0 - elbow);
    let mut root = Spot {
        f: pose.chest_f + 12.0,
        y: low + near * roll * 12.0 + raised,
        s: near * 13.0 * (1.0 - roll) + pose.sway * 0.2 + roll * 22.0,
    };
    let back = Spot {
        f: lerp(-1.0, -0.6, elbow),
        y: lerp(-0.35, -1.0, elbow),
        s: 0.0,
    };
    let bone = joint(
        root,
        end,
        lerp(38.0, 48.0, elbow),
        lerp(38.0, 58.0, elbow),
        back,
    );
    let pull = lerp(1.25, 1.8, elbow);
    let mut by = Spot {
        f: bone.f * pull - (root.f + foot.f) * (pull - 1.0) / 2.0,
        y: (bone.y * pull - (root.y + foot.y) * (pull - 1.0) / 2.0).max(root.y.min(17.0)),
        s: bone.s,
    };
    if pose.glass > 0.01 {
        [root, by] = against_the_glass(pose, end, near, [root, bone, by]);
    }
    let big = if paw.is_near() {
        pose.near_big
    } else {
        pose.far_big
    };
    let mut dots: Vec<Dot> = (0..=30)
        .map(|i| {
            let t = f64::from(i) / 30.0;
            let dot = frame.dot(
                bend(root.f, by.f, foot.f, t),
                bend(root.y, by.y, foot.y, t),
                bend(root.s, by.s, foot.s, t),
                lerp(18.0, 14.5, smooth(0.0, 0.8, t)) * (1.0 + big * smooth(0.6, 1.0, t)),
            );
            Dot { u: t * 0.85, ..dot }
        })
        .collect();
    let (rise, reach) = foot.angle.to_radians().sin_cos();
    let flat = if foot.angle.to_radians().abs() < 0.3 {
        1.0
    } else {
        0.0
    };
    dots.extend((1..=4).map(|i| {
        let i = f64::from(i);
        let dot = frame.dot(
            foot.f + reach * 11.0 * i / 4.0,
            foot.y + (rise * 11.0 - flat) * i / 4.0,
            foot.s,
            (14.4 - i * 0.19) * (1.0 + big),
        );
        Dot {
            u: 0.85 + 0.0375 * i,
            ..dot
        }
    }));
    dots
}

fn hindleg(pose: &Pose, frame: &Frame, paw: Paw, near: f64, roll: f64) -> Vec<Dot> {
    let foot = pose.foot(paw);
    let slim = lerp(0.74, 0.56, smooth(50.0, 130.0, foot.y));
    let root = Spot {
        f: pose.hip_f + 2.0,
        y: pose.hip_y + pose.belly * pose.hip_r * 0.16 + near * roll * 12.0,
        s: near * pose.hip_r * 0.34 * (1.0 - roll) + pose.sway + roll * 20.0,
    };
    let length = 27.0 * (1.0 - roll * 0.5);
    let (rise, reach) = foot.angle.to_radians().sin_cos();
    let heel = Spot {
        f: foot.f - length * reach,
        y: (foot.y + length * rise).max(13.0),
        s: foot.s,
    };
    let forward = Spot {
        f: 1.0,
        y: 0.3 * -pose.belly,
        s: 0.0,
    };
    let knee = joint(root, heel, 38.0, 36.0, forward);
    let by_f = knee.f * 1.5 - (root.f + heel.f) * 0.25;
    let by_y = knee.y * 1.5 - (root.y + heel.y) * 0.25;
    let mut dots: Vec<Dot> = (0..=32)
        .map(|i| {
            let t = f64::from(i) / 32.0;
            let r = if t < 0.5 {
                lerp(pose.haunch, pose.haunch * slim, t * 2.0)
            } else {
                lerp(pose.haunch * slim, 14.0, smooth(0.5, 1.0, t))
            };
            let dot = frame.dot(
                bend(root.f, by_f, heel.f, t),
                bend(root.y, by_y, heel.y, t),
                bend(root.s, knee.s, heel.s, t),
                r,
            );
            Dot { u: t * 0.7, ..dot }
        })
        .collect();
    dots.extend((1..=9).map(|i| {
        let t = f64::from(i) / 9.0;
        let dot = frame.dot(
            lerp(heel.f, foot.f, t),
            lerp(heel.y, foot.y, t),
            foot.s,
            14.2,
        );
        Dot {
            u: 0.7 + 0.3 * t,
            ..dot
        }
    }));
    dots
}

pub(super) fn tail_marks(stance: &Stance, frame: &Frame) -> (Dot, Dot) {
    let tail = tail(&stance.pose, frame, stance.aloft);
    let at = |index: usize| tail.get(index).copied().unwrap_or_default();
    (at(TAIL / 2), at(TAIL))
}

fn tail(pose: &Pose, frame: &Frame, aloft: f64) -> Vec<Dot> {
    let step = 132.0 * pose.tail_length / TAIL as f64;
    let floor = clamp(pose.lift + aloft, 0.0, 70.0);
    let flat = pose.tail_side.abs() + pose.tail_wrap.abs() > 1.0;
    let mut at = Spot {
        f: pose.hip_f + pose.tail_f,
        y: pose.hip_y + pose.tail_y,
        s: pose.sway * 0.8,
    };
    (0..=TAIL)
        .map(|i| {
            let u = i as f64 / TAIL as f64;
            let r = lerp(13.6, 12.0, u);
            let y = at.y.max(r + 1.5 - floor);
            let dot = frame.dot(at.f, y, at.s, r);
            let bend = pose.tail_root + pose.tail_bend * u + pose.tail_curl * u * u * u;
            let (rise, reach) = bend.to_radians().sin_cos();
            let aside = pose.tail_side + pose.tail_wrap * smooth(0.0, 0.42, u);
            let (out, on) = if flat {
                aside.to_radians().sin_cos()
            } else {
                (0.0, 1.0)
            };
            at = Spot {
                f: at.f - reach * on * step,
                y: y + rise * step,
                s: at.s + reach * out * step,
            };
            Dot { u, ..dot }
        })
        .collect()
}

impl Stance {
    pub(super) fn near(&self) -> f64 {
        if self.mirrored { -1.0 } else { 1.0 }
    }

    pub(super) fn yaw(&self) -> f64 {
        let turned = -self.pose.turn * self.face + self.glance.turn;
        let whole = std::f64::consts::TAU * self.spin.signum() * self.spin.abs().powf(1.94);
        1.05 * (turned / 1.05).tanh() + whole
    }

    pub(super) fn nod(&self) -> f64 {
        clamp(self.pose.nod + self.glance.nod, -0.6, 0.75)
    }

    pub(super) fn roll(&self) -> f64 {
        let side = if self.face >= 0.0 {
            (self.face * 2.0).min(1.0)
        } else {
            (self.face * 2.0).max(-1.0)
        };
        -self.pose.tilt.to_radians() * side
    }
}
