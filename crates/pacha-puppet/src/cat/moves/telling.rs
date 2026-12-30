use super::super::pose::{Pose, SIT, pose};
use super::rhythm::{STROKE, TAU, bell, hit, hump, stroke, swing};
use super::{Act, Life, Move, PET_HOLD, Posture};

const WAVING: Pose = pose!(SIT,
    heading: 0.46, chest_y: 129.0, chest_f: 2.0, head_y: 212.0, head_f: -2.0, tilt: -10.0,
    turn: 0.1, pupils: 1.08, near_fore_f: 84.0, near_fore_y: 172.0, near_fore_s: 14.0,
    near_fore_a: 74.0, ear_l: -4.0, ear_r: -4.0
);

const TALL: Pose = pose!(SIT,
    heading: 1.28, hip_f: -14.0, hip_y: 56.0, hip_r: 51.0, mid_f: -8.0, mid_y: 106.0, mid_r: 46.0,
    chest_f: -2.0, chest_y: 156.0, chest_r: 39.0, head_f: 6.0, head_y: 240.0, turn: 0.0,
    pupils: 1.06, near_fore_f: 14.0, near_fore_y: 112.0, near_fore_s: 24.0, far_fore_f: 14.0,
    far_fore_y: 112.0, far_fore_s: -24.0, near_hind_f: 14.0, near_hind_s: 36.0, far_hind_f: 14.0,
    far_hind_s: -36.0, haunch: 32.0, tail_side: 80.0, tail_f: -20.0
);

const GLASS: Pose = pose!(TALL,
    glass: 1.0, chest_y: 158.0, head_y: 241.0, near_fore_f: 24.0, near_fore_y: 180.0,
    near_fore_s: 85.0, near_fore_a: 90.0, near_pad: 1.0, far_fore_f: 32.0, far_fore_y: 140.0,
    far_fore_s: -64.0, far_fore_a: 90.0, far_pad: 1.0, near_big: -0.06, pupils: 1.08
);

const HOP_UP: Pose = pose!(SIT,
    lift: 62.0, hip_y: 66.0, near_hind_y: 22.0, far_hind_y: 22.0, near_hind_a: 60.0,
    far_hind_a: 60.0, near_fore_y: 34.0, far_fore_y: 34.0, near_fore_f: 34.0, far_fore_f: 42.0,
    chest_y: 130.0, head_y: 220.0, eyes: 0.0, lids: 1.0, squash: 1.05, ear_l: 10.0, ear_r: 10.0,
    tail_root: 34.0
);

const SAD: Pose = pose!(SIT,
    chest_y: 114.0, chest_f: 2.0, mid_y: 86.0, head_y: 188.0, head_f: 27.0, nod: 0.2, eyes: 0.74,
    slant: 1.0, pupils: 1.1, pout: 1.0, ear_l: 27.0, ear_r: 27.0, look_y: 3.0, tail_root: -8.0,
    tail_bend: 24.0, tail_curl: 90.0, tail_sway: 0.3
);

const SICK: Pose =
    pose!(SAD, eyes: 0.45, slant: 0.7, chest_y: 118.0, head_y: 190.0, tail_length: 0.9);

