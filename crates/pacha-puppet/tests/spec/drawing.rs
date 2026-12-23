#![expect(
    clippy::indexing_slicing,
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

use pacha_puppet::anim::Player;
use pacha_puppet::builtin;
use pacha_puppet::paint::{Painter, View};
use pacha_puppet::skin::{Ease, Model, Values};
use resvg::tiny_skia::Pixmap;

use crate::common::{model, pixel};

fn render(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(
        &model,
        model.pose(pose).unwrap(),
        &View {
            scale: 0.5,
            dx: 0.0,
            dy: 0.0,
            flip,
            turn: 0.0,
        },
        &mut pixmap,
    );
    pixmap
}

#[test]
fn the_sitting_cat_is_drawn_where_expected() {
    let image = render("sit", false);
    assert_eq!(pixel(&image, 2, 2).3, 0, "the corner is transparent");
    let fur = pixel(&image, 93, 54);
    assert!(
        fur.3 == 255 && fur.0 > 235 && fur.1 > 230,
        "light forehead: {fur:?}"
    );
    let eye = pixel(&image, 74, 70);
    assert!(eye.3 == 255 && eye.0 < 90, "dark eye: {eye:?}");
    let patch = pixel(&image, 133, 67);
    assert!(
        patch.0 > 80 && patch.0 < 140 && patch.0 > patch.2,
        "brown patch: {patch:?}"
    );
    let halo = pixel(&image, 93, 40);
    assert!(
        halo == (255, 255, 255, 255),
        "white contour above the head: {halo:?}"
    );
    let ground = pixel(&image, 100, 199);
    assert_eq!(ground.3, 0, "nothing below the ground: {ground:?}");
}

#[test]
fn the_head_outline_has_no_light_seam_under_the_dark_patch() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let lum =
        |p: (u8, u8, u8, u8)| 0.3 * f32::from(p.0) + 0.59 * f32::from(p.1) + 0.11 * f32::from(p.2);
    for scale in [0.42f32, 0.5, 0.84, 1.0, 1.6] {
        let side = (400.0 * scale).ceil() as u32;
        let mut pixmap = Pixmap::new(side, side).unwrap();
        painter.paint(
            &model,
            model.pose("sit").unwrap(),
            &View {
                scale,
                dx: 0.0,
                dy: 0.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        let at = |x: f32, y: f32| ((28.8 + 0.856 * x) * scale, (31.968 + 0.856 * y) * scale);
        let (px, py) = at(262.0, 120.0);
        let patch = lum(pixel(&pixmap, px as u32, py as u32));
        assert!(
            patch > 80.0 && patch < 110.0,
            "dark patch at scale {scale}: {patch}"
        );
        let reach = (5.0 * scale).ceil() as u32 + 4;
        for head_y in (90..=180).step_by(3) {
            let y = at(0.0, head_y as f32).1.round() as u32;
            let mut x = side - 1;
            while x > 0 && {
                let p = pixel(&pixmap, x, y);
                p.3 < 255 || lum(p) > 110.0
            } {
                x -= 1;
            }
            for step in 1..=reach {
                let p = pixel(&pixmap, x - step, y);
                assert!(
                    lum(p) <= patch + 10.0,
                    "scale {scale}, row {y}: pixel {} is lighter than the patch: {p:?} (patch {patch})",
                    x - step
                );
            }
        }
    }
}

#[test]
fn flipped_the_cat_is_its_mirror_image() {
    let (plain, flipped) = (render("sit", false), render("sit", true));
    for (x, y) in [(73, 69), (92, 55), (135, 64), (30, 120), (160, 170)] {
        let (a, b) = (pixel(&plain, x, y), pixel(&flipped, 199 - x, y));
        let near = |p: u8, q: u8| (i32::from(p) - i32::from(q)).abs() <= 40;
        assert!(
            near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3),
            "({x},{y}): {a:?} and {b:?}"
        );
    }
}

#[test]
fn the_same_state_gives_the_same_image() {
    assert_eq!(render("stand", false).data(), render("stand", false).data());
    assert_ne!(render("stand", false).data(), render("sit", false).data());
}

#[test]
fn a_half_faded_part_is_half_visible() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut values = model.pose("sit").unwrap().to_vec();
    let eyes = model.part("eyes").unwrap();
    values[eyes].o = 0.5;
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(
        &model,
        &values,
        &View {
            scale: 0.5,
            dx: 0.0,
            dy: 0.0,
            flip: false,
            turn: 0.0,
        },
        &mut pixmap,
    );
    let eye = pixel(&pixmap, 74, 70);
    assert!(
        eye.0 > 110 && eye.0 < 180,
        "eye half blended into the fur: {eye:?}"
    );
}

