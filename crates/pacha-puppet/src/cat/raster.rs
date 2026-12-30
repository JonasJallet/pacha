use std::cmp::Ordering;

use resvg::tiny_skia::{FillRule, Path, PathSegment, Pixmap, Point, Transform};

use super::brush::Rgb;

const SMOOTH: f32 = 0.16;
const SPAN: usize = 8;
const MOST_STEPS: f32 = 24.0;
const FULL: u16 = 256;
const WHOLE: f32 = 8_388_608.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Frame {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Clip {
    frame: Frame,
    cover: Vec<f32>,
}

#[derive(Debug, Default)]
pub(super) struct Raster {
    cells: Vec<f32>,
    frame: Frame,
}

fn lerp(from: Point, to: Point, t: f32) -> Point {
    Point::from_xy(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
}

fn bend(a: Point, b: Point, c: Point) -> f32 {
    let (x, y) = (a.x - 2.0 * b.x + c.x, a.y - 2.0 * b.y + c.y);
    (x * x + y * y).sqrt()
}

fn steps(bend: f32) -> u16 {
    1 + (bend / SMOOTH).sqrt().min(MOST_STEPS) as u16
}

fn flatten(path: &Path, at: Transform, mut line: impl FnMut(Point, Point)) {
    let map = |mut point: Point| {
        at.map_point(&mut point);
        point
    };
    let mut first = Point::zero();
    let mut here = Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(to) => {
                line(here, first);
                first = map(to);
                here = first;
            }
            PathSegment::LineTo(to) => {
                let to = map(to);
                line(here, to);
                here = to;
            }
            PathSegment::QuadTo(by, to) => {
                let (from, by, to) = (here, map(by), map(to));
                let count = steps(bend(from, by, to) / 4.0);
                for step in 1..=count {
                    let t = f32::from(step) / f32::from(count);
                    let next = lerp(lerp(from, by, t), lerp(by, to, t), t);
                    line(here, next);
                    here = next;
                }
            }
            PathSegment::CubicTo(by, then, to) => {
                let (from, by, then, to) = (here, map(by), map(then), map(to));
                let count = steps(bend(from, by, then).max(bend(by, then, to)) * 0.75);
                for step in 1..=count {
                    let t = f32::from(step) / f32::from(count);
                    let (a, b, c) = (lerp(from, by, t), lerp(by, then, t), lerp(then, to, t));
                    let next = lerp(lerp(a, b, t), lerp(b, c, t), t);
                    line(here, next);
                    here = next;
                }
            }
            PathSegment::Close => {
                line(here, first);
                here = first;
            }
        }
    }
    line(here, first);
}

impl Frame {
    fn around(path: &Path, at: Transform, width: u32, height: u32) -> Option<Frame> {
        let bounds = path.bounds().transform(at)?;
        let within = |value: f32, most: u32| value.clamp(0.0, most as f32) as usize;
        let left = within(bounds.left().floor(), width);
        let top = within(bounds.top().floor(), height);
        let right = within(bounds.right().ceil(), width);
        let bottom = within(bounds.bottom().ceil(), height);
        (right > left && bottom > top).then(|| Frame {
            left,
            top,
            width: right - left,
            height: bottom - top,
        })
    }

    fn within(self, other: Frame) -> Option<Frame> {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = (self.left + self.width).min(other.left + other.width);
        let bottom = (self.top + self.height).min(other.top + other.height);
        (right > left && bottom > top).then(|| Frame {
            left,
            top,
            width: right - left,
            height: bottom - top,
        })
    }

    fn stride(&self) -> usize {
        self.width + 2
    }
}

fn add(row: &mut [f32], index: i32, value: f32) {
    if let Some(cell) = row.get_mut(index as usize) {
        *cell += value;
    }
}

