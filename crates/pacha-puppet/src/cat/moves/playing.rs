use super::super::pose::{Pose, SIT, pose};
use super::postures::CROUCH;
use super::rhythm::{bell, swing};
use super::{Act, Hold, Life, Move, Posture};

const JUGGLING: Pose = pose!(SIT,
    heading: 0.4, chest_y: 128.0, chest_f: 4.0, head_y: 211.0, head_f: 2.0, nod: -0.12,
    tilt: -7.0, turn: 0.4, look_x: -4.0, look_y: -3.0, pupils: 1.15, near_fore_f: 100.0,
    near_fore_y: 140.0, near_fore_s: 20.0, near_fore_a: 60.0, far_fore_f: 104.0,
    far_fore_y: 140.0, far_fore_s: -12.0, far_fore_a: 60.0, ear_l: -4.0, ear_r: -4.0
);

const CHEWING: Pose = pose!(CROUCH,
    head_f: 76.0, head_y: 106.0, nod: 0.34, turn: 0.2, near_fore_f: 84.0, near_fore_y: 20.0,
    far_fore_f: 130.0, far_fore_y: 30.0, near_fore_a: 20.0, far_fore_a: 20.0, eyes: 0.0,
    lids: 1.0, mouth: 0.25, chest_y: 50.0
);

pub(super) static MOVES: &[Move] = &[
    Move {
        act: Act::Juggle,
        from: Posture::Sit,
        to: Posture::Sit,
        lasts: 3.6,
        hold: Some(Hold {
            from: 0.9,
            to: 2.15,
            leave: 2.9,
        }),
        life: Life {
            gaze: 0.0,
            blink: 0.3,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[(0.0, SIT), (0.12, JUGGLING), (0.88, JUGGLING), (1.0, SIT)],
        rhythm: Some(juggle),
        ..Move::PLAIN
    },
    Move {
        act: Act::Nibble,
        from: Posture::Crouch,
        to: Posture::Crouch,
        lasts: 3.8,
        hold: Some(Hold {
            from: 0.9,
            to: 0.9 + 5.0 / 3.0,
            leave: 3.1,
        }),
        life: Life {
            gaze: 0.0,
            blink: 0.0,
            tail: 1.3,
            head: 0.0,
            ..Life::PLAIN
        },
        keys: &[
            (0.0, CROUCH),
            (0.12, CHEWING),
            (0.88, CHEWING),
            (1.0, CROUCH),
        ],
        rhythm: Some(nibble),
        ..Move::PLAIN
    },
];

fn juggle(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.9 * d, 0.25);
    let w = swing(t, 1.6, 0.0);
    p.near_fore_y += a * 22.0 * w;
    p.far_fore_y -= a * 22.0 * w;
    p.tilt += a * 3.0 * w;
    p.look_y -= a * 2.0 * w.abs();
    p.head_y += a * 2.0 * swing(t, 3.2, 0.0);
}

fn nibble(p: &mut Pose, t: f64, d: f64) {
    let a = bell(t, 0.1 * d, 0.9 * d, 0.25);
    let w = swing(t, 2.4, 0.0);
    p.head_y += a * 4.0 * w;
    p.tilt += a * 7.0 * swing(t, 1.2, 0.0);
    p.mouth += a * 0.22 * swing(t, 2.4, 0.2);
    p.near_fore_y += a * 4.0 * w;
    p.far_fore_y -= a * 4.0 * w;
    let k = swing(t, 0.6, 0.0).max(0.0) * a;
    p.near_hind_f += k * 24.0 * swing(t, 3.6, 0.0).max(0.0);
    p.near_hind_y += k * 20.0 * swing(t, 3.6, 0.1).max(0.0);
}