#[test]
fn a_drawing_missing_a_part_is_refused() {
    let model = model();
    let broken = builtin::ART.replace(r#"<g id="head">"#, r#"<g id="skull">"#);
    let error = Painter::new(&broken, &model).err().expect("refusal");
    assert!(error.to_string().contains("head"), "{error}");
}

#[test]
fn rendering_a_frame_stays_cheap() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut player = Player::new(model.clone());
    player.set_pose("stand", 0.0, 0.0, Ease::Lin);
    player.play("walk", 0.0);
    let (scale, mut pixmap) = (0.425f32, Pixmap::new(190, 200).unwrap());
    let started = std::time::Instant::now();
    let frames = 60;
    for frame in 0..frames {
        pixmap.fill(resvg::tiny_skia::Color::TRANSPARENT);
        painter.paint(
            &model,
            &player.values(f64::from(frame) / 60.0),
            &View {
                scale,
                dx: 0.0,
                dy: 30.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    println!("one walk frame: {each:.2} ms");
    assert!(each < 25.0, "rendering a frame takes {each:.1} ms");
}

fn ink_box(pixmap: &Pixmap) -> (u32, u32) {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..pixmap.height() {
        for x in 0..pixmap.width() {
            if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 0) {
                (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
            }
        }
    }
    (right.saturating_sub(left), bottom.saturating_sub(top))
}

#[test]
fn a_cat_turned_a_quarter_is_taller_than_wide() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let stand = model.pose("stand").unwrap();
    let draw = |turn: f32| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(
            &model,
            stand,
            &View {
                scale: 1.0,
                dx: 250.0,
                dy: 250.0,
                flip: false,
                turn,
            },
            &mut pixmap,
        );
        ink_box(&pixmap)
    };
    let (width, height) = draw(0.0);
    assert!(width > height, "standing: {width} × {height}");
    let (width, height) = draw(-90.0);
    assert!(height > width, "turned: {width} × {height}");
    assert_eq!(View::framed(1.0, 0.0, 0.0, false).turn, 0.0);
}

const HEAD_BEFORE: u32 = 216;

fn head_height(model: &Model) -> u32 {
    let head = model.part("head").unwrap();
    let descends = |mut index: usize| loop {
        if index == head {
            return true;
        }
        match model.parts[index].parent {
            Some(parent) => index = parent,
            None => return false,
        }
    };
    let mut values = model.pose("sit").unwrap().to_vec();
    for (index, value) in values.iter_mut().enumerate() {
        if !descends(index) && model.parts[index].parent.is_some() {
            value.o = 0.0;
        }
    }
    let painter = Painter::new(builtin::ART, model).unwrap();
    let mut pixmap = Pixmap::new(900, 900).unwrap();
    painter.paint(
        model,
        &values,
        &View {
            scale: 1.0,
            dx: 250.0,
            dy: 250.0,
            flip: false,
            turn: 0.0,
        },
        &mut pixmap,
    );
    ink_box(&pixmap).1
}

#[test]
fn the_head_is_drawn_at_93_percent_of_its_former_size() {
    let height = head_height(&model());
    assert!(height > 100, "the head is drawn: {height} px");
    let former = HEAD_BEFORE as f32;
    assert!(
        (former * 0.92..=former * 0.94).contains(&(height as f32)),
        "head {height} px high, {:.3} of the former {HEAD_BEFORE}",
        height as f32 / former
    );
}

#[test]
fn the_held_pose_is_taller_and_narrower_than_sitting() {
    let model = model();
    assert!(model.pose("held").is_some(), "pose held");
    assert!(
        model
            .animation("dangle")
            .is_some_and(|index| model.animations()[index].looping),
        "dangle animation, looping"
    );
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let draw = |pose: &str| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(
            &model,
            model.pose(pose).unwrap(),
            &View {
                scale: 1.0,
                dx: 250.0,
                dy: 250.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        ink_box(&pixmap)
    };
    let (sit_width, sit_height) = draw("sit");
    let (width, height) = draw("held");
    assert!(
        height as f32 > sit_height as f32 * 1.1,
        "held {width} × {height}, sitting {sit_width} × {sit_height}"
    );
    assert!(
        width < sit_width,
        "held {width} × {height}, sitting {sit_width} × {sit_height}"
    );
}

fn left_edges(pixmap: &Pixmap, from: u32, to: u32) -> Vec<Option<u32>> {
    (from..to)
        .map(|y| {
            (0..pixmap.width())
                .find(|&x| pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64))
        })
        .collect()
}

#[test]
fn the_far_front_leg_comes_out_of_the_chest() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let far = model.part("legFF").unwrap();
    let view = View {
        scale: 1.0,
        dx: 0.0,
        dy: 60.0,
        flip: false,
        turn: 0.0,
    };
    for pose in ["sit", "held"] {
        let shown = model.pose(pose).unwrap().to_vec();
        let mut hidden = shown.clone();
        hidden[far].o = 0.0;
        let draw = |values: &[Values]| {
            let mut pixmap = Pixmap::new(400, 560).unwrap();
            painter.paint(&model, values, &view, &mut pixmap);
            pixmap
        };
        let top = (model.parts[far].pivot.1 + shown[far].y - 20.0 + 60.0) as u32;
        let (with, without) = (
            left_edges(&draw(&shown), top, top + 65),
            left_edges(&draw(&hidden), top, top + 65),
        );
        let worst = with
            .iter()
            .zip(&without)
            .filter_map(|(a, b)| Some(b.unwrap_or(400).saturating_sub((*a)?)))
            .max()
            .unwrap_or(0);
        assert!(
            worst <= 2,
            "{pose}: the right front leg sticks out of the chest by {worst} px"
        );
    }
}