fn cross(row: &mut [f32], from: f32, to: f32, share: f32) {
    let (left, right) = if from < to { (from, to) } else { (to, from) };
    let start = left as i32;
    let whole = right as i32;
    let end = whole + i32::from(right > whole as f32);
    let first = start as f32;
    if end <= start + 1 {
        let middle = f32::midpoint(left, right) - first;
        if let Some([cell, next]) = row.get_mut(start as usize..start as usize + 2) {
            *cell += share * (1.0 - middle);
            *next += share * middle;
        }
        return;
    }
    let slope = 1.0 / (right - left);
    let entering = 1.0 - (left - first);
    let leaving = right - end as f32 + 1.0;
    let head = 0.5 * slope * entering * entering;
    let tail = 0.5 * slope * leaving * leaving;
    add(row, start, share * head);
    if end == start + 2 {
        add(row, start + 1, share * (1.0 - head - tail));
    } else {
        let second = slope * (entering + 0.5);
        add(row, start + 1, share * (second - head));
        for index in start + 2..end - 1 {
            add(row, index, share * slope);
        }
        let before = second + (end - start - 3) as f32 * slope;
        add(row, end - 1, share * (1.0 - before - tail));
    }
    add(row, end, share * tail);
}

impl Raster {
    fn trace(&mut self, path: &Path, at: Transform, frame: Frame) {
        let stride = frame.stride();
        self.frame = frame;
        self.cells.clear();
        self.cells.resize(stride * frame.height, 0.0);
        let (left, top) = (frame.left as f32, frame.top as f32);
        let (wide, high) = (frame.width as f32, frame.height as f32);
        flatten(path, at, |from, to| {
            let (way, from, to) = match from.y.total_cmp(&to.y) {
                Ordering::Less => (1.0, from, to),
                Ordering::Equal => return,
                Ordering::Greater => (-1.0, to, from),
            };
            let slope = (to.x - from.x) / (to.y - from.y);
            let start = (from.y - top).max(0.0);
            let end = (to.y - top).min(high);
            if start >= end {
                return;
            }
            let mut y = start;
            let mut x = from.x - left + (y - (from.y - top)) * slope;
            let first = start as i32;
            let rows = self.cells.chunks_exact_mut(stride);
            for (row, below) in rows.skip(first as usize).zip(first + 1..) {
                let next = end.min(below as f32);
                let tall = next - y;
                let reached = x + slope * tall;
                cross(
                    row,
                    x.clamp(0.0, wide),
                    reached.clamp(0.0, wide),
                    way * tall,
                );
                (x, y) = (reached, next);
                if y >= end {
                    break;
                }
            }
        });
    }

    pub(super) fn clip(
        &mut self,
        path: Option<&Path>,
        rule: FillRule,
        at: Transform,
        within: Option<&Clip>,
        (width, height): (u32, u32),
    ) -> Clip {
        let whole = Frame {
            width: width as usize,
            height: height as usize,
            ..Frame::default()
        };
        let room = within.map_or(whole, |clip| clip.frame);
        let framed = path.and_then(|path| {
            let frame = Frame::around(path, at, width, height)?;
            Some((path, frame.within(room)?))
        });
        let Some((path, frame)) = framed else {
            return Clip::default();
        };
        self.trace(path, at, frame);
        let mut cover = vec![0.0; frame.width * frame.height];
        let rows = cover.chunks_exact_mut(frame.width);
        let cells = self.cells.chunks_exact(frame.stride());
        for ((row, cells), y) in rows.zip(cells).zip(frame.top..) {
            let mut sum = 0.0;
            for (cover, cell) in row.iter_mut().zip(cells) {
                sum += cell;
                *cover = sum;
            }
            rule_over(row, rule);
            if let Some(clip) = within {
                for (cover, kept) in row.iter_mut().zip(clip.row(frame.left, y)) {
                    *cover *= kept;
                }
            }
        }
        Clip { frame, cover }
    }

