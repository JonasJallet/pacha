use pacha_puppet::builtin;
use pacha_puppet::cat::View;
use pacha_puppet::paint::yarn_layers;
use resvg::tiny_skia::{
    FillRule, FilterQuality, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};

pub(crate) const BALL_RADIUS: f64 = 30.0;
const POINTER: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.0, 40.0),
    (9.0, 31.5),
    (15.5, 46.5),
    (22.5, 43.5),
    (16.0, 29.0),
    (28.5, 28.5),
];

pub(crate) struct Props {
    ball: [Pixmap; 3],
}

fn paint(color: [u8; 4]) -> Paint<'static> {
    let [r, g, b, a] = color;
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint.anti_alias = true;
    paint
}

fn place(view: View, (x, y): (f64, f64)) -> Transform {
    let scale = view.scale as f32;
    Transform::from_scale(scale, scale).post_translate(
        (view.x + x * view.scale) as f32,
        (view.y - y * view.scale) as f32,
    )
}

impl Props {
    pub(crate) fn new(scale: f64) -> Props {
        Props {
            ball: yarn_layers(builtin::YARN, scale as f32).expect("the ball of yarn"),
        }
    }

    pub(crate) fn dot(pixmap: &mut Pixmap, view: View, at: (f64, f64)) {
        let place = place(view, at);
        for (radius, color) in [
            (24.0, [255, 45, 45, 50]),
            (11.0, [255, 45, 45, 255]),
            (3.4, [255, 255, 255, 220]),
        ] {
            let disc = PathBuilder::from_circle(0.0, 0.0, radius).expect("a disc");
            pixmap.fill_path(&disc, &paint(color), FillRule::Winding, place, None);
        }
    }

    pub(crate) fn pointer(pixmap: &mut Pixmap, view: View, at: (f64, f64)) {
        let mut shape = PathBuilder::new();
        for (index, (x, y)) in POINTER.iter().enumerate() {
            if index == 0 {
                shape.move_to(*x, *y);
            } else {
                shape.line_to(*x, *y);
            }
        }
        shape.close();
        let shape = shape.finish().expect("a pointer");
        let place = place(view, at);
        let line = |width: f32| Stroke {
            width,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let (white, ink) = (paint([255, 255, 255, 255]), paint([42, 34, 38, 255]));
        pixmap.stroke_path(&shape, &white, &line(11.0), place, None);
        pixmap.stroke_path(&shape, &ink, &line(5.5), place, None);
        pixmap.fill_path(&shape, &white, FillRule::Winding, place, None);
    }

    pub(crate) fn ball(&self, pixmap: &mut Pixmap, view: View, at: (f64, f64), turned: f64) {
        let [under, _, _] = &self.ball;
        let half = under.width() as f32 / 2.0;
        let (x, y) = (view.x + at.0 * view.scale, view.y - at.1 * view.scale);
        let still = Transform::from_translate(x as f32 - half, y as f32 - half);
        let turned = Transform::from_translate(-half, -half)
            .post_rotate(turned.to_degrees() as f32)
            .post_translate(x as f32, y as f32);
        let smooth = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        for (layer, place) in self.ball.iter().zip([still, turned, still]) {
            pixmap.draw_pixmap(0, 0, layer.as_ref(), &smooth, place, None);
        }
    }
}
