use std::f64::consts::PI;

use resvg::tiny_skia::Path;

use super::brush::Shape;
use super::curve::lerp;

const CLOSE_ENOUGH: f64 = 0.2;
const SMALLEST: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Disc {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) r: f64,
}

#[derive(Debug, Clone, Copy)]
struct Link {
    from: Disc,
    to: Disc,
    left: (f64, f64),
    right: (f64, f64),
}

fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

impl Disc {
    fn away(self, other: Disc) -> f64 {
        length(self.x - other.x, self.y - other.y)
    }

    fn rim(self, (nx, ny): (f64, f64)) -> (f64, f64) {
        (self.x + nx * self.r, self.y + ny * self.r)
    }
}

impl Link {
    fn new(from: Disc, to: Disc) -> Link {
        let away = from.away(to).max(1e-9);
        let (ux, uy) = ((to.x - from.x) / away, (to.y - from.y) / away);
        let lean = ((from.r - to.r) / away).clamp(-1.0, 1.0);
        let aside = (1.0 - lean * lean).sqrt();
        Link {
            from,
            to,
            left: (ux * lean + uy * aside, uy * lean - ux * aside),
            right: (ux * lean - uy * aside, uy * lean + ux * aside),
        }
    }

    fn half_cap(&self) -> f64 {
        let (ux, uy) = (self.to.x - self.from.x, self.to.y - self.from.y);
        let along = ux * self.left.0 + uy * self.left.1;
        let aside = ux * self.left.1 - uy * self.left.0;
        aside.abs().atan2(along)
    }

    fn folds_into(&self, next: &Link) -> bool {
        let folded = |a: (f64, f64), b: (f64, f64)| a.0 * b.0 + a.1 * b.1 < 0.0;
        folded(self.left, next.left) || folded(self.right, next.right)
    }

    fn is_nested(&self) -> bool {
        self.from.away(self.to) <= (self.from.r - self.to.r).abs()
    }
}

fn is_straight(discs: &[Disc]) -> bool {
    let [first, between @ .., last] = discs else {
        return true;
    };
    let whole = first.away(*last).max(1e-9);
    between.iter().all(|disc| {
        let share = first.away(*disc) / whole;
        let x = lerp(first.x, last.x, share) - disc.x;
        let y = lerp(first.y, last.y, share) - disc.y;
        let gap = length(x, y);
        share <= 1.0 && gap + (lerp(first.r, last.r, share) - disc.r).abs() < CLOSE_ENOUGH
    })
}

fn links(discs: &[Disc]) -> Vec<Link> {
    let mut links = Vec::new();
    let mut left = discs;
    while let [first, _, ..] = left {
        let mut reach = 1;
        while left
            .get(..reach + 2)
            .is_some_and(|run| run.len() == reach + 2 && is_straight(run))
        {
            reach += 1;
        }
        let Some(last) = left.get(reach) else {
            break;
        };
        links.push(Link::new(*first, *last));
        left = left.get(reach..).unwrap_or_default();
    }
    links
}

fn side(shape: &mut Shape, at: Disc, before: (f64, f64), after: (f64, f64)) {
    let along = before.0 * after.0 + before.1 * after.1;
    let turn = before.0 * after.1 - before.1 * after.0;
    if along >= 0.0 && turn >= 0.0 {
        shape.arc((at.x, at.y), at.r, before, turn.atan2(along));
    } else {
        shape.line_to((at.x, at.y));
        shape.line_to(at.rim(after));
    }
}

fn run(shape: &mut Shape, links: &[Link]) {
    let (Some(first), Some(last)) = (links.first(), links.last()) else {
        return;
    };
    shape.move_to(first.from.rim(first.left));
    for (index, link) in links.iter().enumerate() {
        shape.line_to(link.to.rim(link.left));
        if let Some(next) = links.get(index + 1) {
            side(shape, link.to, link.left, next.left);
        }
    }
    let half = last.half_cap();
    shape.arc((last.to.x, last.to.y), last.to.r, last.left, 2.0 * half);
    for (index, link) in links.iter().enumerate().rev() {
        shape.line_to(link.from.rim(link.right));
        if let Some(next) = index.checked_sub(1).and_then(|index| links.get(index)) {
            side(shape, link.from, link.right, next.right);
        }
    }
    let half = PI - first.half_cap();
    shape.arc(
        (first.from.x, first.from.y),
        first.from.r,
        first.right,
        2.0 * half,
    );
    shape.close();
    for pair in links.windows(2) {
        if let [before, after] = pair
            && before.folds_into(after)
        {
            shape.disc((before.to.x, before.to.y), before.to.r);
        }
    }
}

pub(super) fn chain(shape: &mut Shape, discs: impl Iterator<Item = Disc>) {
    let discs: Vec<Disc> = discs.filter(|disc| disc.r > SMALLEST).collect();
    if let [disc] = discs.as_slice() {
        shape.disc((disc.x, disc.y), disc.r);
    }
    let links = links(&discs);
    for links in links.chunk_by(|a, b| a.is_nested() == b.is_nested()) {
        if links.first().is_some_and(Link::is_nested) {
            for link in links {
                let bigger = if link.from.r > link.to.r {
                    link.from
                } else {
                    link.to
                };
                shape.disc((bigger.x, bigger.y), bigger.r);
            }
        } else {
            run(shape, links);
        }
    }
}

pub(super) fn outline(discs: impl Iterator<Item = Disc>) -> Option<Path> {
    let mut shape = Shape::new();
    chain(&mut shape, discs);
    shape.done()
}
