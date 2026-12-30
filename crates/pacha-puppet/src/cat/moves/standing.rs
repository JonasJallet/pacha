use super::super::pose::{Pose, pose};
use super::postures::{LOAF, STAND};
use super::rhythm::{bell, stepping, swing};
use super::{Act, Life, Move, Posture};

const BOW: Pose = pose!(STAND,
    hip_f: -50.0, hip_y: 114.0, hip_r: 46.0, mid_f: -12.0, mid_y: 82.0, mid_r: 43.0,
    chest_f: 34.0, chest_y: 52.0, chest_r: 42.0, head_f: 74.0, head_y: 108.0, near_fore_f: 100.0,
    far_fore_f: 114.0, near_hind_f: -54.0, far_hind_f: -42.0, near_hind_a: 58.0, far_hind_a: 58.0,
    tail_root: 66.0, tail_bend: 30.0, tail_curl: -96.0, eyes: 0.0, lids: 1.0, ear_l: 8.0,
    ear_r: 8.0
);

const ARCHED: Pose = pose!(STAND,
    hip_f: -46.0, hip_y: 106.0, mid_f: -12.0, mid_y: 142.0, mid_r: 44.0, chest_f: 20.0,
    chest_y: 104.0, head_f: 58.0, head_y: 140.0, nod: 0.2, near_fore_f: 20.0, far_fore_f: 32.0,
    near_hind_f: -46.0, far_hind_f: -34.0, tail_root: 74.0, tail_bend: 20.0, tail_curl: -40.0,
    eyes: 0.0, lids: -1.0, ear_l: 14.0, ear_r: 14.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Stretch,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 3.4,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            tail: 0.6,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, STAND),
            (0.2, pose!(BOW, head_y: 118.0)),
            (0.32, BOW),
            (
                0.52,
                pose!(BOW,
                    head_y: 104.0, chest_y: 49.0, mouth: 0.9, nod: -0.2, ear_l: 18.0, ear_r: 18.0
                ),
            ),
            (
                0.66,
                pose!(STAND,
                    hip_f: -40.0, chest_f: 40.0, head_f: 78.0, head_y: 176.0, near_fore_f: 50.0,
                    far_fore_f: 62.0, near_hind_f: -76.0, near_hind_a: 78.0, far_hind_f: -46.0,
                    eyes: 0.2
                ),
            ),
            (
                0.8,
                pose!(STAND,
                    hip_f: -34.0, chest_f: 46.0, head_f: 84.0, head_y: 180.0, near_fore_f: 50.0,
                    far_fore_f: 62.0, near_hind_f: -112.0, near_hind_y: 26.0, near_hind_a: 120.0,
                    far_hind_f: -40.0, eyes: 0.0, lids: 1.0, hip_y: 102.0
                ),
            ),
            (1.0, STAND),
        ],
        rhythm: Some(stretch),
        ..Move::PLAIN
    },
    Move {
        act: Act::Arch,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 2.3,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, STAND),
            (0.35, ARCHED),
            (0.62, pose!(ARCHED, mid_y: 146.0)),
            (1.0, STAND),
        ],
        rhythm: Some(arch),
        ..Move::PLAIN
    },
    Move {
        act: Act::Spin,
        from: Posture::Stand,
        to: Posture::Loaf,
        lasts: 2.4,
        spins: true,
        life: Life {
            gaze: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, STAND),
            (
                0.15,
                pose!(STAND, head_y: 140.0, head_f: 62.0, nod: 0.3, chest_y: 92.0),
            ),
            (
                0.7,
                pose!(STAND, head_y: 138.0, head_f: 60.0, nod: 0.3, chest_y: 88.0, hip_y: 92.0),
            ),
            (
                0.86,
                pose!(STAND,
                    hip_y: 76.0, chest_y: 58.0, head_y: 130.0, head_f: 58.0, mid_y: 68.0,
                    near_fore_f: 46.0, far_fore_f: 56.0
                ),
            ),
            (1.0, LOAF),
        ],
        rhythm: Some(spin),
        ..Move::PLAIN
    },
    Move {
        act: Act::Sniff,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 3.0,
        life: Life {
            gaze: 0.0,
            blink: 0.6,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, STAND),
            (
                0.2,
                pose!(STAND,
                    head_f: 74.0, head_y: 104.0, nod: 0.28, chest_y: 90.0, chest_f: 30.0, look_y: 5.0
                ),
            ),
            (
                0.75,
                pose!(STAND,
                    head_f: 82.0, head_y: 102.0, nod: 0.28, chest_y: 89.0, chest_f: 31.0, look_y: 5.0
                ),
            ),
            (1.0, STAND),
        ],
        rhythm: Some(sniff),
        ..Move::PLAIN
    },
    Move {
        act: Act::Quiver,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 2.4,
        life: Life {
            tail: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, STAND),
            (
                0.2,
                pose!(STAND,
                    tail_root: 82.0, tail_bend: 14.0, tail_curl: -34.0, head_y: 182.0, eyes: 0.0,
                    lids: 1.0, ear_l: 3.0, ear_r: 3.0
                ),
            ),
            (
                0.82,
                pose!(STAND,
                    tail_root: 82.0, tail_bend: 14.0, tail_curl: -34.0, head_y: 182.0, eyes: 0.0,
                    lids: 1.0
                ),
            ),
            (1.0, STAND),
        ],
        rhythm: Some(quiver),
        ..Move::PLAIN
    },
];

fn stretch(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.3 * d, 0.54 * d, 0.2);
    p.hip_y += a * 0.9 * swing(t, 8.0, 0.0);
    p.near_fore_f += a * 1.2 * swing(t, 8.0, 0.0);
}

fn arch(p: &mut Pose, t: f64, d: f64) {
    p.mid_y += bell(t, 0.3 * d, 0.68 * d, 0.2) * 1.0 * swing(t, 8.0, 0.0);
}

fn spin(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.78 * d, 0.25);
    stepping(p, t, 1.9, 15.0 * a, 11.0 * a);
}

fn sniff(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.18 * d, 0.8 * d, 0.25);
    p.head_f += a * 3.0 * swing(t, 1.1, 0.0);
    p.head_y += a * 1.6 * swing(t, 4.6, 0.0);
    p.turn += a * 0.22 * swing(t, 0.5, 0.0);
}

fn quiver(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.2 * d, 0.84 * d, 0.2);
    p.tail_bend += a * 7.0 * swing(t, 8.5, 0.0);
    p.tail_curl += a * 9.0 * swing(t, 8.5, 0.25);
    p.hip_y += a * 0.8 * swing(t, 8.5, 0.1);
}
