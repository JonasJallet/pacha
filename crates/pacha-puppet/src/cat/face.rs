use resvg::tiny_skia::{FillRule, Path, Transform};

use super::Stance;
use super::brush::{Brush, Rgb, Shape, WHITE};
use super::curve::{clamp, lerp, smooth};
use super::outfit::{Outfit, dim, mix};
use super::paint::LINE;
use super::skeleton::Skeleton;
use super::skull::{DARK_PATCH, Ear, Outline, PALE_PATCH, Turned};

const SIZE: f64 = 0.94;
const EAR_ROUND: f64 = 9.0;
const PINK: Rgb = [0xf2, 0xb4, 0xbb];
const NOSE: Rgb = [0xee, 0x8e, 0x9e];
const NOSE_LINE: Rgb = [0xc9, 0x6a, 0x7c];
const TONGUE: Rgb = [0xf0, 0x8a, 0x9c];
const THROAT: Rgb = [0x5c, 0x2a, 0x36];
const BLACK: Rgb = [0, 0, 0];

pub(super) struct Head<'a> {
    stance: &'a Stance,
    outfit: &'a Outfit,
    at: (f64, f64),
    roll: f64,
    turned: Turned,
    outline: Outline,
    ears: [Ear; 2],
    left_first: bool,
}

