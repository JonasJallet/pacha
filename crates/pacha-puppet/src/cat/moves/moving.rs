use super::super::pose::{Paw, Pose, pose};
use super::postures::{CROUCH, STAND};
use super::rhythm::{bell, step, swing};
use super::{Act, Life, Move, Posture, Repeats};

const GATHERED: Pose = pose!(STAND,
    turn: 0.68, hip_f: -34.0, hip_y: 96.0, mid_f: -8.0, mid_y: 122.0, mid_r: 45.0, chest_f: 18.0,
    chest_y: 92.0, head_f: 58.0, head_y: 158.0, near_fore_f: -8.0, near_fore_y: 36.0,
    far_fore_f: 6.0, far_fore_y: 30.0, near_hind_f: 2.0, near_hind_y: 30.0, far_hind_f: 16.0,
    far_hind_y: 36.0, near_hind_a: 20.0, far_hind_a: 20.0, tail_root: 14.0, tail_bend: 10.0,
    tail_curl: 10.0, lift: 8.0, ear_l: 12.0, ear_r: 12.0
);

const FLYING: Pose = pose!(STAND,
    turn: 0.72, hip_f: -72.0, hip_y: 102.0, mid_f: -20.0, mid_y: 98.0, mid_r: 41.0, chest_f: 36.0,
    chest_y: 106.0, head_f: 78.0, head_y: 170.0, near_fore_f: 106.0, near_fore_y: 52.0,
    far_fore_f: 118.0, far_fore_y: 60.0, near_hind_f: -132.0, near_hind_y: 48.0,
    far_hind_f: -122.0, far_hind_y: 56.0, near_hind_a: 128.0, far_hind_a: 128.0, tail_root: 6.0,
    tail_bend: -14.0, tail_curl: 10.0, lift: 26.0, ear_l: 16.0, ear_r: 16.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Walk,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 0.92,
        repeats: Repeats::Loops,
        speed: 78.0,
        life: Life {
            rate: 0.5,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, pose!(STAND, head_y: 170.0, turn: 0.5)),
            (1.0, pose!(STAND, head_y: 170.0, turn: 0.5)),
        ],
        rhythm: Some(walk),
        ..Move::PLAIN
    },
    Move {
        act: Act::Trot,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 0.46,
        repeats: Repeats::Loops,
        speed: 230.0,
        life: Life {
            rate: 0.8,
            gaze: 0.5,
            head: 0.5,
            ..Life::PLAIN
        },
        keys: &[
            (
                0.0,
                pose!(STAND,
                    hip_y: 101.0, chest_y: 104.0, head_y: 178.0, head_f: 62.0, turn: 0.62,
                    tail_root: 40.0
                ),
            ),
            (
                1.0,
                pose!(STAND,
                    hip_y: 101.0, chest_y: 104.0, head_y: 178.0, head_f: 62.0, turn: 0.62,
                    tail_root: 40.0
                ),
            ),
        ],
        rhythm: Some(trot),
        ..Move::PLAIN
    },
    Move {
        act: Act::Gallop,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 0.42,
        repeats: Repeats::Loops,
        speed: 560.0,
        life: Life {
            rate: 1.2,
            gaze: 0.3,
            tail: 0.4,
            blink: 0.3,
            head: 0.3,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, GATHERED),
            (
                0.22,
                pose!(STAND,
                    turn: 0.7, hip_f: -46.0, hip_y: 90.0, chest_f: 32.0, chest_y: 112.0, head_f: 72.0,
                    head_y: 176.0, near_fore_f: 70.0, near_fore_y: 60.0, far_fore_f: 84.0,
                    far_fore_y: 66.0, near_hind_f: -52.0, near_hind_y: 15.0, far_hind_f: -30.0,
                    far_hind_y: 15.0, near_hind_a: 70.0, far_hind_a: 60.0, ear_l: 14.0, ear_r: 14.0,
                    tail_root: 10.0, tail_bend: 0.0, tail_curl: 0.0, lift: 6.0
                ),
            ),
            (0.46, FLYING),
            (
                0.7,
                pose!(STAND,
                    turn: 0.7, hip_f: -62.0, hip_y: 112.0, chest_f: 26.0, chest_y: 88.0, head_f: 66.0,
                    head_y: 150.0, mid_y: 104.0, near_fore_f: 52.0, near_fore_y: 15.0,
                    far_fore_f: 76.0, far_fore_y: 17.0, near_hind_f: -86.0, near_hind_y: 70.0,
                    far_hind_f: -70.0, far_hind_y: 76.0, near_hind_a: 110.0, far_hind_a: 110.0,
                    ear_l: 12.0, ear_r: 12.0, tail_root: 24.0, tail_bend: 10.0, tail_curl: 0.0,
                    lift: 2.0
                ),
            ),
            (1.0, GATHERED),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Stalk,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 1.5,
        repeats: Repeats::Loops,
        speed: 36.0,
        life: Life {
            gaze: 0.0,
            blink: 0.2,
            tail: 0.5,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, pose!(CROUCH, turn: 0.48, nod: 0.06)),
            (1.0, pose!(CROUCH, turn: 0.48, nod: 0.06)),
        ],
        rhythm: Some(stalk),
        ..Move::PLAIN
    },
    Move {
        act: Act::Wiggle,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 1.15,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            tail: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CROUCH),
            (
                0.2,
                pose!(CROUCH, hip_y: 84.0, chest_y: 50.0, head_y: 94.0, turn: 0.45, pupils: 1.26),
            ),
            (
                1.0,
                pose!(CROUCH, hip_y: 82.0, chest_y: 50.0, head_y: 94.0, turn: 0.45, pupils: 1.28),
            ),
        ],
        rhythm: Some(wiggle),
        ..Move::PLAIN
    },
    Move {
        act: Act::Pounce,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 0.86,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            tail: 0.3,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CROUCH),
            (
                0.14,
                pose!(CROUCH,
                    hip_f: -44.0, hip_y: 58.0, chest_y: 50.0, mid_y: 60.0, squash: 0.95,
                    near_hind_f: -50.0, turn: 0.5, pupils: 1.25
                ),
            ),
            (
                0.36,
                pose!(FLYING, lift: 74.0, pitch: 15.0, ahead: 86.0, pupils: 1.2, eyes: 1.0),
            ),
            (
                0.55,
                pose!(FLYING,
                    lift: 78.0, pitch: -6.0, ahead: 170.0, near_hind_f: -108.0, far_hind_f: -96.0,
                    pupils: 1.2
                ),
            ),
            (
                0.74,
                pose!(CROUCH,
                    ahead: 238.0, turn: 0.5, nod: 0.2, lift: 12.0, pitch: -10.0, chest_y: 52.0,
                    hip_y: 98.0, head_y: 92.0, near_fore_f: 62.0, far_fore_f: 76.0,
                    near_hind_f: -72.0, near_hind_y: 50.0, far_hind_y: 56.0, far_hind_f: -58.0,
                    near_hind_a: 80.0, far_hind_a: 80.0
                ),
            ),
            (
                0.87,
                pose!(CROUCH,
                    ahead: 250.0, hip_y: 60.0, chest_y: 46.0, head_y: 86.0, squash: 0.95,
                    near_fore_f: 54.0, far_fore_f: 66.0
                ),
            ),
            (1.0, pose!(CROUCH, ahead: 250.0)),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Swat,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 1.3,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CROUCH),
            (
                0.16,
                pose!(CROUCH,
                    near_fore_f: 34.0, near_fore_y: 64.0, chest_y: 68.0, head_y: 116.0, hip_f: -52.0
                ),
            ),
            (
                0.28,
                pose!(CROUCH,
                    near_fore_f: 138.0, near_fore_y: 46.0, near_fore_a: 10.0, chest_y: 68.0,
                    chest_f: 38.0, head_f: 58.0, head_y: 122.0, tilt: -5.0, turn: 0.3
                ),
            ),
            (
                0.42,
                pose!(CROUCH, near_fore_f: 44.0, near_fore_y: 60.0, chest_y: 68.0, head_y: 114.0),
            ),
            (
                0.54,
                pose!(CROUCH,
                    near_fore_f: 142.0, near_fore_y: 38.0, near_fore_a: 0.0, chest_y: 68.0,
                    chest_f: 38.0, head_f: 58.0, head_y: 121.0, tilt: -6.0, turn: 0.3
                ),
            ),
            (0.72, pose!(CROUCH, near_fore_f: 60.0, near_fore_y: 24.0)),
            (1.0, CROUCH),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Land,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 0.6,
        keys: &[
            (
                0.0,
                pose!(CROUCH,
                    hip_y: 52.0, mid_y: 48.0, chest_y: 42.0, head_y: 80.0, squash: 0.92, ear_l: 12.0,
                    ear_r: 12.0
                ),
            ),
            (1.0, CROUCH),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Climb,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 0.8,
        repeats: Repeats::Loops,
        speed: 92.0,
        life: Life {
            gaze: 0.3,
            rate: 0.7,
            head: 0.3,
            ..Life::PLAIN
        },
        keys: &[
            (
                0.0,
                pose!(STAND,
                    pitch: 86.0, head_y: 112.0, head_f: 92.0, nod: -0.2, pupils: 1.1,
                    tail_root: -10.0, tail_bend: 20.0, tail_curl: 10.0
                ),
            ),
            (
                1.0,
                pose!(STAND,
                    pitch: 86.0, head_y: 112.0, head_f: 92.0, nod: -0.2, pupils: 1.1,
                    tail_root: -10.0, tail_bend: 20.0, tail_curl: 10.0
                ),
            ),
        ],
        rhythm: Some(climb),
        ..Move::PLAIN
    },
];

