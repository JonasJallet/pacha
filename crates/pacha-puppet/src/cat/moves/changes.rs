use super::super::pose::{Pose, SIT, pose};
use super::postures::{BELLY, CROUCH, CURL, DOZE, HELD, LOAF, SIDE, STAND};
use super::{Act, Life, Move, Posture};

const LEANING: Pose = pose!(SIT,
    heading: 0.32, hip_f: -44.0, hip_y: 72.0, hip_r: 49.0, mid_f: -14.0, mid_y: 96.0, mid_r: 46.0,
    chest_f: 16.0, chest_y: 108.0, chest_r: 43.0, head_f: 48.0, head_y: 176.0, nod: 0.1,
    near_hind_f: -18.0, far_hind_f: -8.0, near_hind_a: 26.0, far_hind_a: 26.0, haunch: 32.0,
    tail_f: -38.0, tail_y: -10.0, tail_root: 10.0, tail_bend: 40.0, tail_curl: 40.0
);

const ROLL_1: Pose = pose!(SIDE,
    belly: -0.72, eyes: 0.5, head_f: 88.0, head_y: 86.0, tilt: 15.0, near_fore_f: 52.0,
    near_fore_y: 24.0, near_fore_s: 46.0, near_fore_a: 10.0, far_fore_f: 62.0, far_fore_y: 16.0,
    far_fore_s: 40.0, far_fore_a: 5.0, near_hind_f: -114.0, near_hind_y: 40.0, near_hind_s: 46.0,
    near_hind_a: 190.0, far_hind_f: -120.0, far_hind_y: 20.0, far_hind_s: 38.0, far_hind_a: 182.0,
    hip_f: -56.0, chest_f: 34.0
);

const ROLL_2: Pose = pose!(BELLY,
    belly: 0.0, eyes: 0.9, head_f: 95.0, head_y: 88.0, tilt: 24.0, near_fore_f: 16.0,
    near_fore_y: 74.0, near_fore_s: 58.0, near_fore_a: 30.0, far_fore_f: 26.0, far_fore_y: 44.0,
    far_fore_s: 60.0, far_fore_a: 20.0, near_hind_f: -101.0, near_hind_y: 80.0, near_hind_s: 56.0,
    near_hind_a: 222.0, far_hind_f: -112.0, far_hind_y: 54.0, far_hind_s: 58.0, far_hind_a: 206.0,
    hip_f: -61.0, chest_f: 30.0
);

