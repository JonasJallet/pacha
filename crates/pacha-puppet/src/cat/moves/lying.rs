use super::super::pose::{Pose, SIT, pose};
use super::postures::{CURL, LOAF, SIDE};
use super::rhythm::{bell, swing};
use super::{Act, Life, Move, PURR_HOLD, Posture};

const PURRING: Pose =
    pose!(LOAF, tilt: 8.0, head_y: 132.0, nod: -0.08, eyes: 0.0, lids: 1.0, ear_l: 9.0, ear_r: 9.0);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Knead,
        from: Posture::Loaf,
        to: Posture::Loaf,
        lasts: 5.0,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            rate: 0.35,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, LOAF),
            (
                0.1,
                pose!(LOAF,
                    chest_y: 66.0, chest_f: 30.0, head_y: 142.0, head_f: 52.0, near_fore_f: 62.0,
                    far_fore_f: 70.0, eyes: 0.05, lids: 1.0
                ),
            ),
            (
                0.9,
                pose!(LOAF,
                    chest_y: 66.0, chest_f: 30.0, head_y: 142.0, head_f: 52.0, near_fore_f: 62.0,
                    far_fore_f: 70.0, eyes: 0.05, lids: 1.0
                ),
            ),
            (1.0, LOAF),
        ],
        rhythm: Some(knead),
        ..Move::PLAIN
    },
    Move {
        act: Act::Purr,
        from: Posture::Loaf,
        to: Posture::Loaf,
        lasts: 4.0,
        hold: Some(PURR_HOLD),
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            rate: 0.4,
            breath: 1.5,
            head: 0.0,
            hand: true,
            ..Life::PLAIN
        },
        keys: &[(0.0, LOAF), (0.14, PURRING), (0.88, PURRING), (1.0, LOAF)],
        rhythm: Some(purr),
        ..Move::PLAIN
    },
    Move {
        act: Act::Dream,
        from: Posture::Curl,
        to: Posture::Curl,
        lasts: 4.6,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            breath: 2.0,
            rate: 0.24,
            tail: 0.5,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[(0.0, CURL), (1.0, CURL)],
        rhythm: Some(dream),
        ..Move::PLAIN
    },
    Move {
        act: Act::Shift,
        from: Posture::Curl,
        to: Posture::Curl,
        lasts: 3.4,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            breath: 2.0,
            rate: 0.17,
            tail: 0.3,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CURL),
            (
                0.28,
                pose!(CURL,
                    head_y: 98.0, tilt: 6.0, mid_y: 68.0, ear_l: 4.0, ear_r: 4.0, eyes: 0.16,
                    tail_wrap: 90.0
                ),
            ),
            (
                0.55,
                pose!(CURL,
                    head_y: 92.0, head_f: 46.0, tilt: -6.0, mid_y: 70.0, hip_f: -32.0, eyes: 0.0
                ),
            ),
            (1.0, CURL),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SideBat,
        from: Posture::Side,
        to: Posture::Side,
        lasts: 3.4,
        life: Life {
            gaze: 0.2,
            head: 0.2,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIDE),
            (
                0.14,
                pose!(SIDE,
                    eyes: 1.0, pupils: 1.15, head_y: 92.0, tilt: 6.0, near_fore_f: 116.0,
                    near_fore_y: 34.0
                ),
            ),
            (
                0.3,
                pose!(SIDE,
                    eyes: 1.0, pupils: 1.18, head_y: 98.0, head_f: 76.0, tilt: 2.0,
                    near_fore_f: 158.0, near_fore_y: 46.0, near_fore_a: 18.0
                ),
            ),
            (
                0.4,
                pose!(SIDE,
                    eyes: 1.0, pupils: 1.18, head_y: 90.0, near_fore_f: 124.0, near_fore_y: 16.0
                ),
            ),
            (
                0.52,
                pose!(SIDE,
                    eyes: 1.0, pupils: 1.18, head_y: 98.0, head_f: 75.0, near_fore_f: 162.0,
                    near_fore_y: 44.0, near_fore_a: 18.0
                ),
            ),
            (
                0.62,
                pose!(SIDE,
                    eyes: 1.0, pupils: 1.1, head_y: 90.0, near_fore_f: 122.0, near_fore_y: 15.0
                ),
            ),
            (0.8, pose!(SIDE, eyes: 0.7)),
            (1.0, SIDE),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SideStretch,
        from: Posture::Side,
        to: Posture::Side,
        lasts: 3.0,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIDE),
            (
                0.32,
                pose!(SIDE,
                    eyes: 0.0, lids: 1.0, near_fore_f: 132.0, far_fore_f: 146.0, near_hind_f: -138.0,
                    far_hind_f: -152.0, head_f: 90.0, nod: -0.2, hip_f: -60.0, chest_f: 46.0,
                    ear_l: 14.0, ear_r: 14.0, mid_r: 42.0
                ),
            ),
            (
                0.6,
                pose!(SIDE,
                    eyes: 0.0, lids: 1.0, near_fore_f: 134.0, far_fore_f: 148.0, near_hind_f: -140.0,
                    far_hind_f: -154.0, head_f: 91.0, nod: -0.22, hip_f: -61.0, chest_f: 47.0,
                    ear_l: 14.0, ear_r: 14.0, mid_r: 42.0
                ),
            ),
            (1.0, SIDE),
        ],
        rhythm: Some(side_stretch),
        ..Move::PLAIN
    },
    Move {
        act: Act::Wake,
        from: Posture::Curl,
        to: Posture::Sit,
        lasts: 4.6,
        life: Life {
            gaze: 0.1,
            blink: 0.0,
            head: 0.1,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CURL),
            (
                0.12,
                pose!(CURL, eyes: 0.2, head_y: 92.0, tilt: 8.0, ear_l: 0.0, ear_r: 0.0),
            ),
            (
                0.3,
                pose!(LOAF,
                    head_y: 138.0, eyes: 0.3, heading: 0.5, tail_side: 40.0, tail_wrap: 70.0,
                    tail_length: 1.2, tail_bend: 8.0, tail_curl: 40.0
                ),
            ),
            (
                0.42,
                pose!(LOAF,
                    head_y: 146.0, nod: -0.32, eyes: 0.0, mouth: 1.6, tongue: 0.25, ear_l: 20.0,
                    ear_r: 20.0
                ),
            ),
            (
                0.54,
                pose!(LOAF,
                    head_y: 140.0, nod: -0.2, eyes: 0.0, mouth: 0.5, ear_l: 10.0, ear_r: 10.0
                ),
            ),
            (
                0.7,
                pose!(SIT,
                    chest_f: 10.0, chest_y: 104.0, head_f: 34.0, head_y: 188.0, near_fore_f: 34.0,
                    far_fore_f: 44.0, eyes: 0.4
                ),
            ),
            (0.86, pose!(SIT, chest_y: 128.0, head_y: 213.0, eyes: 0.7)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
];

fn knead(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.09 * d, 0.92 * d, 0.35);
    let w = swing(t, 1.15, 0.0);
    p.near_fore_y += a * 19.0 * w.max(0.0);
    p.far_fore_y += a * 19.0 * (-w).max(0.0);
    p.near_fore_f += a * 5.0 * w;
    p.far_fore_f -= a * 5.0 * w;
    p.chest_y += a * 3.0 * w.abs();
    p.tilt += a * 4.0 * w;
    p.head_s += a * 5.0 * w;
    p.head_y += a * 2.5 * swing(t, 2.3, 0.1);
    p.hip_f += a * 1.5 * w;
}

