use std::f64::consts::PI;

use resvg::tiny_skia::{FillRule, Path, Pixmap, Transform};

use super::brush::{Brush, Rgb, Shape, WHITE};
use super::chain::{Disc, outline};
use super::curve::{clamp, lerp, smooth};
use super::face::Head;
use super::outfit::{Outfit, mix};
use super::pose::Paw;
use super::skeleton::{Bone, Dot, Leg, SPINE, Skeleton};
use super::{Cat, Stance, effects};

pub(super) const EDGE: f64 = 12.0;
pub(super) const LINE: f64 = 5.0;
const PAD: Rgb = [0xee, 0x8e, 0x9e];
const TAIL_LINKS: f64 = 34.0;
const OUT_OF_REACH: f64 = 75.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

pub fn draw(pixmap: &mut Pixmap, cat: &Cat, outfit: &Outfit, view: View) {
    let mut brush = Brush::new(pixmap);
    brush.translate(view.x, view.y);
    brush.scale(view.scale, view.scale);
    let skeleton = Skeleton::new(cat.stance());
    let kept = brush.save();
    let squash = cat.stance().pose.squash;
    brush.scale(1.0 / squash.sqrt(), squash);
    Painter::new(cat.stance(), outfit, &skeleton).draw(&mut brush);
    brush.restore(kept);
    effects::draw(&mut brush, cat, &skeleton);
}

