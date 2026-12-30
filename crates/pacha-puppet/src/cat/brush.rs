use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use resvg::tiny_skia::{
    FillRule, LineCap, LineJoin, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use super::raster::{Clip, Raster};

pub(crate) type Rgb = [u8; 3];

pub(super) const WHITE: Rgb = [255, 255, 255];

#[derive(Debug, Default)]
pub(super) struct Shape(PathBuilder);

impl Shape {
    pub(super) fn new() -> Shape {
        Shape(PathBuilder::new())
    }

    pub(super) fn move_to(&mut self, (x, y): (f64, f64)) {
        self.0.move_to(x as f32, y as f32);
    }

    pub(super) fn line_to(&mut self, (x, y): (f64, f64)) {
        self.0.line_to(x as f32, y as f32);
    }

    pub(super) fn quad_to(&mut self, (a, b): (f64, f64), (x, y): (f64, f64)) {
        self.0.quad_to(a as f32, b as f32, x as f32, y as f32);
    }

    pub(super) fn cubic_to(&mut self, (a, b): (f64, f64), (c, d): (f64, f64), to: (f64, f64)) {
        let (x, y) = to;
        self.0
            .cubic_to(a as f32, b as f32, c as f32, d as f32, x as f32, y as f32);
    }

    pub(super) fn close(&mut self) {
        self.0.close();
    }

    pub(super) fn disc(&mut self, (x, y): (f64, f64), radius: f64) {
        if radius > 0.0 {
            self.0.push_circle(x as f32, y as f32, radius as f32);
        }
    }

    pub(super) fn arc(&mut self, (x, y): (f64, f64), r: f64, (c, s): (f64, f64), sweep: f64) {
        let pieces = (sweep / FRAC_PI_2).ceil().max(1.0);
        let step = sweep / pieces;
        let pull = 4.0 / 3.0 * (step / 4.0).tan();
        let (turn, along) = step.sin_cos();
        let (mut c, mut s) = (c, s);
        for _ in 0..pieces as u32 {
            let (nc, ns) = (c * along - s * turn, s * along + c * turn);
            self.cubic_to(
                (x + r * (c - s * pull), y + r * (s + c * pull)),
                (x + r * (nc + ns * pull), y + r * (ns - nc * pull)),
                (x + r * nc, y + r * ns),
            );
            (c, s) = (nc, ns);
        }
    }

    pub(super) fn oval(&mut self, (x, y): (f64, f64), (width, height): (f64, f64)) {
        let oval = Rect::from_ltrb(
            (x - width) as f32,
            (y - height) as f32,
            (x + width) as f32,
            (y + height) as f32,
        );
        if let Some(oval) = oval {
            self.0.push_oval(oval);
        }
    }

    pub(super) fn square(&mut self, half: f64) {
        let half = half as f32;
        if let Some(rect) = Rect::from_ltrb(-half, -half, half, half) {
            self.0.push_rect(rect);
        }
    }

    pub(super) fn add(&mut self, path: &Path) {
        self.0.push_path(path);
    }

    pub(super) fn polygon(points: &[(f64, f64)]) -> Option<Path> {
        let mut shape = Shape::new();
        shape.push_polygon(points);
        shape.done()
    }

    pub(super) fn push_polygon(&mut self, points: &[(f64, f64)]) {
        let mut points = points.iter();
        let Some(first) = points.next() else {
            return;
        };
        self.move_to(*first);
        for point in points {
            self.line_to(*point);
        }
        self.close();
    }

    pub(super) fn done(self) -> Option<Path> {
        self.0.finish()
    }
}

#[derive(Debug, Clone)]
pub(super) struct Settings {
    at: Transform,
    clip: Option<Rc<Clip>>,
    alpha: f64,
}

pub(super) struct Brush<'a> {
    pixmap: &'a mut Pixmap,
    raster: Raster,
    settings: Settings,
}

impl Brush<'_> {
    pub(super) fn new(pixmap: &mut Pixmap) -> Brush<'_> {
        Brush {
            pixmap,
            raster: Raster::default(),
            settings: Settings {
                at: Transform::identity(),
                clip: None,
                alpha: 1.0,
            },
        }
    }

    pub(super) fn save(&self) -> Settings {
        self.settings.clone()
    }

    pub(super) fn restore(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub(super) fn place(&self) -> Transform {
        self.settings.at
    }

    pub(super) fn set_place(&mut self, at: Transform) {
        self.settings.at = at;
    }

    pub(super) fn set_alpha(&mut self, alpha: f64) {
        self.settings.alpha = alpha;
    }

    pub(super) fn translate(&mut self, x: f64, y: f64) {
        self.settings.at = self.settings.at.pre_translate(x as f32, y as f32);
    }

    pub(super) fn scale(&mut self, x: f64, y: f64) {
        self.settings.at = self.settings.at.pre_scale(x as f32, y as f32);
    }

    pub(super) fn rotate(&mut self, angle: f64) {
        let turned = Transform::from_rotate(angle.to_degrees() as f32);
        self.settings.at = self.settings.at.pre_concat(turned);
    }

    pub(super) fn clip(&mut self, path: Option<&Path>, rule: FillRule) {
        let size = (self.pixmap.width(), self.pixmap.height());
        let within = self.settings.clip.as_deref();
        let clip = self.raster.clip(path, rule, self.settings.at, within, size);
        self.settings.clip = Some(Rc::new(clip));
    }

    pub(super) fn fill(&mut self, path: Option<&Path>, color: Rgb) {
        self.fill_by(path, color, FillRule::Winding);
    }

    pub(super) fn fill_by(&mut self, path: Option<&Path>, color: Rgb, rule: FillRule) {
        let alpha = self.settings.alpha.clamp(0.0, 1.0);
        let Some(path) = path.filter(|_| alpha > 0.0) else {
            return;
        };
        self.raster.fill(
            self.pixmap,
            path,
            (rule, self.settings.at),
            self.settings.clip.as_deref(),
            (color, alpha as f32),
        );
    }

    pub(super) fn stroke(&mut self, path: Option<&Path>, color: Rgb, width: f64) {
        let stroke = Stroke {
            width: width as f32,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let line = path.and_then(|path| path.stroke(&stroke, 1.0));
        self.fill(line.as_ref(), color);
    }
}