const PETTED: Pose = pose!(SIT,
    tilt: 3.0, head_f: 18.0, head_y: 210.0, nod: -0.08, eyes: 0.0, lids: 1.0, ear_l: 7.0,
    ear_r: 7.0, chest_y: 126.0, tail_root: 10.0, tail_bend: 46.0, tail_curl: 140.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Wave,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 3.4,
        life: Life {
            gaze: 0.2,
            head: 0.2,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.06,
                pose!(SIT, chest_y: 119.0, head_y: 201.0, near_fore_y: 18.0),
            ),
            (0.18, WAVING),
            (0.82, WAVING),
            (1.0, SIT),
        ],
        rhythm: Some(wave),
        ..Move::PLAIN
    },
    Move {
        act: Act::Knock,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 5.2,
        life: Life {
            gaze: 0.1,
            blink: 0.6,
            head: 0.1,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.05,
                pose!(SIT, chest_y: 114.0, head_y: 196.0, heading: 0.6),
            ),
            (0.17, TALL),
            (0.26, GLASS),
            (0.38, GLASS),
            (
                0.47,
                pose!(GLASS, tilt: 11.0, pupils: 1.15, ear_l: -5.0, ear_r: 6.0),
            ),
            (
                0.55,
                pose!(GLASS, tilt: 11.0, pupils: 1.15, ear_l: -5.0, ear_r: 6.0),
            ),
            (0.6, GLASS),
            (0.69, GLASS),
            (
                0.77,
                pose!(GLASS, tilt: -10.0, pupils: 1.15, ear_l: 5.0, ear_r: -5.0, far_fore_y: 134.0),
            ),
            (
                0.85,
                pose!(GLASS, tilt: -10.0, pupils: 1.15, far_fore_y: 130.0),
            ),
            (
                0.915,
                pose!(TALL,
                    chest_y: 146.0, head_y: 230.0, head_f: 10.0, heading: 0.95, near_fore_y: 84.0,
                    far_fore_y: 84.0, pupils: 1.0
                ),
            ),
            (1.0, SIT),
        ],
        rhythm: Some(knock),
        ..Move::PLAIN
    },
    Move {
        act: Act::Meow,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 1.9,
        life: Life {
            gaze: 0.1,
            blink: 0.3,
            head: 0.1,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (0.12, pose!(SIT, chest_y: 120.0, head_y: 200.0, nod: 0.08)),
            (
                0.34,
                pose!(SIT,
                    chest_y: 130.0, head_y: 217.0, nod: -0.22, mouth: 1.05, ear_l: 6.0, ear_r: 6.0,
                    pupils: 0.96
                ),
            ),
            (
                0.6,
                pose!(SIT,
                    chest_y: 129.0, head_y: 215.0, nod: -0.18, mouth: 0.8, ear_l: 5.0, ear_r: 5.0
                ),
            ),
            (0.78, pose!(SIT, head_y: 208.0, mouth: 0.0)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Joy,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 1.9,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.1,
                pose!(SIT,
                    chest_y: 106.0, head_y: 182.0, mid_y: 80.0, squash: 0.95, eyes: 0.0, lids: 1.0,
                    ear_l: 6.0, ear_r: 6.0
                ),
            ),
            (0.25, HOP_UP),
            (
                0.39,
                pose!(SIT,
                    chest_y: 104.0, head_y: 178.0, mid_y: 78.0, squash: 0.94, eyes: 0.0, lids: 1.0,
                    ear_l: -6.0, ear_r: -6.0
                ),
            ),
            (0.5, pose!(HOP_UP, lift: 40.0)),
            (
                0.62,
                pose!(SIT,
                    chest_y: 108.0, head_y: 184.0, mid_y: 80.0, squash: 0.95, eyes: 0.0, lids: 1.0
                ),
            ),
            (
                0.76,
                pose!(SIT, chest_y: 128.0, head_y: 213.0, eyes: 0.0, lids: 1.0),
            ),
            (0.88, pose!(SIT, eyes: 0.0, lids: 1.0)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Sad,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 4.4,
        life: Life {
            gaze: 0.1,
            tail: 0.3,
            breath: 1.3,
            head: 0.1,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (0.16, SAD),
            (0.36, pose!(SAD, chest_y: 121.0, head_y: 195.0, eyes: 0.2)),
            (0.5, pose!(SAD, chest_y: 111.0, head_y: 183.0, eyes: 0.3)),
            (0.84, SAD),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Sick,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 5.0,
        life: Life {
            gaze: 0.0,
            tail: 0.2,
            breath: 1.4,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[(0.0, SIT), (0.14, SICK), (0.88, SICK), (1.0, SIT)],
        rhythm: Some(sick),
        ..Move::PLAIN
    },
    Move {
        act: Act::Pet,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 6.2,
        hold: Some(PET_HOLD),
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            rate: 0.4,
            breath: 1.3,
            head: 0.0,
            hand: true,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (0.08, PETTED),
            (0.88, PETTED),
            (0.94, pose!(PETTED, eyes: 0.35)),
            (1.0, SIT),
        ],
        rhythm: Some(pet),
        ..Move::PLAIN
    },
];

fn wave(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.17 * d, 0.83 * d, 0.22);
    let w = swing(t, 2.1, 0.0);
    p.near_fore_f += a * 7.0 * w;
    p.near_fore_y += a * 17.0 * swing(t, 2.1, 0.1);
    p.near_fore_a += a * 14.0 * w;
    p.tilt += a * 2.5 * swing(t, 2.1, 0.15);
    p.mouth += 0.7 * bell(t, 0.22 * d, 0.34 * d, 0.1);
}

fn knock(p: &mut Pose, t: f64, _d: f64) {
    let w = hit(t);
    p.near_fore_s += 9.0 * w;
    p.near_fore_y += 14.0 * w;
    p.near_fore_f += 14.0 * w;
    p.near_big += 0.34 * w;
    p.head_y -= 2.5 * w;
    p.tilt += 1.6 * w;
    p.chest_y -= 1.5 * w;
    p.far_pad += 0.1 * w;
}

fn sick(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.9 * d, 0.4);
    let w = swing(t, 0.42, 0.0);
    p.head_f += a * 9.0 * w;
    p.chest_f += a * 4.0 * w;
    p.tilt += a * 7.0 * w;
    p.head_y -= a * 2.0 * w.abs();
}