pub(super) fn draw_head(pixmap: &mut Pixmap, stance: &Stance, outfit: &Outfit, at: Transform) {
    let mut brush = Brush::new(pixmap);
    brush.set_place(at);
    let skeleton = Skeleton::new(stance);
    let head = Head::new(stance, outfit, &skeleton);
    head.edge(&mut brush, EDGE, WHITE);
    head.draw(&mut brush);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coat {
    Both,
    Line,
    Inside,
}

#[derive(Debug, Clone, Copy)]
struct Part {
    color: Rgb,
    from: f64,
    to: f64,
    ramp: f64,
}

struct Painter<'a> {
    stance: &'a Stance,
    outfit: &'a Outfit,
    skeleton: &'a Skeleton,
    legs: [&'a Leg; 4],
    head: Head<'a>,
}

#[derive(Debug, Clone, Copy)]
struct Over {
    dot: Dot,
    share: f64,
}

fn limb(brush: &mut Brush<'_>, dots: &[Dot], color: Rgb, grown: impl Fn(&Dot) -> f64) {
    brush.fill(shape_of(dots, grown).as_ref(), color);
}

fn shape_of(dots: &[Dot], grown: impl Fn(&Dot) -> f64) -> Option<Path> {
    outline(dots.iter().map(|dot| Disc {
        x: dot.x,
        y: dot.y,
        r: dot.r + grown(dot),
    }))
}

fn plain(_: &Dot) -> f64 {
    0.0
}

fn line(_: &Dot) -> f64 {
    LINE
}

impl<'a> Painter<'a> {
    fn new(stance: &'a Stance, outfit: &'a Outfit, skeleton: &'a Skeleton) -> Painter<'a> {
        let mut legs = skeleton.legs.each_ref();
        legs.sort_by(|a, b| a.z.total_cmp(&b.z));
        Painter {
            stance,
            outfit,
            legs,
            head: Head::new(stance, outfit, skeleton),
            skeleton,
        }
    }

    fn draw(&self, brush: &mut Brush<'_>) {
        self.edge(brush);
        let head_first = self.skeleton.frame.across < 0.0;
        self.tail(brush, false);
        for leg in self.legs.iter().filter(|leg| leg.z < 7.0) {
            self.leg(brush, leg, 0.0);
        }
        self.body(brush);
        if head_first {
            self.head.draw(brush);
            self.back_over_head(brush);
        }
        for leg in self.legs {
            if leg.z >= 7.0 {
                self.leg(brush, leg, 0.0);
            } else if leg.z > 0.0 {
                self.leg(brush, leg, 1.0 - smooth(0.0, 7.0, leg.z) * 0.9);
            }
        }
        self.tail(brush, true);
        if !head_first {
            self.head.draw(brush);
            self.paws_over_head(brush);
        }
    }

    fn edge(&self, brush: &mut Brush<'_>) {
        let grown = |_: &Dot| EDGE;
        limb(brush, &self.skeleton.tail, WHITE, grown);
        self.curl_heart(brush);
        for leg in self.legs {
            limb(brush, &leg.dots, WHITE, grown);
        }
        limb(brush, &self.skeleton.body, WHITE, grown);
        self.head.edge(brush, EDGE, WHITE);
    }

    fn curl_heart(&self, brush: &mut Brush<'_>) {
        let tail = &self.skeleton.tail;
        let end = tail.get(14..).unwrap_or_default();
        let count = end.len().max(1) as f64;
        let x = end.iter().map(|dot| dot.x).sum::<f64>() / count;
        let y = end.iter().map(|dot| dot.y).sum::<f64>() / count;
        let gap = tail
            .iter()
            .map(|dot| (dot.x - x).hypot(dot.y - y) - dot.r - EDGE)
            .fold(1e9, f64::min);
        if gap > -4.0 {
            let mut heart = Shape::new();
            heart.disc((x, y), (gap + 5.0) * smooth(9.0, 3.0, gap));
            brush.fill(heart.done().as_ref(), WHITE);
        }
    }

    fn tail(&self, brush: &mut Brush<'_>, front: bool) {
        let tail = &self.skeleton.tail;
        let mut start = 0;
        for run in tail.chunk_by(|a, b| (a.z > 10.0) == (b.z > 10.0)) {
            let end = start + run.len();
            if run.first().is_some_and(|dot| (dot.z > 10.0) == front) {
                self.tail_run(brush, start, end, front);
            }
            start = end;
        }
    }

    fn tail_run(&self, brush: &mut Brush<'_>, start: usize, end: usize, front: bool) {
        let outfit = self.outfit;
        let tail = |from: usize, to: usize| {
            self.skeleton
                .tail
                .get(from..to.max(from))
                .unwrap_or_default()
        };
        let ink = outfit.ink;
        let first = start as f64 / TAIL_LINKS;
        limb(brush, tail(start, end), ink, |dot| {
            if front && start > 0 {
                LINE * smooth(first, first + 0.1, dot.u)
            } else {
                LINE
            }
        });
        let under = start.saturating_sub(if front { 2 } else { 0 });
        let change = outfit
            .tip
            .map_or(usize::MAX, |tip| (tip.from * TAIL_LINKS).round() as usize);
        let tip = outfit.tip.map_or(outfit.tail, |tip| tip.color);
        limb(brush, tail(under, end.min(change)), outfit.tail, plain);
        if end > change {
            limb(brush, tail(under.max(change), end), tip, plain);
        }
        if start < 18 && end > 24 {
            limb(brush, tail(19, end), ink, |dot| {
                LINE * smooth(0.56, 0.7, dot.u) - if dot.u < 0.56 { 1.0 } else { 0.0 }
            });
            let again = if outfit.tip.is_some() { change } else { 0 };
            limb(brush, tail(again.max(19), end), tip, plain);
            if outfit.tip.is_some() && change > 19 {
                limb(brush, tail(19, change), outfit.tail, plain);
            }
        }
        let Some(stripes) = outfit.stripes else {
            return;
        };
        for index in [9, 15, 21, 27] {
            let [dot, next] = tail(index, index + 2) else {
                continue;
            };
            if index < start || index + 1 >= end {
                continue;
            }
            let (dx, dy) = (next.x - dot.x, next.y - dot.y);
            let length = dx.hypot(dy).max(1e-9);
            let (dx, dy) = (dx / length, dy / length);
            let mut stripe = Shape::new();
            stripe.move_to((dot.x - dy * 9.0, dot.y + dx * 9.0));
            stripe.line_to((dot.x + dy * 2.0, dot.y - dx * 2.0));
            brush.stroke(stripe.done().as_ref(), stripes, 5.0);
        }
    }

    fn part(&self, brush: &mut Brush<'_>, leg: &Leg, part: Part, coat: Coat) {
        let dots: Vec<Dot> = leg
            .dots
            .iter()
            .filter(|dot| dot.u >= part.from && dot.u <= part.to)
            .copied()
            .collect();
        if coat != Coat::Inside {
            limb(brush, &dots, self.outfit.ink, |dot| {
                let share = smooth(part.from + 0.02, part.from + part.ramp, dot.u);
                LINE * share - 1.5 * (1.0 - share)
            });
        }
        if coat != Coat::Line {
            limb(brush, &dots, part.color, plain);
        }
    }

    fn thigh(&self, brush: &mut Brush<'_>, leg: &Leg, color: Rgb, ramp: f64, up: f64) {
        let lean = -self.skeleton.frame.along * up;
        let line: Vec<Dot> = leg
            .dots
            .iter()
            .map(|dot| {
                let left = 1.0 - smooth(0.0, ramp, dot.u);
                Dot {
                    x: dot.x + lean * left * LINE * 1.25,
                    y: dot.y - left * LINE * 0.3 * up,
                    r: dot.r + LINE * (1.0 - left) - left * 1.5,
                    ..*dot
                }
            })
            .collect();
        limb(brush, &line, self.outfit.ink, plain);
        limb(brush, &leg.dots, color, plain);
    }

    fn shade(leg: &Leg) -> f64 {
        clamp((6.0 - leg.z + leg.roll * 44.0) / 16.0, 0.0, 1.0)
    }

    fn color(&self, leg: &Leg) -> Rgb {
        mix(self.outfit.leg, self.outfit.leg_shade, Self::shade(leg))
    }

    fn leg(&self, brush: &mut Brush<'_>, leg: &Leg, from: f64) {
        let color = self.color(leg);
        let part = |from: f64, to: f64, ramp: f64| Part {
            color,
            from,
            to,
            ramp,
        };
        if leg.paw.is_fore() {
            let up = smooth(60.0, 120.0, leg.height);
            let ramp = if from > 0.0 {
                0.12
            } else {
                lerp(0.34, 0.18, up)
            };
            let start = from.max(lerp(0.16, 0.13, up));
            self.part(brush, leg, part(start, 1.0, ramp), Coat::Both);
        } else {
            let raised = smooth(20.0, 46.0, leg.height);
            let up = raised.max(smooth(0.0, 0.3, leg.roll)) * leg.sit;
            if from < 0.3 {
                if up > 0.0 {
                    self.thigh(brush, leg, color, lerp(0.5, 0.3, up), up);
                } else {
                    self.part(brush, leg, part(from, 0.62, 0.5), Coat::Both);
                }
                if leg.paw.is_near() {
                    self.haunch(brush, leg, 1.0 - up);
                }
            }
            let front = smooth(0.42, 0.2, self.stance.face.abs()) * leg.sit * (1.0 - raised);
            let start = from.max(lerp(0.5, 0.72, front));
            self.part(
                brush,
                leg,
                part(start, 1.0, lerp(0.2, 0.05, front)),
                Coat::Both,
            );
        }
        self.sock(brush, leg, color, from);
    }

    fn raised(&self, brush: &mut Brush<'_>, leg: &Leg, coat: Coat) {
        let color = self.color(leg);
        if leg.paw.is_fore() {
            let elbow = if leg.paw.is_near() {
                self.stance.pose.elbow * smooth(85.0, 135.0, leg.height)
            } else {
                0.0
            };
            let hidden = if !leg.paw.is_near() && self.stance.pose.belly > -0.9 {
                0.42
            } else {
                0.0
            };
            let from = lerp(0.1, 0.3, elbow)
                .max(lerp(0.72, 0.1, smooth(62.0, 104.0, leg.height)))
                .max(hidden);
            let part = Part {
                color,
                from,
                to: 1.0,
                ramp: lerp(0.2, 0.14, elbow),
            };
            self.part(brush, leg, part, coat);
        } else {
            self.thigh(brush, leg, color, 0.3, 1.0);
        }
        self.sock(brush, leg, color, 0.0);
    }

    fn sock(&self, brush: &mut Brush<'_>, leg: &Leg, color: Rgb, from: f64) {
        let outfit = self.outfit;
        let fore = leg.paw.is_fore();
        let after = |from: f64| -> Vec<Dot> {
            let dots = leg.dots.iter();
            dots.filter(|dot| dot.u > from).copied().collect()
        };
        if let Some(shade) = outfit.sleeve {
            let paw = mix(outfit.paw, shade, Self::shade(leg));
            let steps = if fore {
                [(0.4, 0.3), (0.5, 0.62), (0.6, 1.0)]
            } else {
                [(0.62, 0.35), (0.7, 0.7), (0.78, 1.0)]
            };
            for (from, share) in steps {
                limb(brush, &after(from), mix(color, paw, share), plain);
            }
        } else if outfit.paw != outfit.leg {
            let paw = mix(outfit.paw, outfit.leg_shade, Self::shade(leg) * 0.35);
            limb(brush, &after(if fore { 0.72 } else { 0.74 }), paw, plain);
        }
        self.leg_stripes(brush, leg, from);
        self.toes(brush, leg);
        self.pads(brush, leg);
    }

    fn leg_stripes(&self, brush: &mut Brush<'_>, leg: &Leg, from: f64) {
        let face = self.stance.face;
        let side = smooth(0.3, 0.6, face.abs());
        let Some(stripes) = self.outfit.stripes.filter(|_| side > 0.02) else {
            return;
        };
        let places = if leg.paw.is_fore() {
            [0.42, 0.58]
        } else {
            [0.3, 0.42]
        };
        for place in places.into_iter().filter(|place| *place > from) {
            if let Some(dot) = leg.dots.iter().find(|dot| dot.u >= place) {
                let reach = dot.r * face;
                let mut stripe = Shape::new();
                stripe.move_to((dot.x - reach + 2.0 * face, dot.y));
                stripe.line_to((dot.x - reach * 0.1, dot.y + 1.0));
                brush.stroke(stripe.done().as_ref(), stripes, 4.0 * side);
            }
        }
    }

    fn toes(&self, brush: &mut Brush<'_>, leg: &Leg) {
        let flat = 1.0 - smooth(20.0, 46.0, leg.height);
        if flat <= 0.02 {
            return;
        }
        let ahead = -self.stance.face * 4.0;
        let mut toes = Shape::new();
        for x in [-4.5, 4.5] {
            toes.move_to((leg.foot.x + x + ahead, leg.foot.y + 6.5));
            toes.line_to((leg.foot.x + x + ahead, leg.foot.y + 12.5));
        }
        brush.set_alpha(flat);
        brush.stroke(toes.done().as_ref(), self.outfit.ink, 3.2);
        brush.set_alpha(1.0);
    }

    fn pads(&self, brush: &mut Brush<'_>, leg: &Leg) {
        let pose = &self.stance.pose;
        let (shown, size) = match leg.paw {
            Paw::NearFore => (pose.near_pad, 1.0 + pose.near_big),
            Paw::FarFore => (pose.far_pad, 1.0),
            Paw::NearHind | Paw::FarHind => return,
        };
        if shown <= 0.02 {
            return;
        }
        let Dot { x, y, .. } = leg.foot;
        let mut pads = Shape::new();
        pads.oval((x, y + 3.5 * size), (6.4 * size, 5.0 * size));
        for (across, down) in [(-8.0, -3.5), (-2.8, -7.4), (3.0, -7.4), (8.2, -3.5)] {
            pads.disc((x + across * size, y + down * size), 2.6 * size);
        }
        brush.set_alpha(clamp(shown, 0.0, 1.0));
        brush.fill(pads.done().as_ref(), PAD);
        brush.set_alpha(1.0);
    }

    fn haunch(&self, brush: &mut Brush<'_>, leg: &Leg, low: f64) {
        let shown = low * leg.sit * smooth(0.25, 0.7, self.stance.face.abs());
        let (Some(root), Some(knee)) = (leg.dots.get(4), leg.dots.get(18)) else {
            return;
        };
        if shown < 0.03 {
            return;
        }
        let side = if self.stance.face < 0.0 { -1.0 } else { 1.0 };
        let radius = root.r + 1.0;
        let (x, y) = (lerp(root.x, knee.x, 0.35), lerp(root.y, knee.y, 0.2));
        let at = |step: i32, out: f64| {
            let t = f64::from(step) / 22.0;
            let (sin, cos) = lerp(176.0, 305.0, t).to_radians().sin_cos();
            let thick = 2.4 * shown * (PI * t).sin().max(0.0).powf(0.6) * out;
            (
                x + cos * side * (radius * 1.12 + thick),
                y + sin * (radius + thick),
            )
        };
        let points: Vec<(f64, f64)> = (0..=22)
            .map(|step| at(step, 1.0))
            .chain((0..=22).rev().map(|step| at(step, -1.0)))
            .collect();
        brush.fill(Shape::polygon(&points).as_ref(), self.outfit.ink);
    }

    fn body(&self, brush: &mut Brush<'_>) {
        limb(brush, &self.skeleton.body, self.outfit.ink, line);
        self.fur(brush);
    }

    fn back_over_head(&self, brush: &mut Brush<'_>) {
        let head = self.skeleton.head;
        let over: Vec<Over> = self
            .skeleton
            .spine
            .iter()
            .map(|bone| {
                let share = smooth(4.0, 34.0, bone.dot.z - head.z);
                Over {
                    dot: Dot {
                        r: bone.dot.r * share,
                        ..bone.dot
                    },
                    share,
                }
            })
            .filter(|over| {
                over.share > 0.02
                    && (over.dot.x - head.x).hypot(over.dot.y - head.y) < over.dot.r + 72.0
            })
            .collect();
        if over.is_empty() {
            return;
        }
        let kept = brush.save();
        self.head.clip_around(brush, 1.07);
        let line: Vec<Dot> = over
            .iter()
            .map(|over| Dot {
                r: over.dot.r + LINE * (over.share * 3.0).min(1.0),
                ..over.dot
            })
            .collect();
        limb(brush, &line, self.outfit.ink, plain);
        brush.restore(kept);
        let kept = brush.save();
        let inside: Vec<Dot> = over.iter().map(|over| over.dot).collect();
        brush.clip(shape_of(&inside, plain).as_ref(), FillRule::Winding);
        self.fur(brush);
        brush.restore(kept);
    }

    fn behind_the_head(&self, leg: &Leg) -> f64 {
        let pose = &self.stance.pose;
        (pose.head_f - pose.foot(leg.paw).f) * self.skeleton.frame.across
    }

    fn paws_over_head(&self, brush: &mut Brush<'_>) {
        let chin = self.skeleton.head.y + 60.0;
        for leg in self.legs {
            let top = leg.dots.iter().map(|dot| dot.y).fold(f64::MAX, f64::min);
            if leg.paw == Paw::FarHind || leg.height <= 62.0 || top - 15.0 >= chin {
                continue;
            }
            if leg.paw == Paw::NearHind && self.behind_the_head(leg) > OUT_OF_REACH {
                continue;
            }
            if leg.paw.is_near() {
                self.raised(brush, leg, Coat::Both);
                continue;
            }
            for (coat, grown) in [(Coat::Line, 1.07), (Coat::Inside, 1.11)] {
                let kept = brush.save();
                self.head.clip_around(brush, grown);
                self.raised(brush, leg, coat);
                brush.restore(kept);
            }
        }
    }

    fn around(&self, u: f64) -> (Bone, f64, f64) {
        let index = (u * SPINE as f64).round() as usize;
        let bone = |index: usize| {
            self.skeleton
                .spine
                .get(index.min(SPINE))
                .copied()
                .unwrap_or_default()
        };
        let (before, after) = (bone(index.saturating_sub(1)), bone(index + 1));
        let (along, up) = (after.f - before.f, after.y - before.y);
        let length = along.hypot(up);
        let length = if length == 0.0 { 1.0 } else { length };
        (bone(index), along / length, up / length)
    }

    fn fur(&self, brush: &mut Brush<'_>) {
        let outfit = self.outfit;
        let body = &self.skeleton.body;
        let inside = shape_of(body, plain);
        brush.fill(inside.as_ref(), outfit.shade);
        let kept = brush.save();
        brush.clip(inside.as_ref(), FillRule::Winding);
        let place = brush.place();
        brush.translate(7.0, -9.0);
        limb(brush, body, outfit.body, |_| -2.0);
        brush.set_place(place);
        if let Some(back) = outfit.back {
            let out = 0.96 + 0.9 * (1.0 - self.stance.pose.belly.abs().min(1.0));
            self.patch(brush, 0.3, out, (27.0, 40.0), back);
        }
        if let Some(flank) = outfit.flank {
            self.patch(brush, 0.1, 0.1, (15.0, 25.0), flank);
        }
        if let (Some(bib), Some(bone)) = (outfit.bib, self.skeleton.spine.get(20)) {
            let x = bone.dot.x - self.skeleton.frame.along * 26.0;
            let mut shape = Shape::new();
            shape.oval((x, bone.dot.y + 8.0), (24.0, 36.0));
            brush.fill(shape.done().as_ref(), bib);
        }
        if let Some(stripes) = outfit.stripes {
            self.body_stripes(brush, stripes);
        }
        brush.restore(kept);
    }

    fn patch(&self, brush: &mut Brush<'_>, u: f64, out: f64, size: (f64, f64), color: Rgb) {
        let frame = &self.skeleton.frame;
        let (bone, along, up) = self.around(u);
        let upside = if self.stance.pose.belly > 0.0 {
            -1.0
        } else {
            1.0
        };
        let (nf, ny) = (-up * upside, along * upside);
        let z = nf * frame.across;
        let shown = smooth(-0.92, -0.3, z);
        if shown <= 0.04 {
            return;
        }
        let dot = bone.dot;
        let at = frame.dot(
            bone.f + nf * dot.r * out,
            bone.y + ny * dot.r * out,
            0.0,
            0.0,
        );
        let aside = (at.x - dot.x).signum() * dot.r * out * nf.abs();
        let x = lerp(at.x, dot.x + aside, clamp(-z * 1.4, 0.0, 1.0));
        let kept = brush.save();
        brush.translate(x, at.y);
        brush.rotate((-up).atan2(-along * frame.along));
        let mut shape = Shape::new();
        shape.oval((0.0, 0.0), (size.1 * lerp(0.6, 1.0, shown), size.0 * shown));
        brush.fill(shape.done().as_ref(), color);
        brush.restore(kept);
    }

    fn body_stripes(&self, brush: &mut Brush<'_>, color: Rgb) {
        let frame = &self.skeleton.frame;
        for u in [0.12, 0.36, 0.6, 0.82] {
            let (bone, along, up) = self.around(u);
            let (nf, ny) = (-up, along);
            if nf * frame.across < -0.8 {
                continue;
            }
            let at = |out: f64| {
                let reach = bone.dot.r * out;
                let dot = frame.dot(bone.f + nf * reach, bone.y + ny * reach, 0.0, 0.0);
                (dot.x, dot.y)
            };
            let mut stripe = Shape::new();
            stripe.move_to(at(1.05));
            stripe.line_to(at(0.42));
            brush.stroke(stripe.done().as_ref(), color, 7.0);
        }
    }
}
