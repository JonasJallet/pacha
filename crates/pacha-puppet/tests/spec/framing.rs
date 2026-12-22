#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a failed step fails the test"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry in f32"
)]

use pacha_puppet::builtin;
use pacha_puppet::paint::{Painter, View, locate};
use resvg::tiny_skia::Pixmap;

use crate::common::{model, pixel};

#[test]
fn a_point_on_the_head_follows_the_head() {
    let model = model();
    let head = model.part("head").unwrap();
    let rest = model.pose("sit").unwrap();
    assert_eq!(
        locate(&model, rest, head, (268.0, 92.0)),
        (268.0, 92.0),
        "at rest, nothing moves"
    );
    let (x, y) = locate(&model, model.pose("loaf").unwrap(), head, (268.0, 92.0));
    assert!(y > 92.0 + 90.0 && (x - 268.0).abs() < 60.0, "({x}, {y})");
    let mut values = rest.to_vec();
    values[model.part("cat").unwrap()].y = -30.0;
    assert_eq!(locate(&model, &values, head, (268.0, 92.0)), (268.0, 62.0));
}

fn lowest_ink(pixmap: &Pixmap) -> u32 {
    (0..pixmap.height())
        .rev()
        .find(|&y| (0..pixmap.width()).any(|x| pixel(pixmap, x, y).3 > 0))
        .unwrap_or(0)
}

#[test]
fn the_play_poses_stay_inside_their_window() {
    let sitting = lowest_ink(&framed("sit", false));
    for pose in ["sitPlay", "belly"] {
        for flip in [false, true] {
            let image = framed(pose, flip);
            let (width, height) = (image.width(), image.height());
            assert!(
                lowest_ink(&image) <= sitting,
                "{pose} (flipped {flip}) goes below the sitting cat"
            );
            for y in 0..height {
                assert_eq!(
                    pixel(&image, 0, y).3,
                    0,
                    "{pose} flipped {flip}: cut at the left edge (row {y})"
                );
                assert_eq!(
                    pixel(&image, width - 1, y).3,
                    0,
                    "{pose} flipped {flip}: cut at the right edge (row {y})"
                );
            }
            for x in 0..width {
                assert_eq!(
                    pixel(&image, x, 0).3,
                    0,
                    "{pose} flipped {flip}: cut at the top (column {x})"
                );
            }
        }
    }
}

fn framed(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let mut pixmap = Pixmap::new(220, 200).unwrap();
    painter.paint(
        &model,
        model.pose(pose).unwrap(),
        &View::framed(0.5, 0.0, 40.0, flip),
        &mut pixmap,
    );
    pixmap
}

#[test]
fn flipped_in_its_window_the_cat_keeps_its_whole_tail() {
    for pose in ["stand", "sit", "loaf", "crouch", "sitPlay", "belly"] {
        let (normal, flipped) = (framed(pose, false), framed(pose, true));
        let (width, height) = (normal.width(), normal.height());
        for y in 0..height {
            assert_eq!(
                pixel(&flipped, 0, y).3,
                0,
                "{pose} flipped: cut at the left edge (row {y})"
            );
            assert_eq!(
                pixel(&normal, width - 1, y).3,
                0,
                "{pose}: cut at the right edge (row {y})"
            );
        }
        let mut different = 0;
        for y in 0..height {
            for x in 0..width {
                if pixel(&flipped, x, y)
                    .3
                    .abs_diff(pixel(&normal, width - 1 - x, y).3)
                    > 48
                {
                    different += 1;
                }
            }
        }
        assert!(
            different < 40,
            "{pose}: {different} pixels differ from the mirror image"
        );
    }
}