fn purr(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.92 * d, 0.3);
    p.tilt += a * 7.0 * swing(t, 0.55, 0.0);
    p.head_f += a * 5.0 * swing(t, 0.55, 0.1) + a * 0.5 * swing(t, 22.0, 0.0);
    p.tail_curl += a * 26.0 * swing(t, 0.55, 0.3);
}

fn dream(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.12 * d, 0.55 * d, 0.3);
    let b = bell(t, 0.62 * d, 0.9 * d, 0.25);
    p.near_fore_f += (a * 4.0 + b * 3.0) * swing(t, 5.2, 0.0);
    p.near_fore_y += (a * 4.0 + b * 3.0) * swing(t, 5.2, 0.2).max(0.0);
    p.near_hind_f += a * 3.0 * swing(t, 4.6, 0.0);
    p.ear_l += (a + b) * 7.0 * swing(t, 3.1, 0.0).max(0.0);
    p.ear_r += b * 9.0 * swing(t, 3.7, 0.0).max(0.0);
    p.tilt += a * 1.2 * swing(t, 2.6, 0.0);
    p.tail_wrap += a * 12.0 * swing(t, 1.4, 0.0);
    p.mouth += b * 0.16 * swing(t, 2.2, 0.0).max(0.0);
}

fn side_stretch(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.28 * d, 0.62 * d, 0.2);
    p.near_fore_f += a * 1.4 * swing(t, 8.0, 0.0);
    p.near_hind_f += a * 1.4 * swing(t, 8.0, 0.3);
}
