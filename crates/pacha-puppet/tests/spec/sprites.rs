#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry in f32"
)]

use pacha_puppet::builtin;
use pacha_puppet::paint::{Painter, Quad, View, assemble, draw_quads, locate};
use pacha_puppet::skin::{Curve, Ease, Values};
use resvg::tiny_skia::{Pixmap, Transform};

use crate::common::model;

#[test]
fn what_is_missing_is_left_out() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("the drawing is prepared");
    let sprites = painter.sprites(&model, 0.25);
    let view = View::framed(0.25, 0.0, 0.0, false);
    let loaf = model.pose("loaf").expect("pose");
    let head = model.part("head").expect("head");
    let short = &loaf[..head];
    let mut hidden = loaf.to_vec();
    let mut still = loaf.to_vec();
    for index in head..loaf.len() {
        hidden[index].o = 0.0;
        still[index] = Values::REST;
    }
    let image_of = |values: &[Values]| {
        let mut pixmap = Pixmap::new(200, 200).expect("image");
        painter.paint(&model, values, &view, &mut pixmap);
        pixmap.data().to_vec()
    };
    assert_eq!(image_of(short), image_of(&hidden), "short values, painted");

    let shown = |values: &[Values]| -> Vec<usize> {
        assemble(&model, values, &view, &sprites)
            .iter()
            .map(|quad| quad.sprite)
            .collect()
    };
    assert_ne!(shown(short), [] as [usize; 0]);
    assert_eq!(shown(short), shown(&hidden), "short values, assembled");

    let point = (268.0, 92.0);
    assert_eq!(
        locate(&model, short, head, point),
        locate(&model, &still, head, point),
        "short values, located"
    );
    assert_eq!(
        locate(&model, loaf, model.parts.len(), point),
        point,
        "a part out of range"
    );

    let lost = Quad {
        sprite: sprites.items.len(),
        transform: Transform::from_translate(7.0, 9.0),
        alpha: 1.0,
    };
    assert_eq!(
        lost.corners(&sprites),
        [(7.0, 9.0); 4],
        "the corners of a sprite out of range"
    );
    let quads = assemble(&model, loaf, &view, &sprites);
    let drawn = |quads: &[Quad]| {
        let mut pixmap = Pixmap::new(200, 200).expect("image");
        draw_quads(quads, &sprites, &mut pixmap);
        pixmap.data().to_vec()
    };
    let mixed: Vec<Quad> = std::iter::once(lost).chain(quads.iter().copied()).collect();
    assert_eq!(drawn(&mixed), drawn(&quads), "a sprite out of range, drawn");

    for times in [Vec::new(), vec![0.0, 1.0]] {
        let empty = Curve::Keys {
            values: Vec::new(),
            times,
            ease: Ease::Lin,
        };
        assert_eq!(empty.sample(0.5), 0.0, "a curve without keys");
    }
}

fn likeness(a: &Pixmap, b: &Pixmap) -> (f32, u32) {
    let close = a
        .pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(p, q)| {
            let (p, q) = (p.demultiply(), q.demultiply());
            let near = |x: u8, y: u8| x.abs_diff(y) <= 32;
            (p.alpha() < 16 && q.alpha() < 16)
                || (near(p.red(), q.red())
                    && near(p.green(), q.green())
                    && near(p.blue(), q.blue())
                    && near(p.alpha(), q.alpha()))
        })
        .count();
    let bounds = |pixmap: &Pixmap| {
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..pixmap.height() {
            for x in 0..pixmap.width() {
                if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64) {
                    (left, top, right, bottom) =
                        (left.min(x), top.min(y), right.max(x), bottom.max(y));
                }
            }
        }
        [left, top, right, bottom]
    };
    let drift = bounds(a)
        .iter()
        .zip(bounds(b))
        .map(|(x, y)| x.abs_diff(y))
        .max()
        .unwrap_or(0);
    (close as f32 / a.pixels().len() as f32, drift)
}

#[test]
fn the_assembly_looks_like_the_vector_drawing() {
    use pacha_puppet::paint::{assemble, draw_quads};
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let views = [
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: false,
            turn: 0.0,
        },
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: true,
            turn: 0.0,
        },
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: false,
            turn: 90.0,
        },
    ];
    for view in views {
        let sprites = painter.sprites(&model, view.scale * 2.0);
        for pose in [
            "sit", "stand", "loaf", "wave", "crouch", "held", "sitPlay", "belly",
        ] {
            let values = model.pose(pose).unwrap();
            let mut vector = Pixmap::new(280, 300).unwrap();
            painter.paint(&model, values, &view, &mut vector);
            let mut assembled = Pixmap::new(280, 300).unwrap();
            draw_quads(
                &assemble(&model, values, &view, &sprites),
                &sprites,
                &mut assembled,
            );
            let (share, drift) = likeness(&vector, &assembled);
            assert!(
                share >= 0.97 && drift <= 2,
                "{pose}, flipped {}, turned {}: {:.1} % close pixels, boxes {drift} px apart",
                view.flip,
                view.turn,
                share * 100.0
            );
        }
    }
}

#[test]
fn layer_images_follow_the_scale() {
    use pacha_puppet::paint::SPRITE_PAD;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    for scale in [0.4_f32, 1.0] {
        let sprites = painter.sprites(&model, scale);
        assert_eq!(sprites.scale, scale);
        assert!(
            sprites.items.len() >= model.parts.len(),
            "one image per drawn layer: {}",
            sprites.items.len()
        );
        for sprite in &sprites.items {
            let expected = (sprite.bounds.2 * scale).ceil() as u32 + 2 * SPRITE_PAD;
            assert!(
                sprite.pixmap.width().abs_diff(expected) <= 1,
                "{} × {scale}: {} pixels, expected {expected}",
                sprite.bounds.2,
                sprite.pixmap.width()
            );
        }
    }
}