#[test]
fn the_view_tells_where_a_drawing_point_lands() {
    let model = model();
    let normal = View::framed(0.5, 0.0, 40.0, false);
    let flipped = View::framed(0.5, 0.0, 40.0, true);
    assert_eq!(normal.x(&model, 0.0), 0.0);
    assert_eq!(normal.x(&model, 200.0), 100.0, "the middle of the cat");
    assert_eq!(
        flipped.x(&model, 200.0),
        120.0,
        "flipped, its middle shifts by the margin"
    );
    assert_eq!(flipped.x(&model, 400.0), 20.0);
    assert_eq!(flipped.x(&model, 0.0), 220.0);
}

#[test]
fn the_badge_is_next_to_the_cat() {
    use pacha_puppet::paint::BADGE_AT;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let head = model.part("head").unwrap();
    for pose in ["sit", "loaf", "wave", "happy", "sad", "scream", "curious"] {
        let values = model.pose(pose).unwrap();
        let mut pixmap = Pixmap::new(440, 480).unwrap();
        painter.paint(
            &model,
            values,
            &View {
                scale: 1.0,
                dx: 0.0,
                dy: 70.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        let (x, y) = locate(&model, values, head, BADGE_AT);
        assert!(
            (20.0..420.0).contains(&x) && (20.0..460.0).contains(&(y + 70.0)),
            "{pose}: badge out of frame ({x}, {y})"
        );
        let wanted = if pose == "sad" {
            BADGE_DISC
        } else {
            BADGE_CLEAR
        };
        let clear = nearest_ink(&pixmap, x, y + 70.0, 60.0);
        assert!(
            clear >= wanted,
            "{pose}: the badge is {clear:.1} from the cat (at least {wanted} wanted)"
        );
    }
}

const BADGE_DISC: f32 = 28.0;

const BADGE_CLEAR: f32 = 32.0;

fn nearest_ink(pixmap: &Pixmap, x: f32, y: f32, reach: f32) -> f32 {
    let mut nearest = reach;
    let (low_x, high_x) = (
        (x - reach).max(0.0) as u32,
        ((x + reach) as u32).min(pixmap.width() - 1),
    );
    let (low_y, high_y) = (
        (y - reach).max(0.0) as u32,
        ((y + reach) as u32).min(pixmap.height() - 1),
    );
    for py in low_y..=high_y {
        for px in low_x..=high_x {
            if pixmap.pixel(px, py).is_some_and(|pixel| pixel.alpha() > 24) {
                nearest = nearest.min(((px as f32 - x).powi(2) + (py as f32 - y).powi(2)).sqrt());
            }
        }
    }
    nearest
}

#[test]
fn the_eyes_look_at_the_point() {
    use pacha_puppet::paint::gaze;
    let model = model();
    let eye = (186.0, 135.0);
    let reach = (7.0, 5.0);
    let plain = View {
        scale: 0.5,
        dx: 0.0,
        dy: 0.0,
        flip: false,
        turn: 0.0,
    };
    let (x, y) = gaze(&model, &plain, eye, (900.0, 67.5), reach);
    assert!(
        (x - 7.0).abs() < 0.2 && y.abs() < 0.3,
        "to the right: ({x}, {y})"
    );
    let (x, y) = gaze(&model, &plain, eye, (93.0, -400.0), reach);
    assert!(y < -4.5 && x.abs() < 0.5, "up: ({x}, {y})");
    let flipped = View {
        flip: true,
        ..plain
    };
    let (x, _) = gaze(&model, &flipped, eye, (-900.0, 67.5), reach);
    assert!(
        (x - 7.0).abs() < 0.2,
        "flipped, a point left of the image: ({x})"
    );
    let turned = View {
        turn: 90.0,
        ..plain
    };
    let (x, y) = gaze(&model, &turned, eye, (2000.0, 0.0), reach);
    assert!(y < -3.0 && x.abs() < 3.0, "turned: ({x}, {y})");
    let (x, _) = gaze(&model, &plain, eye, (98.0, 67.5), reach);
    assert!(x > 0.0 && x < 3.5, "very close: ({x})");
}