fn pet(p: &mut Pose, t: f64, _d: f64) {
    let a = bell(t, 0.3, 5.6, 0.3);
    let u = stroke(t);
    let press = hump(u, 0.02, 0.46);
    let push = hump(u, 0.3, 0.98);
    let back = hump(u, 0.5, 1.1);
    let up = hump(u, 0.55, 1.6);
    let rub = hump(u, 1.0, 1.98);
    let w = rub * (TAU * (u - 1.0) * 2.0).sin();
    let n = swing(t, 4.0 / STROKE, 0.0);
    p.head_y += a * (-9.0 * press + 10.0 * push + 2.0 * rub + 2.0 * w);
    p.nod += a * (0.12 * press - 0.2 * push - 0.05 * rub);
    p.head_f += a * (-2.0 * press - 8.0 * push - 7.0 * rub - 4.0 * w);
    p.tilt += a * (2.0 * press + 9.0 * push - 14.0 * rub - 5.0 * w);
    p.turn += a * (0.1 * push - 0.16 * rub);
    p.ear_l += a * (27.0 * press + 3.0 * push + 5.0 * rub);
    p.ear_r += a * (27.0 * press + 3.0 * push + 24.0 * rub);
    p.chest_y += a * (-4.0 * press + 4.0 * push);
    p.chest_f -= a * 3.0 * rub;
    p.mid_y += a * 6.0 * back;
    p.hip_y += a * 2.5 * back;
    p.hip_f += a * 2.0 * back;
    p.tail_root += a * 24.0 * up;
    p.tail_bend += a * 6.0 * up;
    p.tail_curl -= a * 70.0 * up;
    p.tail_bend += a * up * 2.0 * swing(t, 42.0 / STROKE, 0.0);
    p.near_fore_y += a * 10.0 * n.max(0.0).powf(1.5);
    p.far_fore_y += a * 10.0 * (-n).max(0.0).powf(1.5);
    p.sway += a * 1.6 * n;
    p.head_f += a * 0.45 * swing(t, 84.0 / STROKE, 0.0);
}
