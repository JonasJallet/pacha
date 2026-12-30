use std::f64::consts::TAU;

use pacha_puppet::cat::{Act, Cat, Outfit, View, draw};
use resvg::tiny_skia::Pixmap;

use crate::props::{BALL_RADIUS, Props};

const RATE: f64 = 30.0;
const SCALE: f64 = 0.62;
const WARM_UP: f64 = 2.0;
const LIFTED: f64 = 105.0;
const NEAR: (f64, f64) = (-121.0, 160.0);
const FAR: (f64, f64) = (-135.0, 160.0);
const BEAT: f64 = 0.3125;
const TOSS: f64 = 46.0;
const BESIDE: f64 = 90.0;

type Cue = (f64, fn(&mut Cat));

struct Scene {
    name: &'static str,
    seconds: f64,
    size: (f64, f64),
    from: f64,
    cues: &'static [Cue],
    every_image: fn(&mut Cat, f64),
    height: fn(f64) -> f64,
    prop: fn(&Props, &mut Pixmap, View, f64),
}

const ALONE: (f64, f64) = (470.0, 400.0);
const WIDE: (f64, f64) = (740.0, 470.0);

fn nothing(_: &mut Cat, _: f64) {}

fn on_the_ground(_: f64) -> f64 {
    0.0
}

fn no_prop(_: &Props, _: &mut Pixmap, _: View, _: f64) {}

