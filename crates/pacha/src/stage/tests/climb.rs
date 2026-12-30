use eframe::egui;
use pacha_core::director::{Animation, CatCommand, Side};
use pacha_puppet::cat::View;
use pacha_puppet::tiny_skia::Pixmap;

use super::live::Live;
use super::samples::{climb, leap, run};
use crate::floor::terrain;
use crate::stage::window::BESIDE;

const FRAME: f64 = 1.0 / 60.0;
const DRAWN: f64 = 0.5;
const REACH: f64 = 500.0;
const RUN: f64 = 560.0;
const CLIMB: f64 = 180.0;
const PRESSED: f32 = 4.0;

struct Reach {
    left: f32,
    right: f32,
    above: f32,
    below: f32,
}

fn reach(live: &Live) -> Reach {
    let side = (2.0 * REACH * DRAWN) as usize;
    let mut pixmap = Pixmap::new(side as u32, side as u32).unwrap();
    let view = View {
        x: REACH * DRAWN,
        y: REACH * DRAWN,
        scale: DRAWN,
    };
    let stage = &live.stage;
    stage.actor.draw(&mut pixmap, &stage.outfit, view);
    let far = |towards: fn(f64, f64) -> f64| {
        let pixels = pixmap.pixels().iter().enumerate();
        let seen = pixels.filter(|(_, pixel)| pixel.alpha() > 8);
        let away = seen.map(|(index, _)| {
            let (x, y) = ((index % side) as f64, (index / side) as f64);
            towards(x / DRAWN - REACH, y / DRAWN - REACH)
        });
        away.fold(0.0, f64::max) as f32
    };
    Reach {
        left: far(|x, _| -x),
        right: far(|x, _| x),
        above: far(|_, y| -y),
        below: far(|_, y| y),
    }
}

fn cues(side: Side, drops: bool, field: (f32, f32), scale: f32) -> Vec<(f64, Vec<CatCommand>)> {
    let (width, top) = (f64::from(field.0), f64::from(field.1));
    let scale = f64::from(scale);
    let beside = f64::from(BESIDE) * scale;
    let edge = if side == Side::Right {
        width - beside
    } else {
        beside
    };
    let play = |name| CatCommand::Play { name, now: true };
    let from = width / 2.0;
    let arrives = 0.5 + (edge - from).abs() / scale / RUN;
    let high = (260.0 * scale).min(top);
    let up = high / scale / CLIMB;
    let leaves = arrives + up + 0.35;
    let mut cues = vec![
        (
            0.5,
            vec![
                CatCommand::Face {
                    right: side == Side::Right,
                },
                play(Animation::Run),
                run(edge, 0.0, arrives - 0.5),
            ],
        ),
        (
            arrives,
            vec![
                CatCommand::Stop {
                    name: Animation::Run,
                },
                CatCommand::Wall { side: Some(side) },
                play(Animation::Climb),
                climb(high, up),
            ],
        ),
        (
            arrives + up,
            vec![CatCommand::Stop {
                name: Animation::Climb,
            }],
        ),
    ];
    let away = CatCommand::Wall { side: None };
    if drops {
        cues.push((leaves, vec![away, leap(edge, 0.0, 0.3, 0.0)]));
    } else {
        cues.push((leaves, vec![climb(0.0, 0.5)]));
        cues.push((leaves + 0.5, vec![away]));
    }
    cues
}

fn stays_whole(side: Side, drops: bool, height: f32) {
    let mut live = Live::new();
    live.stage.look.height = height;
    live.play((960.0, 0.0));
    let scale = live.stage.look.scale();
    let strip = terrain(&live.stage.areas).unwrap();
    let corner = egui::pos2(strip.left, strip.top);
    let whole = egui::Rect::from_min_size(corner, egui::vec2(strip.width, strip.height));
    live.stage.anchor = Some(whole);
    let top = strip.height - live.stage.look.window().y;
    let cues = cues(side, drops, (strip.width, top), scale);
    let ends = cues.last().unwrap().0 + 1.0;
    let mut cues = cues.into_iter().peekable();
    let (mut at, mut climbed) = (0.0, false);
    let mut before = None;
    while at < ends {
        at += FRAME;
        while let Some((_, commands)) = cues.next_if(|(when, _)| *when <= at) {
            for command in commands {
                live.order(command, at);
            }
        }
        live.stage.live_until(at);
        let spot = live.stage.cat_spot(whole, at);
        let stand = spot.stand();
        let leans = live.stage.game.as_ref().unwrap().lean(at).is_some();
        if let Some((was, true)) = before
            && !leans
        {
            let jump = stand.distance(was) / scale;
            assert!(drops || jump < 1.0, "{side:?}: jumps by {jump:.1}");
        }
        before = Some((stand, leans));
        if !leans {
            continue;
        }
        climbed = true;
        let cat = reach(&live);
        let toward = if side == Side::Right {
            (cat.right, whole.right() - stand.x)
        } else {
            (cat.left, stand.x - whole.left())
        };
        for (what, far, room) in [
            ("the picture", cat.below, spot.rect.height() - spot.feet.y),
            ("the ground", cat.below, whole.bottom() - stand.y),
            ("the top", cat.above, stand.y - whole.top()),
            ("the edge", toward.0, toward.1),
        ] {
            let act = live.stage.actor.act();
            assert!(
                far <= room / scale + PRESSED,
                "{side:?}, {height} high, {act:?} at {at:.2}: {far:.0} of {:.0} beyond {what}",
                room / scale
            );
        }
    }
    assert!(climbed, "it went to the wall");
}

#[test]
fn a_climbing_cat_is_never_cut() {
    for side in [Side::Left, Side::Right] {
        for drops in [false, true] {
            for height in [130.0, 600.0] {
                stays_whole(side, drops, height);
            }
        }
    }
}
