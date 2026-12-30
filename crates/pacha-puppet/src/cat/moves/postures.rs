use super::super::pose::{Pose, SIT, pose};
use super::rhythm::swing;
use super::{Act, Life, Move, Posture, Repeats};

pub(super) const STAND: Pose = pose!(SIT,
    heading: 0.3, hip_f: -58.0, hip_y: 100.0, hip_r: 45.0, mid_f: -16.0, mid_y: 98.0, mid_r: 44.0,
    chest_f: 24.0, chest_y: 102.0, chest_r: 43.0, head_f: 56.0, head_y: 174.0, near_fore_f: 28.0,
    far_fore_f: 42.0, near_hind_f: -60.0, far_hind_f: -46.0, near_hind_a: 64.0, far_hind_a: 64.0,
    near_hind_s: 17.0, far_hind_s: -17.0, haunch: 28.0, tail_f: -34.0, tail_y: 16.0,
    tail_root: 28.0, tail_bend: 70.0, tail_curl: -72.0
);

pub(super) const LOAF: Pose = pose!(SIT,
    heading: 0.34, hip_f: -46.0, hip_y: 47.0, hip_r: 47.0, mid_f: -8.0, mid_y: 58.0, mid_r: 54.0,
    chest_f: 28.0, chest_y: 50.0, chest_r: 45.0, head_f: 44.0, head_y: 128.0, near_fore_f: 44.0,
    near_fore_s: 17.0, far_fore_f: 54.0, far_fore_s: -14.0, near_hind_f: -22.0, near_hind_s: 34.0,
    far_hind_f: -16.0, far_hind_s: -30.0, haunch: 37.0, tail_f: -36.0, tail_y: -28.0,
    tail_root: -2.0, tail_bend: 30.0, tail_curl: 120.0, tail_side: 8.0, tail_wrap: 26.0
);

pub(super) const DOZE: Pose = pose!(LOAF,
    head_y: 93.0, head_f: 53.0, tilt: 3.0, eyes: 0.0, chest_y: 46.0, ear_l: 9.0, ear_r: 9.0,
    near_fore_f: 58.0, far_fore_f: 68.0, nod: 0.1
);

pub(super) const CURL: Pose = pose!(SIT,
    heading: 0.4, hip_f: -62.0, hip_y: 52.0, hip_r: 52.0, mid_f: -14.0, mid_y: 68.0, mid_r: 61.0,
    chest_f: 30.0, chest_y: 48.0, chest_r: 46.0, head_f: 48.0, head_y: 80.0, head_s: 20.0,
    tilt: 15.0, turn: -0.06, nod: 0.14, eyes: 0.0, lids: -1.0, ear_l: 13.0, ear_r: 10.0,
    near_fore_f: 64.0, near_fore_y: 14.0, near_fore_s: 26.0, far_fore_f: 74.0, far_fore_s: 0.0,
    near_hind_f: -20.0, near_hind_s: 40.0, far_hind_f: -30.0, far_hind_s: -30.0, haunch: 42.0,
    tail_f: -30.0, tail_y: -36.0, tail_root: 0.0, tail_bend: 0.0, tail_curl: 0.0, tail_side: 34.0,
    tail_wrap: 150.0, tail_length: 1.62, tail_sway: 0.25
);

pub(super) const SIDE: Pose = pose!(SIT,
    heading: 0.3, hip_f: -52.0, hip_y: 43.0, hip_r: 43.0, mid_f: -6.0, mid_y: 47.0, mid_r: 45.0,
    chest_f: 38.0, chest_y: 45.0, chest_r: 42.0, head_f: 82.0, head_y: 83.0, head_s: 10.0,
    tilt: 10.0, turn: 0.0, eyes: 0.0, lids: 1.0, ear_l: 7.0, ear_r: 7.0, near_fore_f: 104.0,
    near_fore_y: 14.0, near_fore_s: 26.0, far_fore_f: 124.0, far_fore_s: 0.0, near_hind_f: -112.0,
    near_hind_y: 14.0, near_hind_s: 26.0, near_hind_a: 168.0, far_hind_f: -128.0, far_hind_s: 0.0,
    far_hind_a: 168.0, haunch: 31.0, tail_f: -34.0, tail_y: -24.0, tail_root: 4.0,
    tail_bend: -6.0, tail_curl: 58.0, tail_side: 0.0, tail_wrap: -20.0
);

pub(super) const BELLY: Pose = pose!(SIDE,
    belly: 1.0, hip_f: -66.0, hip_y: 47.0, hip_r: 46.0, mid_f: -20.0, mid_y: 50.0, mid_r: 49.0,
    chest_f: 26.0, chest_y: 46.0, chest_r: 43.0, head_f: 98.0, head_y: 86.0, tilt: 38.0,
    nod: -0.06, eyes: 1.0, pupils: 1.12, near_fore_f: 6.0, near_fore_y: 122.0, near_fore_s: 20.0,
    near_fore_a: 60.0, far_fore_f: 26.0, far_fore_y: 126.0, far_fore_s: -10.0, far_fore_a: 60.0,
    near_hind_f: -50.0, near_hind_y: 112.0, near_hind_s: 20.0, near_hind_a: 285.0,
    far_hind_f: -72.0, far_hind_y: 108.0, far_hind_s: -16.0, far_hind_a: 285.0, tail_f: -36.0,
    tail_y: -30.0
);

