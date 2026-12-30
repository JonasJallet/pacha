use super::super::pose::{Pose, SIT, pose};
use super::rhythm::{bell, swing};
use super::{Act, Life, Move, Posture};

const PAW_UP: Pose = pose!(SIT,
    heading: 0.42, chest_y: 122.0, chest_f: -2.0, head_f: 20.0, head_y: 196.0, turn: -0.12,
    nod: 0.24, tilt: -5.0, near_fore_f: 14.0, near_fore_y: 146.0, near_fore_s: 34.0,
    near_fore_a: 78.0, elbow: 1.0, eyes: 0.0, lids: 1.0, tongue: 0.2
);

const WIPING: Pose = pose!(PAW_UP,
    head_f: 20.0, head_y: 180.0, turn: -0.04, nod: 0.34, tilt: -14.0, near_fore_f: 16.0,
    near_fore_y: 156.0, near_fore_s: 28.0, near_fore_a: 54.0, tongue: 0.0
);

const LEG_UP: Pose = pose!(SIT,
    heading: 0.52, hip_f: -36.0, hip_y: 52.0, hip_r: 52.0, mid_f: -27.0, mid_y: 78.0,
    chest_f: -4.0, chest_y: 98.0, chest_r: 42.0, head_f: 14.0, head_y: 158.0, head_s: 4.0,
    tilt: -22.0, turn: 0.16, nod: 0.1, near_hind_f: -46.0, near_hind_y: 124.0, near_hind_s: 36.0,
    near_hind_a: -70.0, near_fore_f: 30.0, near_fore_s: 8.0, far_fore_f: 40.0, eyes: 0.0,
    lids: 1.0, ear_l: 2.0, ear_r: 14.0, haunch: 34.0
);