const ROLL_3: Pose = pose!(BELLY,
    belly: 0.72, head_f: 98.0, head_y: 87.0, tilt: 33.0, near_fore_f: 6.0, near_fore_y: 108.0,
    near_fore_s: 42.0, near_fore_a: 50.0, far_fore_f: 22.0, far_fore_y: 96.0, far_fore_s: 34.0,
    far_fore_a: 45.0, near_hind_f: -74.0, near_hind_y: 104.0, near_hind_s: 40.0,
    near_hind_a: 260.0, far_hind_f: -94.0, far_hind_y: 90.0, far_hind_s: 30.0, far_hind_a: 242.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::SitToStand,
        from: Posture::Sit,
        to: Posture::Stand,
        lasts: 0.72,
        keys: &[(0.0, SIT), (0.45, LEANING), (1.0, STAND)],
        ..Move::PLAIN
    },
    Move {
        act: Act::StandToSit,
        from: Posture::Stand,
        to: Posture::Sit,
        lasts: 0.78,
        keys: &[
            (0.0, STAND),
            (
                0.5,
                pose!(LEANING,
                    hip_y: 64.0, near_hind_f: -14.0, far_hind_f: -4.0, head_f: 34.0, head_y: 186.0
                ),
            ),
            (0.8, pose!(SIT, hip_y: 53.0, chest_y: 121.0, head_y: 202.0)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SitToLoaf,
        from: Posture::Sit,
        to: Posture::Loaf,
        lasts: 1.05,
        keys: &[
            (0.0, SIT),
            (
                0.3,
                pose!(SIT,
                    chest_f: 8.0, chest_y: 108.0, head_f: 32.0, head_y: 188.0, near_fore_f: 34.0,
                    far_fore_f: 44.0
                ),
            ),
            (
                0.7,
                pose!(LOAF, head_y: 120.0, chest_y: 46.0, mid_y: 54.0, eyes: 0.5),
            ),
            (1.0, LOAF),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::LoafToSit,
        from: Posture::Loaf,
        to: Posture::Sit,
        lasts: 0.9,
        keys: &[
            (0.0, LOAF),
            (
                0.42,
                pose!(SIT,
                    chest_f: 12.0, chest_y: 96.0, head_f: 36.0, head_y: 180.0, near_fore_f: 32.0,
                    far_fore_f: 42.0, hip_y: 52.0
                ),
            ),
            (0.8, pose!(SIT, chest_y: 127.0, head_y: 212.0)),
            (1.0, SIT),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::LoafToStand,
        from: Posture::Loaf,
        to: Posture::Stand,
        lasts: 0.85,
        keys: &[
            (0.0, LOAF),
            (
                0.45,
                pose!(STAND,
                    hip_y: 92.0, chest_y: 66.0, chest_f: 28.0, head_y: 142.0, head_f: 62.0,
                    mid_y: 78.0, near_fore_f: 46.0, far_fore_f: 58.0, tail_root: 40.0
                ),
            ),
            (1.0, STAND),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::StandToLoaf,
        from: Posture::Stand,
        to: Posture::Loaf,
        lasts: 1.1,
        keys: &[
            (0.0, STAND),
            (
                0.4,
                pose!(STAND,
                    hip_y: 88.0, chest_y: 60.0, chest_f: 30.0, head_y: 138.0, head_f: 60.0,
                    mid_y: 74.0, near_fore_f: 46.0, far_fore_f: 56.0
                ),
            ),
            (0.78, pose!(LOAF, mid_y: 53.0, hip_y: 43.0, head_y: 121.0)),
            (1.0, LOAF),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::LoafToDoze,
        from: Posture::Loaf,
        to: Posture::Doze,
        lasts: 3.4,
        life: Life {
            gaze: 0.2,
            blink: 0.0,
            breath: 1.4,
            rate: 0.2,
            head: 0.2,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, LOAF),
            (0.14, pose!(LOAF, eyes: 0.35, head_y: 122.0)),
            (0.24, pose!(LOAF, eyes: 0.6, head_y: 126.0)),
            (0.42, pose!(LOAF, eyes: 0.12, head_y: 109.0, head_f: 48.0)),
            (0.52, pose!(LOAF, eyes: 0.1, head_y: 104.0, head_f: 49.0)),
            (
                0.58,
                pose!(LOAF, eyes: 0.7, head_y: 123.0, ear_l: -4.0, ear_r: -4.0),
            ),
            (0.72, pose!(LOAF, eyes: 0.2, head_y: 112.0)),
            (1.0, DOZE),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::DozeToLoaf,
        from: Posture::Doze,
        to: Posture::Loaf,
        lasts: 0.8,
        keys: &[
            (0.0, DOZE),
            (
                0.5,
                pose!(LOAF, eyes: 0.4, head_y: 122.0, ear_l: -6.0, ear_r: -6.0),
            ),
            (1.0, LOAF),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::DozeToCurl,
        from: Posture::Doze,
        to: Posture::Curl,
        lasts: 1.5,
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            breath: 1.7,
            rate: 0.19,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, DOZE),
            (
                0.4,
                pose!(LOAF,
                    eyes: 0.0, head_y: 104.0, head_f: 58.0, head_s: 8.0, tilt: 8.0, tail_side: 40.0,
                    tail_wrap: 60.0, tail_length: 1.2, tail_bend: 8.0, tail_curl: 40.0, heading: 0.5
                ),
            ),
            (1.0, CURL),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::CurlToLoaf,
        from: Posture::Curl,
        to: Posture::Loaf,
        lasts: 1.3,
        keys: &[
            (0.0, CURL),
            (
                0.35,
                pose!(LOAF,
                    eyes: 0.25, head_y: 112.0, tilt: 5.0, tail_side: 40.0, tail_wrap: 70.0,
                    tail_length: 1.2, tail_bend: 8.0, tail_curl: 40.0, heading: 0.5
                ),
            ),
            (0.7, pose!(LOAF, eyes: 0.8, head_y: 134.0)),
            (1.0, LOAF),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::LoafToSide,
        from: Posture::Loaf,
        to: Posture::Side,
        lasts: 1.15,
        keys: &[
            (0.0, LOAF),
            (
                0.4,
                pose!(LOAF,
                    head_y: 112.0, head_f: 60.0, chest_f: 32.0, tilt: 5.0, near_fore_f: 72.0,
                    far_fore_f: 88.0, near_hind_f: -50.0, near_hind_a: 60.0, far_hind_a: 60.0,
                    far_hind_f: -58.0
                ),
            ),
            (0.8, pose!(SIDE, hip_y: 40.0, mid_y: 42.0, head_y: 78.0)),
            (1.0, SIDE),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SideToLoaf,
        from: Posture::Side,
        to: Posture::Loaf,
        lasts: 1.05,
        keys: &[
            (0.0, SIDE),
            (
                0.5,
                pose!(LOAF,
                    head_y: 118.0, head_f: 58.0, near_fore_f: 64.0, far_fore_f: 76.0,
                    near_hind_f: -46.0, near_hind_a: 40.0, far_hind_a: 40.0, far_hind_f: -48.0
                ),
            ),
            (1.0, LOAF),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SideToBelly,
        from: Posture::Side,
        to: Posture::Belly,
        lasts: 1.35,
        keys: &[
            (0.0, SIDE),
            (0.26, ROLL_1),
            (0.5, ROLL_2),
            (0.74, ROLL_3),
            (1.0, BELLY),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::BellyToSide,
        from: Posture::Belly,
        to: Posture::Side,
        lasts: 1.25,
        keys: &[
            (0.0, BELLY),
            (0.26, ROLL_3),
            (0.5, ROLL_2),
            (0.74, ROLL_1),
            (1.0, SIDE),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::SitToCrouch,
        from: Posture::Sit,
        to: Posture::Crouch,
        lasts: 0.5,
        keys: &[
            (0.0, SIT),
            (
                0.5,
                pose!(LEANING, chest_y: 82.0, head_y: 140.0, head_f: 56.0),
            ),
            (1.0, CROUCH),
        ],
        ..Move::PLAIN
    },
    Move {
        act: Act::CrouchToSit,
        from: Posture::Crouch,
        to: Posture::Sit,
        lasts: 0.7,
        keys: &[(0.0, CROUCH), (0.45, LEANING), (1.0, SIT)],
        ..Move::PLAIN
    },
    Move {
        act: Act::StandToCrouch,
        from: Posture::Stand,
        to: Posture::Crouch,
        lasts: 0.38,
        keys: &[(0.0, STAND), (1.0, CROUCH)],
        ..Move::PLAIN
    },
    Move {
        act: Act::CrouchToStand,
        from: Posture::Crouch,
        to: Posture::Stand,
        lasts: 0.5,
        keys: &[(0.0, CROUCH), (1.0, STAND)],
        ..Move::PLAIN
    },
    Move {
        act: Act::HeldToCrouch,
        from: Posture::Held,
        to: Posture::Crouch,
        lasts: 0.5,
        keys: &[
            (0.0, HELD),
            (
                0.3,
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
        act: Act::SitToHeld,
        from: Posture::Sit,
        to: Posture::Held,
        lasts: 0.4,
        keys: &[(0.0, SIT), (1.0, HELD)],
        ..Move::PLAIN
    },
];