fn walk(p: &mut Pose, t: f64, d: f64) {
    let u = t / d;
    let stride = 78.0 * d * 0.64;
    step(p, Paw::NearHind, u, stride, 0.64, 15.0, -58.0);
    step(p, Paw::NearFore, u + 0.25, stride, 0.64, 16.0, 30.0);
    step(p, Paw::FarHind, u + 0.5, stride, 0.64, 15.0, -46.0);
    step(p, Paw::FarFore, u + 0.75, stride, 0.64, 16.0, 42.0);
    p.hip_y += 2.6 * swing(u, 2.0, 0.1);
    p.chest_y += 2.6 * swing(u, 2.0, 0.35);
    p.head_y += 3.0 * swing(u, 2.0, 0.42);
    p.head_f += 2.5 * swing(u, 2.0, 0.2);
    p.tilt += 1.6 * swing(u, 1.0, 0.0);
    p.head_s += 2.0 * swing(u, 1.0, 0.0);
    p.tail_bend += 12.0 * swing(u, 1.0, 0.2);
    p.tail_curl += 22.0 * swing(u, 1.0, 0.35);
}

fn trot(p: &mut Pose, t: f64, d: f64) {
    let u = t / d;
    let stride = 230.0 * d * 0.46;
    step(p, Paw::NearHind, u, stride, 0.46, 21.0, -58.0);
    step(p, Paw::FarFore, u + 0.02, stride, 0.46, 24.0, 42.0);
    step(p, Paw::FarHind, u + 0.5, stride, 0.46, 21.0, -46.0);
    step(p, Paw::NearFore, u + 0.52, stride, 0.46, 24.0, 32.0);
    p.lift += 4.0 + 4.0 * swing(u, 2.0, 0.4);
    p.head_y += 2.5 * swing(u, 2.0, 0.62);
    p.tail_bend += 10.0 * swing(u, 2.0, 0.2);
    p.tail_curl += 16.0 * swing(u, 2.0, 0.4);
    p.ear_l += 3.0 * swing(u, 2.0, 0.7);
    p.ear_r += 3.0 * swing(u, 2.0, 0.7);
}