    pub(super) fn fill(
        &mut self,
        pixmap: &mut Pixmap,
        path: &Path,
        (rule, at): (FillRule, Transform),
        clip: Option<&Clip>,
        ([r, g, b], alpha): (Rgb, f32),
    ) {
        let (width, height) = (pixmap.width(), pixmap.height());
        let framed = Frame::around(path, at, width, height).and_then(|frame| match clip {
            Some(clip) => frame.within(clip.frame),
            None => Some(frame),
        });
        let Some(frame) = framed else {
            return;
        };
        self.trace(path, at, frame);
        let paint = Paint {
            whole: [r, g, b, 255],
            rule,
            alpha,
        };
        let line = width as usize;
        let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
        let rows = pixels.chunks_exact_mut(line).skip(frame.top);
        let cells = self.cells.chunks_exact(frame.stride());
        for ((row, cells), y) in rows.zip(cells).zip(frame.top..) {
            let row = row.get_mut(frame.left..frame.left + frame.width);
            let kept = clip.map(|clip| clip.row(frame.left, y));
            paint.lay_row(row.unwrap_or_default(), cells, kept);
        }
    }
}

struct Paint {
    whole: [u8; 4],
    rule: FillRule,
    alpha: f32,
}

impl Paint {
    fn lay_row(&self, pixels: &mut [[u8; 4]], cells: &[f32], kept: Option<&[f32]>) {
        let mut kept = kept.map(|kept| kept.chunks(SPAN));
        let mut sum = 0.0;
        for (pixels, cells) in pixels.chunks_mut(SPAN).zip(cells.chunks(SPAN)) {
            let kept = kept.as_mut().map(|kept| kept.next().unwrap_or_default());
            let even = cells.iter().fold(0, |all, cell| all | cell.to_bits()) == 0;
            if even {
                match (parts(covered(sum, self.rule) * self.alpha), kept) {
                    (0, _) => continue,
                    (FULL, None) => {
                        pixels.fill(self.whole);
                        continue;
                    }
                    _ => {}
                }
            }
            let mut covers = [0.0; SPAN];
            for (cover, cell) in covers.iter_mut().zip(cells) {
                sum += cell;
                *cover = sum;
            }
            rule_over(&mut covers, self.rule);
            for cover in &mut covers {
                *cover *= self.alpha;
            }
            for (cover, kept) in covers.iter_mut().zip(kept.unwrap_or_default()) {
                *cover *= kept;
            }
            let mut shares = [0; SPAN];
            for (share, cover) in shares.iter_mut().zip(&covers) {
                *share = parts(*cover);
            }
            self.lay(pixels, &shares);
        }
    }

    fn lay(&self, pixels: &mut [[u8; 4]], shares: &[u16; SPAN]) {
        for (pixel, share) in pixels.iter_mut().zip(shares) {
            for (under, over) in pixel.iter_mut().zip(self.whole) {
                let mixed = u16::from(over) * share + u16::from(*under) * (FULL - share);
                *under = ((mixed + FULL / 2) >> 8) as u8;
            }
        }
    }
}

fn rule_over(sums: &mut [f32], rule: FillRule) {
    match rule {
        FillRule::Winding => {
            for sum in sums {
                *sum = covered(*sum, FillRule::Winding);
            }
        }
        FillRule::EvenOdd => {
            for sum in sums {
                *sum = covered(*sum, FillRule::EvenOdd);
            }
        }
    }
}

fn covered(sum: f32, rule: FillRule) -> f32 {
    match rule {
        FillRule::Winding => {
            let sum = sum.abs();
            if sum < 1.0 { sum } else { 1.0 }
        }
        FillRule::EvenOdd => {
            let sum = sum.abs();
            let pairs = (sum / 2.0) as i32;
            1.0 - (sum - 2.0 * pairs as f32 - 1.0).abs()
        }
    }
}

fn parts(share: f32) -> u16 {
    (share * f32::from(FULL) + WHOLE).to_bits() as u16
}

impl Clip {
    fn row(&self, left: usize, y: usize) -> &[f32] {
        let across = left.saturating_sub(self.frame.left);
        let start = y.saturating_sub(self.frame.top) * self.frame.width;
        self.cover
            .get(start + across..start + self.frame.width)
            .unwrap_or_default()
    }
}