fn ease(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn between(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

fn hand(at: f64) -> Option<(f64, f64)> {
    let shown = (0.5..4.6).contains(&at);
    shown.then(|| {
        let arrives = ease((at - 0.5) / 0.5);
        let leaves = ease((at - 4.1) / 0.5);
        let away = 1.0 - arrives + leaves;
        (0.85 * (TAU * (at - 1.0) / 1.5).sin(), away)
    })
}

fn pet(cat: &mut Cat, at: f64) {
    let near = hand(at).filter(|(_, away)| *away < 0.1);
    cat.stroke(near.map(|(along, _)| (along, 0.85)));
}

fn petting(_: &Props, pixmap: &mut Pixmap, view: View, at: f64) {
    if let Some((along, away)) = hand(at) {
        let x = -44.0 + along * 46.0 + away * 150.0;
        let y = 283.0 - along.abs() * 9.0 + away * 40.0;
        Props::pointer(pixmap, view, (x, y));
    }
}

fn lift(at: f64) -> f64 {
    let fallen = ((at - 3.6) / 0.32).clamp(0.0, 1.0);
    LIFTED * ease((at - 0.9) / 0.5) * (1.0 - fallen * fallen)
}

fn sway(at: f64) -> f64 {
    let shares = ease((at - 1.5) / 0.4) * (1.0 - ease((at - 3.0) / 0.5));
    70.0 * shares * (TAU * (at - 1.5) / 1.5).sin()
}

fn carry(cat: &mut Cat, at: f64) {
    cat.carry_to(sway(at), -lift(at));
    cat.hang(lift(at).min(60.0));
}

fn carrying(_: &Props, pixmap: &mut Pixmap, view: View, at: f64) {
    if (0.4..3.6).contains(&at) {
        let comes = 1.0 - ease((at - 0.4) / 0.5);
        let x = sway(at) + 4.0 + comes * 160.0;
        let y = lift(at) + 214.0 + comes * 60.0;
        Props::pointer(pixmap, view, (x, y));
    }
}

fn dot_at(at: f64) -> Option<f64> {
    match at {
        at if (0.2..3.45).contains(&at) => Some(-215.0),
        at if at >= 3.9 => Some(270.0),
        _ => None,
    }
}

fn pointing(_: &Props, pixmap: &mut Pixmap, view: View, at: f64) {
    if let Some(x) = dot_at(at) {
        Props::dot(pixmap, view, (x, 10.0));
    }
}

fn watch_the_dot(cat: &mut Cat, at: f64) {
    let (head_x, head_y) = cat.head();
    let x = cat.x() + head_x;
    cat.watch(dot_at(at).map(|dot| (dot - x, -10.0 - head_y)));
}

fn yarn_at(at: f64) -> (f64, f64) {
    let ground = BALL_RADIUS;
    let resting = -168.0;
    if at < 1.0 {
        return (between(-330.0, resting, ease(at)), ground);
    }
    if at < 2.3 {
        return (resting, ground);
    }
    if at < 2.9 {
        let share = (at - 2.3) / 0.6;
        let arc = 4.0 * 40.0 * share * (1.0 - share);
        return (
            between(resting, NEAR.0, share),
            between(ground, NEAR.1, share) + arc,
        );
    }
    let last = 2.9 + 12.0 * BEAT;
    if at < last {
        let beats = (at - 2.9) / BEAT;
        let share = beats.fract();
        let (from, to) = if beats.floor() % 2.0 < 1.0 {
            (NEAR, FAR)
        } else {
            (FAR, NEAR)
        };
        let arc = 4.0 * TOSS * share * (1.0 - share);
        return (
            between(from.0, to.0, share),
            between(from.1, to.1, share) + arc,
        );
    }
    let since = at - last;
    let fallen = (since / 0.42).min(1.0);
    let bounce = if since > 0.42 {
        30.0 * (-4.0 * (since - 0.42)).exp() * ((since - 0.42) * 9.0).sin().abs()
    } else {
        0.0
    };
    (
        NEAR.0 - 260.0 * (1.0 - (-1.3 * since).exp()),
        between(NEAR.1, ground, fallen * fallen) + bounce,
    )
}

fn yarn(props: &Props, pixmap: &mut Pixmap, view: View, at: f64) {
    let (x, y) = yarn_at(at);
    props.ball(pixmap, view, (x + BESIDE, y), x / BALL_RADIUS);
}

fn watch_the_yarn(cat: &mut Cat, at: f64) {
    let (x, y) = yarn_at(at);
    let (head_x, head_y) = cat.head();
    cat.watch(Some((x - head_x, -y - head_y)));
}

const SCENES: [Scene; 8] = [
    Scene {
        name: "rest",
        seconds: 9.4,
        size: ALONE,
        from: 0.0,
        cues: &[
            (0.5, |cat| cat.play(Act::Tilt, false)),
            (3.3, |cat| cat.play(Act::Groom, false)),
        ],
        every_image: nothing,
        height: on_the_ground,
        prop: no_prop,
    },
    Scene {
        name: "call",
        seconds: 6.4,
        size: ALONE,
        from: 0.0,
        cues: &[
            (0.4, |cat| cat.play(Act::Wave, false)),
            (4.0, |cat| cat.play(Act::Meow, false)),
        ],
        every_image: nothing,
        height: on_the_ground,
        prop: no_prop,
    },
    Scene {
        name: "joy",
        seconds: 5.4,
        size: ALONE,
        from: 0.0,
        cues: &[
            (0.3, |cat| cat.play(Act::Joy, false)),
            (2.3, |cat| cat.play(Act::Quiver, false)),
            (4.6, |cat| cat.play(Act::Sit, false)),
        ],
        every_image: nothing,
        height: on_the_ground,
        prop: no_prop,
    },
    Scene {
        name: "sleep",
        seconds: 9.0,
        size: ALONE,
        from: 0.0,
        cues: &[
            (0.3, |cat| cat.play(Act::Yawn, false)),
            (3.0, |cat| cat.play(Act::Loaf, false)),
            (4.4, |cat| cat.play(Act::Doze, false)),
        ],
        every_image: nothing,
        height: on_the_ground,
        prop: no_prop,
    },
    Scene {
        name: "purr",
        seconds: 5.6,
        size: ALONE,
        from: 0.0,
        cues: &[(0.9, |cat| cat.play(Act::Pet, true))],
        every_image: pet,
        height: on_the_ground,
        prop: petting,
    },
    Scene {
        name: "laser",
        seconds: 7.0,
        size: WIDE,
        from: 170.0,
        cues: &[
            (0.4, |cat| {
                cat.play(Act::Stand, false);
                cat.play(Act::Trot, false);
            }),
            (1.6, |cat| {
                cat.play(Act::Wiggle, true);
                cat.play(Act::Pounce, false);
            }),
            (4.2, |cat| {
                cat.play(Act::Stand, false);
                cat.face(true);
                cat.play(Act::Gallop, false);
            }),
            (5.15, |cat| {
                cat.play(Act::Wiggle, true);
                cat.play(Act::Crouch, false);
            }),
        ],
        every_image: watch_the_dot,
        height: on_the_ground,
        prop: pointing,
    },
    Scene {
        name: "yarn",
        seconds: 8.6,
        size: WIDE,
        from: BESIDE,
        cues: &[
            (1.0, |cat| cat.play(Act::Wiggle, true)),
            (2.0, |cat| cat.play(Act::Swat, false)),
            (2.75, |cat| {
                cat.dash(Act::Juggle);
                cat.keep(true);
            }),
            (6.4, |cat| cat.keep(false)),
            (7.2, |cat| cat.play(Act::Sit, false)),
        ],
        every_image: watch_the_yarn,
        height: on_the_ground,
        prop: yarn,
    },
    Scene {
        name: "carried",
        seconds: 6.0,
        size: WIDE,
        from: 0.0,
        cues: &[
            (0.9, |cat| {
                cat.pin(true);
                cat.play(Act::Held, true);
            }),
            (3.92, |cat| {
                cat.pin(false);
                cat.land(900.0);
                cat.play(Act::Sit, false);
            }),
        ],
        every_image: carry,
        height: lift,
        prop: carrying,
    },
];

pub(crate) fn film(name: &str, folder: &str, outfit: &Outfit) {
    let mut scenes = SCENES.iter();
    let scene = scenes
        .find(|scene| scene.name == name)
        .expect("the name of a scene");
    std::fs::create_dir_all(folder).expect("a folder");
    let (wide, tall) = scene.size;
    let props = Props::new(SCALE);
    let mut cat = Cat::new(Act::Sit, 9);
    cat.carry_to(scene.from, 0.0);
    cat.advance(WARM_UP);
    let mut cues = scene.cues.iter().peekable();
    for image in 0..(scene.seconds * RATE) as u32 {
        let at = f64::from(image) / RATE;
        while let Some((_, cue)) = cues.next_if(|(due, _)| *due <= at) {
            cue(&mut cat);
        }
        (scene.every_image)(&mut cat, at);
        cat.advance(1.0 / RATE);
        let mut pixmap =
            Pixmap::new((wide * SCALE) as u32, (tall * SCALE) as u32).expect("an image");
        let view = View {
            x: wide * SCALE / 2.0,
            y: (tall - 26.0) * SCALE,
            scale: SCALE,
        };
        let at_the_cat = View {
            x: view.x + cat.x() * SCALE,
            y: view.y - (scene.height)(at) * SCALE,
            ..view
        };
        draw(&mut pixmap, &cat, outfit, at_the_cat);
        (scene.prop)(&props, &mut pixmap, view, at);
        pixmap
            .save_png(format!("{folder}/{image:03}.png"))
            .expect("written");
    }
}