fn stalk(p: &mut Pose, t: f64, d: f64) {
    let u = t / d;
    let stride = 36.0 * d * 0.72;
    step(p, Paw::NearHind, u, stride, 0.72, 9.0, -44.0);
    step(p, Paw::NearFore, u + 0.25, stride, 0.72, 11.0, 44.0);
    step(p, Paw::FarHind, u + 0.5, stride, 0.72, 9.0, -32.0);
    step(p, Paw::FarFore, u + 0.75, stride, 0.72, 11.0, 56.0);
    p.hip_y += 3.0 * swing(u, 2.0, 0.0);
    p.chest_y += 3.0 * swing(u, 2.0, 0.3);
    p.tail_curl += 12.0 * swing(u, 1.0, 0.0);
}

fn wiggle(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.12 * d, d + 0.2, 0.2);
    let w = swing(t, 3.6, 0.0);
    p.sway += a * 9.0 * w;
    p.hip_f += a * 3.0 * w;
    p.tail_bend += a * 26.0 * swing(t, 3.6, 0.2);
    p.tail_curl += a * 20.0 * swing(t, 3.6, 0.35);
    p.near_hind_y += a * 6.0 * w.max(0.0);
    p.far_hind_y += a * 6.0 * (-w).max(0.0);
}

fn climb(p: &mut Pose, t: f64, d: f64) {
    let u = t / d;
    step(p, Paw::NearHind, u, 44.0, 0.6, 12.0, -56.0);
    step(p, Paw::NearFore, u + 0.5, 50.0, 0.6, 14.0, 34.0);
    step(p, Paw::FarHind, u + 0.5, 44.0, 0.6, 12.0, -44.0);
    step(p, Paw::FarFore, u, 50.0, 0.6, 14.0, 46.0);
    p.hip_f += 5.0 * swing(u, 2.0, 0.0);
    p.chest_f += 5.0 * swing(u, 2.0, 0.2);
    p.head_f += 4.0 * swing(u, 2.0, 0.3);
    p.tilt += 4.0 * swing(u, 1.0, 0.0);
}