pub(super) const CROUCH: Pose = pose!(SIT,
    heading: 0.28, hip_f: -56.0, hip_y: 74.0, hip_r: 45.0, mid_f: -16.0, mid_y: 66.0, mid_r: 43.0,
    chest_f: 24.0, chest_y: 57.0, chest_r: 42.0, head_f: 62.0, head_y: 104.0, pupils: 1.16,
    near_fore_f: 40.0, far_fore_f: 52.0, near_hind_f: -44.0, near_hind_s: 20.0, near_hind_a: 24.0,
    far_hind_f: -32.0, far_hind_s: -20.0, far_hind_a: 24.0, haunch: 32.0, tail_f: -34.0,
    tail_y: 4.0, tail_root: 2.0, tail_bend: 6.0, tail_curl: 26.0, ear_l: -4.0, ear_r: -4.0
);

pub(super) const HELD: Pose = pose!(SIT,
    heading: 1.2, hip_f: -14.0, hip_y: 74.0, hip_r: 46.0, mid_f: -8.0, mid_y: 112.0, mid_r: 42.0,
    chest_f: -2.0, chest_y: 150.0, chest_r: 38.0, head_f: 6.0, head_y: 224.0, turn: 0.0,
    pupils: 1.1, near_fore_f: 30.0, near_fore_y: 98.0, near_fore_s: 22.0, far_fore_f: 30.0,
    far_fore_y: 98.0, far_fore_s: -22.0, near_hind_f: 22.0, near_hind_y: 16.0, near_hind_s: 26.0,
    near_hind_a: 50.0, far_hind_f: 22.0, far_hind_y: 16.0, far_hind_s: -26.0, far_hind_a: 50.0,
    haunch: 28.0, tail_f: -10.0, tail_y: -34.0, tail_root: -72.0, tail_bend: 30.0,
    tail_curl: 40.0, tail_side: 70.0, ear_l: 5.0, ear_r: 5.0
);

pub(super) static SITTING: Move = Move {
    act: Act::Sit,
    from: Posture::Sit,
    to: Posture::Sit,
    lasts: 4.0,
    repeats: Repeats::Still,
    keys: &[(0.0, SIT)],
    ..Move::PLAIN
};

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Stand,
        from: Posture::Stand,
        to: Posture::Stand,
        lasts: 4.0,
        repeats: Repeats::Still,
        keys: &[(0.0, STAND)],
        ..Move::PLAIN
    },
    Move {
        act: Act::Loaf,
        from: Posture::Loaf,
        to: Posture::Loaf,
        lasts: 4.0,
        repeats: Repeats::Still,
        keys: &[(0.0, LOAF)],
        ..Move::PLAIN
    },
    Move {
        act: Act::Doze,
        from: Posture::Doze,
        to: Posture::Doze,
        lasts: 4.0,
        repeats: Repeats::Still,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            breath: 1.7,
            rate: 0.19,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[(0.0, DOZE)],
        ..Move::PLAIN
    },
    Move {
        act: Act::Curl,
        from: Posture::Curl,
        to: Posture::Curl,
        lasts: 4.0,
        repeats: Repeats::Still,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            breath: 2.0,
            rate: 0.17,
            tail: 0.35,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[(0.0, CURL)],
        ..Move::PLAIN
    },
    Move {
        act: Act::Side,
        from: Posture::Side,
        to: Posture::Side,
        lasts: 4.0,
        repeats: Repeats::Still,
        life: Life {
            gaze: 0.2,
            blink: 0.0,
            breath: 1.6,
            rate: 0.22,
            head: 0.2,
            ..Life::PLAIN
        },
        keys: &[(0.0, SIDE)],
        rhythm: Some(side),
        ..Move::PLAIN
    },
    Move {
        act: Act::Belly,
        from: Posture::Belly,
        to: Posture::Belly,
        lasts: 4.0,
        repeats: Repeats::Still,
        keys: &[(0.0, BELLY)],
        rhythm: Some(belly),
        ..Move::PLAIN
    },
    Move {
        act: Act::Crouch,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 4.0,
        repeats: Repeats::Still,
        life: Life {
            gaze: 0.6,
            breath: 0.8,
            tail: 1.4,
            head: 0.6,
            ..Life::PLAIN
        },
        keys: &[(0.0, CROUCH)],
        ..Move::PLAIN
    },
    Move {
        act: Act::Held,
        from: Posture::Held,
        to: Posture::Held,
        lasts: 4.0,
        repeats: Repeats::Still,
        life: Life {
            tail: 1.5,
            ..Life::PLAIN
        },
        keys: &[(0.0, HELD)],
        rhythm: Some(held),
        ..Move::PLAIN
    },
];

fn side(p: &mut Pose, t: f64, _d: f64) {
    p.eyes += 0.9 * swing(t, 0.085, 0.0).max(0.0).powf(6.0);
}

fn belly(p: &mut Pose, t: f64, _d: f64) {
    p.near_fore_f += 7.0 * swing(t, 0.8, 0.0);
    p.near_fore_y += 8.0 * swing(t, 0.8, 0.2);
    p.far_fore_f += 7.0 * swing(t, 0.7, 0.4);
    p.far_fore_y += 7.0 * swing(t, 0.7, 0.6);
    p.near_hind_f += 5.0 * swing(t, 0.6, 0.1);
    p.far_hind_f += 5.0 * swing(t, 0.55, 0.5);
    p.tilt += 5.0 * swing(t, 0.35, 0.0);
}

fn held(p: &mut Pose, t: f64, _d: f64) {
    p.pitch += 3.0 * swing(t, 0.8, 0.0);
    p.near_fore_f += 5.0 * swing(t, 0.85, 0.1);
    p.far_fore_f += 5.0 * swing(t, 0.85, 0.22);
    p.near_hind_f += 8.0 * swing(t, 0.8, 0.15);
    p.far_hind_f += 8.0 * swing(t, 0.8, 0.3);
    p.near_hind_y += 4.0 * swing(t, 0.8, 0.4);
    p.far_hind_y += 4.0 * swing(t, 0.8, 0.55);
}
