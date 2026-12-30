#![expect(clippy::expect_used, reason = "a failed step fails the test")]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry"
)]

use pacha_puppet::builtin;
use pacha_puppet::cat::{Act, Cat, Outfit, Pattern, View, draw};
use pacha_puppet::coat::Coats;
use pacha_puppet::tiny_skia::Pixmap;

const SCALE: f64 = 0.5;
const SPARE: f64 = 40.0;
const HALF: f64 = 256.0;
const ABOVE: f64 = 392.0;
const BELOW: f64 = 20.0;
const EVERY: f64 = 0.07;
const TURN: f64 = 2.0;
const FRAME: f64 = 1.0 / 60.0;

fn outfit() -> Outfit {
    Coats::parse(builtin::COATS)
        .expect("the shipped coats parse")
        .outfit("taupe", Pattern::Spots)
        .expect("the shipped coat")
}

fn sheet() -> Pixmap {
    let width = ((HALF + SPARE) * 2.0 * SCALE) as u32;
    let height = ((ABOVE + BELOW + 2.0 * SPARE) * SCALE) as u32;
    Pixmap::new(width, height).expect("a sheet")
}

fn view() -> View {
    View {
        x: (HALF + SPARE) * SCALE,
        y: (ABOVE + SPARE) * SCALE,
        scale: SCALE,
    }
}

fn reach(sheet: &Pixmap) -> [f64; 4] {
    let mut found = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let width = sheet.width() as usize;
    for (index, pixel) in sheet.pixels().iter().enumerate() {
        if pixel.alpha() > 0 {
            let x = (index % width) as f64 / SCALE - HALF - SPARE;
            let y = (index / width) as f64 / SCALE - ABOVE - SPARE;
            let [left, top, right, bottom] = found;
            found = [left.min(x), top.min(y), right.max(x), bottom.max(y)];
        }
    }
    found
}

fn widest(act: Act) -> [f64; 4] {
    let outfit = outfit();
    let mut most = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for right in [false, true] {
        let mut cat = Cat::new(Act::Sit, 9);
        cat.pin(true);
        cat.face(right);
        cat.advance(TURN);
        cat.play(act, true);
        let mut time = 0.0;
        while time < act.lasts() + 1.4 {
            cat.advance(EVERY);
            time += EVERY;
            let mut sheet = sheet();
            draw(&mut sheet, &cat, &outfit, view());
            let [left, top, right, bottom] = reach(&sheet);
            most = [
                most[0].min(left),
                most[1].min(top),
                most[2].max(right),
                most[3].max(bottom),
            ];
        }
    }
    most
}

#[test]
fn whatever_it_does_it_stays_inside_its_window() {
    let shares: Vec<Vec<Act>> = (0..4)
        .map(|share| Act::ALL.iter().copied().skip(share).step_by(4).collect())
        .collect();
    let found: Vec<(Act, [f64; 4])> = std::thread::scope(|scope| {
        let workers: Vec<_> = shares
            .into_iter()
            .map(|acts| {
                scope.spawn(move || {
                    acts.into_iter()
                        .map(|act| (act, widest(act)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a measure"))
            .collect()
    });
    assert_eq!(found.len(), Act::ALL.len());
    for (act, [left, top, right, bottom]) in found {
        let below = if act == Act::Climb { 150.0 } else { BELOW };
        assert!(
            left >= -HALF && right <= HALF && top >= -ABOVE && bottom <= below,
            "{act:?}: {left} to {right}, {top} to {bottom}"
        );
    }
}

#[test]
fn the_same_seed_draws_the_same_cat() {
    let outfit = outfit();
    let drawn = |seed: u32| {
        let mut cat = Cat::new(Act::Sit, seed);
        cat.play(Act::Groom, true);
        cat.advance(0.4);
        cat.advance(0.4);
        let mut sheet = sheet();
        draw(&mut sheet, &cat, &outfit, view());
        sheet.data().to_vec()
    };
    assert!(drawn(3) == drawn(3));
    assert!(drawn(3) != drawn(4));
}

#[test]
fn a_still_cat_asks_for_no_more_images() {
    for act in [Act::Sit, Act::Loaf, Act::Crouch] {
        let mut cat = Cat::new(act, 5);
        assert!(!cat.is_settled(), "{act:?} lives");
        cat.enliven(false);
        for _ in 0..10 {
            cat.advance(0.5);
        }
        assert!(cat.is_settled(), "{act:?}");
        assert!(cat.rest(0.38, 0.5) >= 0.5, "{act:?}");
        let outfit = outfit();
        let mut before = sheet();
        draw(&mut before, &cat, &outfit, view());
        cat.advance(0.5);
        let mut after = sheet();
        draw(&mut after, &cat, &outfit, view());
        assert!(before.data() == after.data(), "{act:?}");
    }
}

#[test]
fn no_movement_is_seen_to_jump_between_two_pictures() {
    for scale in [0.38, 0.6] {
        for act in [
            Act::Sit,
            Act::Loaf,
            Act::Curl,
            Act::Look,
            Act::Tilt,
            Act::Yawn,
        ] {
            let mut cat = Cat::new(act, 5);
            cat.play(act, true);
            let mut time = 0.0;
            while time < 12.0 {
                let before = cat.marks();
                let wait = cat.rest(scale, 0.5);
                cat.advance(wait);
                time += wait;
                let jump = cat.marks().away_from(&before) * scale;
                assert!(
                    jump <= 0.35 || wait < 1.5 * FRAME,
                    "{act:?}: {jump} dots in {wait} s"
                );
                assert!(
                    jump <= 0.12 || wait < 2.5 * FRAME,
                    "{act:?}: {jump} dots in {wait} s"
                );
            }
        }
    }
}

#[test]
fn a_cat_at_rest_is_drawn_less_often_than_a_running_one() {
    let mut cat = Cat::new(Act::Curl, 5);
    let images = |cat: &mut Cat, seconds: f64| {
        let (mut time, mut count) = (0.0, 0.0);
        while time < seconds {
            let wait = cat.rest(0.38, 0.5);
            cat.advance(wait);
            time += wait;
            count += 1.0;
        }
        count / seconds
    };
    let resting = images(&mut cat, 20.0);
    assert!((15.0..30.0).contains(&resting), "{resting} images a second");
    cat.dash(Act::Gallop);
    let running = images(&mut cat, 5.0);
    assert!(running > 55.0, "{running} images a second");
}

#[test]
fn what_floats_above_the_head_never_jumps() {
    let away = |(x, y): (f64, f64), (a, b): (f64, f64)| (x - a).hypot(y - b);
    for act in Act::ALL {
        for right in [false, true] {
            let mut cat = Cat::new(Act::Sit, 5);
            cat.face(right);
            cat.pin(true);
            cat.play(*act, true);
            let mut before = (cat.head(), cat.crown(24.0));
            for _ in 0..360 {
                cat.advance(FRAME);
                let now = (cat.head(), cat.crown(24.0));
                let (head, crown) = (away(now.0, before.0), away(now.1, before.1));
                assert!(
                    crown <= head + 8.0,
                    "{act:?}, right {right}: {crown} when the head moves by {head}"
                );
                before = now;
            }
        }
    }
}