const REACHING: Pose = pose!(SIT,
    chest_y: 134.0, chest_f: 6.0, mid_y: 94.0, head_y: 218.0, head_f: 24.0, nod: -0.3,
    look_y: -7.0, look_x: -4.0, pupils: 1.18, ear_l: -5.0, ear_r: -5.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Groom,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 5.8,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.3,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (0.1, PAW_UP),
            (0.44, PAW_UP),
            (0.53, WIPING),
            (0.84, WIPING),
            (
                0.93,
                pose!(SIT,
                    near_fore_f: 24.0, near_fore_y: 34.0, near_fore_s: 18.0, head_y: 203.0, eyes: 0.7
                ),
            ),
            (1.0, SIT),
        ],
        rhythm: Some(groom),
        ..Move::PLAIN
    },
    Move {
        act: Act::Chest,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 3.8,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.14,
                pose!(SIT,
                    head_y: 172.0, head_f: 25.0, nod: 0.56, tilt: 5.0, eyes: 0.0, lids: 1.0,
                    chest_y: 126.0, ear_l: 8.0, ear_r: 8.0, tongue: 0.2
                ),
            ),
            (
                0.84,
                pose!(SIT,
                    head_y: 172.0, head_f: 25.0, nod: 0.56, tilt: 5.0, eyes: 0.0, lids: 1.0,
                    chest_y: 126.0, ear_l: 8.0, ear_r: 8.0, tongue: 0.2
                ),
            ),
            (1.0, SIT),
        ],
        rhythm: Some(chest),
        ..Move::PLAIN
    },
    Move {
        act: Act::Scratch,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 3.2,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.09,
                pose!(LEG_UP,
                    near_hind_f: -8.0, near_hind_y: 58.0, near_hind_a: -34.0, near_hind_s: 34.0,
                    head_y: 184.0, chest_y: 110.0, tilt: -9.0, eyes: 0.4
                ),
            ),
            (0.19, LEG_UP),
            (0.78, LEG_UP),
            (
                0.89,
                pose!(LEG_UP,
                    near_hind_f: -4.0, near_hind_y: 48.0, near_hind_a: -26.0, near_hind_s: 32.0,
                    head_y: 187.0, chest_y: 113.0, tilt: -8.0
                ),
            ),
            (1.0, SIT),
        ],
        rhythm: Some(scratch),
        ..Move::PLAIN
    },
    Move {
        act: Act::Yawn,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 2.6,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.16,
                pose!(SIT, head_y: 210.0, nod: -0.05, eyes: 0.5, mouth: 0.1),
            ),
            (
                0.42,
                pose!(SIT,
                    head_y: 217.0, nod: -0.34, tilt: -3.0, eyes: 0.0, lids: -1.0, mouth: 1.7,
                    tongue: 0.25, ear_l: 20.0, ear_r: 20.0, chest_y: 129.0, skull: 1.05
                ),
            ),
            (
                0.62,
                pose!(SIT,
                    head_y: 216.0, nod: -0.3, tilt: 2.0, eyes: 0.0, lids: -1.0, mouth: 1.75,
                    tongue: 0.3, ear_l: 22.0, ear_r: 22.0, chest_y: 129.0, skull: 1.05
                ),
            ),
            (
                0.8,
                pose!(SIT, head_y: 203.0, eyes: 0.1, mouth: 0.12, nod: 0.06),
            ),
            (0.9, pose!(SIT, head_y: 206.0, eyes: 0.55, tongue: 0.25)),
            (1.0, SIT),
        ],
        rhythm: Some(yawn),
        ..Move::PLAIN
    },
    Move {
        act: Act::Look,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 4.8,
        life: Life {
            gaze: 0.25,
            head: 0.25,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.13,
                pose!(SIT, turn: 0.78, look_x: -5.0, tilt: 3.0, head_f: 27.0, chest_f: 1.0),
            ),
            (
                0.34,
                pose!(SIT, turn: 0.84, look_x: -6.0, tilt: 4.0, head_f: 28.0, chest_f: 1.0),
            ),
            (
                0.5,
                pose!(SIT,
                    turn: -0.6, look_x: 5.0, tilt: -2.0, head_f: 8.0, head_y: 209.0, chest_f: -7.0,
                    mid_f: -24.0
                ),
            ),
            (
                0.72,
                pose!(SIT,
                    turn: -0.8, look_x: 6.0, look_y: -3.0, tilt: -4.0, head_f: 4.0, head_y: 210.0,
                    chest_f: -9.0, mid_f: -25.0
                ),
            ),
            (
                0.87,
                pose!(SIT, turn: 0.2, look_y: -4.0, nod: -0.12, head_y: 209.0),
            ),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Tilt,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 2.6,
        life: Life {
            gaze: 0.3,
            head: 0.3,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.18,
                pose!(SIT,
                    tilt: 15.0, head_f: 24.0, head_y: 203.0, pupils: 1.1, ear_l: -6.0, ear_r: 8.0
                ),
            ),
            (
                0.48,
                pose!(SIT,
                    tilt: 16.0, head_f: 24.0, head_y: 203.0, pupils: 1.1, ear_l: -6.0, ear_r: 8.0
                ),
            ),
            (
                0.64,
                pose!(SIT,
                    tilt: -12.0, head_f: 12.0, head_y: 205.0, pupils: 1.1, ear_l: 7.0, ear_r: -5.0
                ),
            ),
            (
                0.86,
                pose!(SIT, tilt: -12.0, head_f: 12.0, head_y: 205.0, pupils: 1.1),
            ),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Fly,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 4.2,
        life: Life {
            gaze: 0.0,
            blink: 0.3,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.1,
                pose!(SIT, turn: 0.5, look_x: -7.0, look_y: -6.0, nod: -0.18, pupils: 1.15),
            ),
            (
                0.32,
                pose!(SIT,
                    turn: -0.3, look_x: 6.0, look_y: -7.0, nod: -0.24, pupils: 1.18, head_y: 211.0
                ),
            ),
            (0.46, pose!(REACHING, near_fore_f: 34.0, near_fore_y: 80.0)),
            (
                0.53,
                pose!(REACHING,
                    near_fore_f: 90.0, near_fore_y: 212.0, near_fore_s: 12.0, near_fore_a: 70.0,
                    head_f: -4.0, tilt: -9.0
                ),
            ),
            (
                0.6,
                pose!(REACHING,
                    near_fore_f: 84.0, near_fore_y: 146.0, near_fore_s: 14.0, head_f: -2.0, tilt: -7.0
                ),
            ),
            (
                0.66,
                pose!(REACHING,
                    near_fore_f: 94.0, near_fore_y: 204.0, near_fore_s: 12.0, near_fore_a: 70.0,
                    far_fore_f: 34.0, head_f: -4.0, tilt: -9.0
                ),
            ),
            (
                0.78,
                pose!(SIT,
                    near_fore_f: 34.0, near_fore_y: 40.0, turn: 0.4, look_y: -4.0, pupils: 1.1
                ),
            ),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::TailWatch,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 4.8,
        life: Life {
            gaze: 0.0,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.16,
                pose!(SIT,
                    turn: -0.88, nod: 0.26, look_x: 5.0, look_y: 4.0, head_f: -6.0, head_y: 200.0,
                    tilt: -5.0, chest_f: -13.0, mid_f: -28.0, chest_y: 122.0, tail_root: 6.0
                ),
            ),
            (
                0.72,
                pose!(SIT,
                    turn: -0.92, nod: 0.28, look_x: 5.0, look_y: 4.0, head_f: -8.0, head_y: 199.0,
                    tilt: -7.0, chest_f: -14.0, mid_f: -28.0, chest_y: 122.0, tail_root: 6.0,
                    pupils: 1.1
                ),
            ),
            (1.0, SIT),
        ],
        rhythm: Some(tail_watch),
        ..Move::PLAIN
    },
    Move {
        act: Act::Listen,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 3.0,
        life: Life {
            gaze: 0.15,
            head: 0.15,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (
                0.12,
                pose!(SIT, ear_r: 17.0, turn: -0.12, head_y: 211.0, chest_y: 127.0, pupils: 1.1),
            ),
            (
                0.3,
                pose!(SIT,
                    ear_r: -3.0, ear_l: 16.0, turn: 0.3, head_y: 213.0, chest_y: 128.0, pupils: 1.12
                ),
            ),
            (
                0.42,
                pose!(SIT,
                    ear_r: 14.0, ear_l: -5.0, turn: -0.38, head_y: 213.0, chest_y: 128.0,
                    pupils: 1.12, look_x: 5.0
                ),
            ),
            (
                0.78,
                pose!(SIT,
                    ear_r: -5.0, ear_l: -5.0, turn: -0.42, head_y: 213.0, chest_y: 128.0,
                    pupils: 1.12, look_x: 6.0
                ),
            ),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::Nod,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 1.2,
        life: Life {
            gaze: 0.3,
            head: 0.3,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, SIT),
            (0.2, pose!(SIT, head_y: 199.0, nod: 0.2)),
            (0.4, pose!(SIT, head_y: 210.0, nod: -0.03)),
            (0.6, pose!(SIT, head_y: 201.0, nod: 0.15)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
];

fn groom(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.46 * d, 0.25);
    let b = bell(t, 0.53 * d, 0.85 * d, 0.25);
    let l = swing(t, 2.1, 0.0);
    p.head_y += a * 4.0 * l;
    p.nod += a * -0.05 * l;
    p.tongue += a * (0.45 + 0.55 * swing(t, 2.1, 0.2));
    p.near_fore_y += a * 2.5 * swing(t, 2.1, 0.3);
    p.near_fore_a += a * 8.0 * l;
    let w = swing(t, 1.35, 0.0);
    let v = swing(t, 1.35, 0.25);
    p.near_fore_y += b * 9.0 * w;
    p.near_fore_f -= b * 5.0 * v;
    p.near_fore_a += b * 10.0 * w;
    p.tilt += b * -5.0 * w;
    p.head_y += b * -6.0 * w;
    p.nod += b * 0.06 * w;
    p.turn -= b * 0.05 * w;
    p.ear_r += b * (8.0 + 8.0 * swing(t, 1.35, 0.06));
}

fn chest(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.12 * d, 0.86 * d, 0.3);
    let l = swing(t, 1.7, 0.0);
    p.head_y += a * 7.0 * l;
    p.nod += a * -0.1 * l;
    p.tongue += a * (0.4 + 0.6 * swing(t, 1.7, 0.25));
    p.tilt += a * 3.0 * swing(t, 0.42, 0.0);
}

fn scratch(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.19 * d, 0.79 * d, 0.2);
    let w = swing(t, 6.2, 0.0);
    p.near_hind_y += a * 8.0 * w;
    p.near_hind_f += a * 5.0 * swing(t, 6.2, 0.25);
    p.near_hind_a += a * 10.0 * w;
    p.tilt += a * 2.0 * w;
    p.head_f += a * 1.4 * w;
    p.ear_r += a * (8.0 + 8.0 * w);
    p.hip_f += a * 0.7 * w;
}

fn yawn(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.36 * d, 0.66 * d, 0.2);
    p.tilt += a * 1.2 * swing(t, 7.0, 0.0);
}

fn tail_watch(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.85 * d, 0.4);
    let flick = swing(t, 0.95, 0.0).max(0.0);
    p.tail_curl += a * (70.0 * swing(t, 0.95, 0.0));
    p.tail_bend += a * 26.0 * swing(t, 0.95, 0.12);
    p.tail_root += a * 16.0 * flick;
    p.look_x += a * 2.0 * swing(t, 0.95, 0.1);
    p.tilt += a * 3.0 * swing(t, 0.95, 0.18);
}