impl<'a> Head<'a> {
    pub(super) fn new(stance: &'a Stance, outfit: &'a Outfit, skeleton: &Skeleton) -> Head<'a> {
        let pose = &stance.pose;
        let turned = Turned::new(stance);
        let outline = Outline::new(&turned, clamp(pose.mouth, 0.0, 1.8));
        let swap = clamp(0.5 + stance.face * 0.5, 0.0, 1.0);
        let left = lerp(pose.ear_r, pose.ear_l, swap);
        let right = lerp(pose.ear_l, pose.ear_r, swap);
        let ears = [
            Ear::new(-1.0, left, &turned, &outline),
            Ear::new(1.0, right, &turned, &outline),
        ];
        Head {
            stance,
            outfit,
            at: (skeleton.head.x, skeleton.head.y),
            roll: stance.roll(),
            left_first: (stance.yaw() > 0.0) != (turned.cos > 0.0),
            turned,
            outline,
            ears,
        }
    }

    pub(super) fn enter(&self, brush: &mut Brush<'_>) {
        let skull = self.stance.pose.skull;
        brush.translate(self.at.0, self.at.1);
        brush.rotate(self.roll);
        brush.scale(SIZE / skull.sqrt(), SIZE * skull);
    }

    pub(super) fn clip_around(&self, brush: &mut Brush<'_>, grown: f64) {
        let place = brush.place();
        brush.translate(self.at.0, self.at.1);
        brush.rotate(self.roll);
        brush.scale(SIZE * grown, SIZE * grown);
        brush.clip(self.outline.path.as_ref(), FillRule::Winding);
        brush.set_place(place);
    }

    pub(super) fn edge(&self, brush: &mut Brush<'_>, width: f64, color: Rgb) {
        let kept = brush.save();
        self.enter(brush);
        let outline = self.outline.path.as_ref();
        brush.stroke(outline, color, width * 2.0);
        for ear in &self.ears {
            brush.stroke(ear.skin.as_ref(), color, width * 2.0 + EAR_ROUND);
        }
        brush.restore(kept);
    }

    fn ears(&self) -> [(&Ear, Rgb); 2] {
        let [left, right] = &self.ears;
        let left = (left, self.outfit.left_ear);
        let right = (right, self.outfit.right_ear);
        if self.left_first {
            [left, right]
        } else {
            [right, left]
        }
    }

    pub(super) fn draw(&self, brush: &mut Brush<'_>) {
        let kept = brush.save();
        self.enter(brush);
        for (ear, color) in self.ears() {
            brush.stroke(ear.skin.as_ref(), self.outfit.ink, LINE * 2.0 + EAR_ROUND);
            ear_skin(brush, ear, color);
        }
        let outline = self.outline.path.as_ref();
        brush.stroke(outline, self.outfit.ink, LINE * 2.0);
        brush.fill(outline, self.outfit.head);
        let around = brush.save();
        brush.clip(outline, FillRule::Winding);
        self.fur(brush);
        self.eyes(brush);
        if self.turned.cos >= -0.2 {
            self.mouth(brush);
        }
        brush.restore(around);
        self.near_ears(brush);
        self.nose(brush);
        brush.restore(kept);
    }

    fn fur(&self, brush: &mut Brush<'_>) {
        let patches = self.outfit.back.map(|_| {
            [
                (
                    PALE_PATCH.seen(&self.turned, &self.outline),
                    self.outfit.left_ear,
                ),
                (
                    DARK_PATCH.seen(&self.turned, &self.outline),
                    self.outfit.right_ear,
                ),
            ]
        });
        let patches = patches.as_ref().map_or(&[][..], |patches| &patches[..]);
        self.marks(brush, patches, |color| color);
        let kept = brush.save();
        let mut crescent = Shape::new();
        crescent.square(200.0);
        let shifted = self.outline.path.clone();
        if let Some(shifted) =
            shifted.and_then(|path| path.transform(Transform::from_translate(5.0, -7.0)))
        {
            crescent.add(&shifted);
        }
        brush.clip(crescent.done().as_ref(), FillRule::EvenOdd);
        let mut everywhere = Shape::new();
        everywhere.square(200.0);
        brush.fill(everywhere.done().as_ref(), dim(self.outfit.head));
        self.marks(brush, patches, dim);
        brush.restore(kept);
    }

    fn marks(&self, brush: &mut Brush<'_>, patches: &[(Option<Path>, Rgb)], tone: fn(Rgb) -> Rgb) {
        let outfit = self.outfit;
        let masked = outfit.masked;
        let muzzle = self.turned.on_face(0.0, if masked { 14.0 } else { 9.0 });
        let (width, height) = if masked { (36.0, 30.0) } else { (40.0, 21.0) };
        if muzzle.seen > 0.02 {
            let narrow = lerp(0.6, 1.0, muzzle.seen);
            let x = muzzle.x - self.turned.sin * 5.0;
            if masked {
                let mut mask = Shape::new();
                mask.oval((x, muzzle.y - 3.0), (49.0 * narrow, 40.0));
                let color = mix(outfit.head, outfit.muzzle, 0.45);
                brush.fill(mask.done().as_ref(), tone(color));
            }
            let mut pale = Shape::new();
            pale.oval((x, muzzle.y), (width * narrow, height));
            brush.fill(pale.done().as_ref(), tone(outfit.muzzle));
        }
        for (patch, color) in patches {
            brush.fill_by(patch.as_ref(), tone(*color), FillRule::EvenOdd);
        }
        if let Some(stripes) = outfit.stripes {
            let mut lines = Shape::new();
            let mut line = |from: (f64, f64), to: (f64, f64)| {
                let from = self.turned.on_face(from.0, from.1);
                let to = self.turned.on_face(to.0, to.1);
                if to.seen > 0.05 {
                    lines.move_to((from.x, from.y));
                    lines.line_to((to.x, to.y));
                }
            };
            for (x, top, bottom) in [
                (-15.0, -72.0, -50.0),
                (0.0, -76.0, -46.0),
                (15.0, -72.0, -50.0),
            ] {
                line((x, top), (x, bottom));
            }
            for side in [-1.0, 1.0] {
                for y in [6.0, 17.0] {
                    line((side * 80.0, y - 2.0), (side * 62.0, y));
                }
            }
            brush.stroke(lines.done().as_ref(), tone(stripes), 5.0);
        }
    }

    fn near_ears(&self, brush: &mut Brush<'_>) {
        for (ear, color) in self.ears() {
            if ear.near <= 0.0 {
                continue;
            }
            let shrunk = (1.07 - 0.5 * ear.near - 0.45 * smooth(0.9, 1.0, ear.near)) as f32;
            let place = Transform::from_row(shrunk, 0.0, 0.0, shrunk, 0.0, (1.0 - shrunk) * 40.0);
            let mut outside = Shape::new();
            outside.square(300.0);
            if let Some(skull) = self
                .outline
                .path
                .clone()
                .and_then(|path| path.transform(place))
            {
                outside.add(&skull);
            }
            let kept = brush.save();
            brush.clip(outside.done().as_ref(), FillRule::EvenOdd);
            brush.fill(ear.sides.as_ref(), self.outfit.ink);
            ear_skin(brush, ear, color);
            brush.restore(kept);
        }
    }

    fn eyes(&self, brush: &mut Brush<'_>) {
        let pose = &self.stance.pose;
        let look_x = pose.look_x * self.stance.face + self.stance.glance.eyes_x;
        let look_y = pose.look_y + self.stance.glance.eyes_y;
        for side in [-1.0, 1.0] {
            let eye = self.turned.on_face(side * 38.5, -23.0);
            let seen = smooth(0.24, 0.48, eye.seen);
            if seen <= 0.02 {
                continue;
            }
            let wide = clamp(pose.eyes, 0.0, 1.2);
            let open = wide.min(1.0);
            let radius = 12.1 * pose.pupils;
            let inward = if eye.x == 0.0 { 0.0 } else { eye.x.signum() };
            let kept = brush.save();
            brush.translate(
                eye.x - inward * 7.0 * (1.0 - eye.seen.min(1.0))
                    + look_x * open * 0.9 * lerp(0.4, 1.0, eye.seen),
                eye.y + look_y * open + (1.0 - open) * if pose.lids > 0.0 { 3.5 } else { -1.0 },
            );
            brush.scale(eye.seen, lerp(0.8, 1.0, seen));
            brush.rotate(side * pose.slant * 0.3);
            self.eye(brush, open, wide, radius);
            brush.restore(kept);
        }
    }

    fn eye(&self, brush: &mut Brush<'_>, open: f64, wide: f64, radius: f64) {
        let pose = &self.stance.pose;
        let shut = -pose.lids * 7.4;
        let half = lerp(12.2, radius, open);
        let top = lerp(shut, -radius * 1.34 * wide.max(1.0), open.powf(0.7));
        let bottom = lerp(shut, radius * 1.34, smooth(0.0, 0.5, open));
        let mut lids = Shape::new();
        lids.move_to((-half, 0.0));
        lids.cubic_to((-half, top), (half, top), (half, 0.0));
        lids.cubic_to((half, bottom), (-half, bottom), (-half, 0.0));
        lids.close();
        let lids = lids.done();
        let color = if open > 0.5 {
            self.outfit.eye
        } else {
            mix(self.outfit.ink, self.outfit.eye, open * 2.0)
        };
        brush.fill(lids.as_ref(), self.outfit.eye);
        brush.stroke(lids.as_ref(), color, lerp(4.4, 0.6, open));
        let light = smooth(0.22, 0.5, open);
        if light <= 0.0 {
            return;
        }
        let size = pose.pupils;
        let mut big = Shape::new();
        big.disc(
            (-3.9 * size, (top * 0.75 + 4.6 * size).max(-3.9 * size)),
            3.8 * size * lerp(0.62, 1.0, smooth(0.3, 0.85, open)),
        );
        brush.set_alpha(light);
        brush.fill(big.done().as_ref(), WHITE);
        let mut small = Shape::new();
        small.disc((3.9 * size, 4.3 * size), 1.7 * size);
        brush.set_alpha(light * 0.8);
        brush.fill(small.done().as_ref(), WHITE);
        brush.set_alpha(1.0);
    }

    fn mouth(&self, brush: &mut Brush<'_>) {
        let pose = &self.stance.pose;
        let line = if self.outfit.dark_head {
            mix(self.outfit.ink, BLACK, 0.15)
        } else {
            self.outfit.ink
        };
        let pout = clamp(pose.pout, 0.0, 1.0);
        let open = pose.mouth;
        let lips = Lips::new(open, pout);
        let on = |x: f64, y: f64| self.turned.on_visible_face(x, y);
        if open > 0.01 {
            self.throat(brush, &lips, open, line);
        }
        if pose.tongue > 0.02 && open < 0.4 {
            let length = 17.0 * pose.tongue.min(1.0);
            let mut tongue = Shape::new();
            tongue.move_to(on(-6.6, 18.0));
            tongue.line_to(on(-6.6, 16.0 + length * 0.7));
            tongue.quad_to(on(-6.6, 18.0 + length), on(0.0, 18.0 + length));
            tongue.quad_to(on(6.6, 18.0 + length), on(6.6, 16.0 + length * 0.7));
            tongue.line_to(on(6.6, 18.0));
            tongue.close();
            let tongue = tongue.done();
            brush.fill(tongue.as_ref(), TONGUE);
            brush.stroke(tongue.as_ref(), NOSE_LINE, 2.0);
        }
        let mut smile = Shape::new();
        smile.move_to(on(0.0, 3.0));
        smile.line_to(on(0.0, lips.middle));
        smile.move_to(on(-lips.corner.0, lips.corner.1));
        smile.quad_to(on(-lips.cheek.0, lips.cheek.1), on(-lips.low.0, lips.low.1));
        smile.quad_to(on(0.0, lips.middle), on(lips.low.0, lips.low.1));
        smile.quad_to(
            on(lips.cheek.0, lips.cheek.1),
            on(lips.corner.0, lips.corner.1),
        );
        brush.stroke(smile.done().as_ref(), line, 3.8);
    }

    fn throat(&self, brush: &mut Brush<'_>, lips: &Lips, open: f64, line: Rgb) {
        let on = |x: f64, y: f64| self.turned.on_visible_face(x, y);
        let wide = lips.wide;
        let deep = 27.0 * open;
        let mut jaw = Shape::new();
        jaw.move_to(on(-wide, 17.6));
        jaw.quad_to(on(-wide * 0.8, 19.4), on(-lips.low.0, lips.low.1));
        jaw.quad_to(on(0.0, lips.middle), on(lips.low.0, lips.low.1));
        jaw.quad_to(on(wide * 0.8, 19.4), on(wide, 17.6));
        jaw.cubic_to(
            on(wide * 1.16, 17.6 + deep * 0.62),
            on(wide * 0.74, 18.0 + deep),
            on(0.0, 18.0 + deep),
        );
        jaw.cubic_to(
            on(-wide * 0.74, 18.0 + deep),
            on(-wide * 1.16, 17.6 + deep * 0.62),
            on(-wide, 17.6),
        );
        jaw.close();
        let jaw = jaw.done();
        brush.fill(jaw.as_ref(), THROAT);
        let kept = brush.save();
        brush.clip(jaw.as_ref(), FillRule::Winding);
        let tongue = self.turned.on_face(0.0, 19.0 + deep * 0.95);
        let mut inside = Shape::new();
        inside.oval(
            (tongue.x, tongue.y),
            (wide * 0.8 * tongue.seen.max(0.3), (deep * 0.38).max(1.0)),
        );
        brush.fill(inside.done().as_ref(), TONGUE);
        if open > 0.55 {
            let mut fangs = Shape::new();
            for side in [-1.0, 1.0] {
                fangs.push_polygon(&[
                    on(side * wide * 0.78, 17.5),
                    on(side * wide * 0.6, 25.5),
                    on(side * wide * 0.4, 17.5),
                ]);
            }
            brush.set_alpha(smooth(0.55, 0.75, open));
            brush.fill(fangs.done().as_ref(), WHITE);
        }
        brush.restore(kept);
        brush.stroke(
            jaw.as_ref(),
            line,
            lerp(1.0, 3.8, clamp(open * 5.0, 0.0, 1.0)),
        );
    }

    fn nose(&self, brush: &mut Brush<'_>) {
        let shown = smooth(-0.28, 0.02, self.turned.cos);
        if shown <= 0.02 {
            return;
        }
        let nose = self.turned.on_face(0.0, -4.3);
        let away = nose.x.hypot(nose.y);
        let far = self.outline.reach((nose.x, nose.y)) - 2.5;
        let kept_in = if away > far { far / away } else { 1.0 };
        let kept = brush.save();
        brush.translate(nose.x * kept_in, nose.y * kept_in);
        brush.scale(
            nose.seen.max(0.42) * shown,
            lerp(0.86, 1.0, clamp(nose.seen * 1.6, 0.0, 1.0)) * shown,
        );
        let mut shape = Shape::new();
        shape.move_to((-9.0, -4.1));
        shape.quad_to((0.0, -8.0), (9.0, -4.1));
        shape.quad_to((9.8, 3.2), (0.0, 8.2));
        shape.quad_to((-9.8, 3.2), (-9.0, -4.1));
        shape.close();
        let shape = shape.done();
        brush.fill(shape.as_ref(), NOSE);
        brush.stroke(shape.as_ref(), NOSE_LINE, 2.1);
        brush.restore(kept);
    }
}

