use resvg::tiny_skia::{Pixmap, Transform};

use super::paint::draw_head;
use super::pose::{Pose, SIT};
use super::skeleton::Skeleton;
use super::{Act, Cat, Glance, Outfit, Stance};

const PROBE: f32 = 512.0;
const MARGIN: f32 = 0.03;

fn reach(pixmap: &Pixmap) -> Option<(f32, f32, f32, f32)> {
    let wide = pixmap.width() as usize;
    let seen = pixmap.pixels().iter().enumerate();
    let seen = seen.filter(|(_, pixel)| pixel.alpha() > 0);
    seen.map(|(index, _)| ((index % wide) as f32, (index / wide) as f32))
        .fold(None, |found, (x, y)| {
            let (left, top, right, bottom) = found.unwrap_or((x, y, x, y));
            Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
        })
}

fn facing() -> Stance {
    Stance {
        pose: Pose { turn: 0.0, ..SIT },
        glance: Glance::default(),
        ..*Cat::new(Act::Sit, 1).stance()
    }
}

pub fn icon(outfit: &Outfit, size: u32) -> Option<Pixmap> {
    let stance = facing();
    let head = Skeleton::new(&stance).head;
    let middle =
        Transform::from_translate(PROBE / 2.0 - head.x as f32, PROBE / 2.0 - head.y as f32);
    let mut probe = Pixmap::new(PROBE as u32, PROBE as u32)?;
    draw_head(&mut probe, &stance, outfit, middle);
    let (left, top, right, bottom) = reach(&probe)?;
    let edge = (right - left).max(bottom - top) + 1.0;
    let scale = size as f32 * (1.0 - 2.0 * MARGIN) / edge;
    let half = size as f32 / 2.0;
    let place = middle
        .post_translate(
            -f32::midpoint(left, right + 1.0),
            -f32::midpoint(top, bottom + 1.0),
        )
        .post_scale(scale, scale)
        .post_translate(half, half);
    let mut icon = Pixmap::new(size, size)?;
    draw_head(&mut icon, &stance, outfit, place);
    Some(icon)
}