struct Lips {
    wide: f64,
    corner: (f64, f64),
    cheek: (f64, f64),
    low: (f64, f64),
    middle: f64,
}

impl Lips {
    fn new(open: f64, pout: f64) -> Lips {
        let gape = smooth(0.0, 0.4, open);
        let wide = lerp(10.0, 16.5, gape) * (1.0 + (open - 0.8).max(0.0) * 0.22);
        let shut = |smile: f64, sulk: f64| lerp(smile, sulk, pout);
        Lips {
            wide,
            corner: (
                lerp(shut(34.0, 22.0), wide + 2.2, gape),
                lerp(shut(9.4, 25.7), 14.6, gape),
            ),
            cheek: (
                lerp(shut(31.5, 15.5), wide + 1.6, gape),
                lerp(shut(20.0, 21.2), 18.6, gape),
            ),
            low: (
                lerp(shut(17.5, 9.0), wide * 0.56, gape),
                lerp(shut(20.0, 19.5), 19.4, gape),
            ),
            middle: lerp(shut(17.5, 17.2), 15.6, gape),
        }
    }
}

fn ear_skin(brush: &mut Brush<'_>, ear: &Ear, color: Rgb) {
    let skin = ear.skin.as_ref();
    brush.stroke(skin, color, EAR_ROUND);
    brush.fill(skin, color);
    if ear.seen > 0.0 {
        let inner = ear.inner.as_ref();
        brush.set_alpha(ear.seen);
        brush.stroke(inner, PINK, 5.0);
        brush.fill(inner, PINK);
        brush.set_alpha(1.0);
    }
}
