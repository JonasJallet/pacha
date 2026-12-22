use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use resvg::usvg;

use crate::skin::{Layer, Model, Values};

pub const BADGE_AT: (f32, f32) = (320.0, 98.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    pub flip: bool,
    pub turn: f32,
}

impl View {
    pub fn framed(scale: f32, top: f32, spare: f32, flip: bool) -> View {
        View {
            scale,
            dx: if flip { spare * scale } else { 0.0 },
            dy: top * scale,
            flip,
            turn: 0.0,
        }
    }

    pub fn x(&self, model: &Model, x: f32) -> f32 {
        self.dx + (if self.flip { model.canvas.0 - x } else { x }) * self.scale
    }
}

pub struct Painter {
    tree: usvg::Tree,
}

pub const SPRITE_PAD: u32 = 2;

pub struct Sprite {
    pub layer: Layer,
    pub part: usize,
    pub bounds: (f32, f32, f32, f32),
    pub pixmap: Pixmap,
}

pub struct Sprites {
    pub scale: f32,
    pub items: Vec<Sprite>,
}

#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub sprite: usize,
    pub transform: Transform,
    pub alpha: f32,
}

impl Quad {
    pub fn corners(&self, sprites: &Sprites) -> [(f32, f32); 4] {
        let (width, height) = sprites.items.get(self.sprite).map_or((0.0, 0.0), |sprite| {
            (sprite.pixmap.width() as f32, sprite.pixmap.height() as f32)
        });
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)].map(|(x, y)| {
            let mut point = resvg::tiny_skia::Point::from_xy(x, y);
            self.transform.map_point(&mut point);
            (point.x, point.y)
        })
    }
}

impl Painter {
    pub fn new(svg: &str, model: &Model) -> Result<Painter, String> {
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
            .map_err(|error| format!("unreadable drawing: {error}"))?;
        for part in &model.parts {
            for name in [&part.art, &part.ink, &part.contour].into_iter().flatten() {
                if tree.node_by_id(name).is_none() {
                    return Err(format!("the drawing has no group \"{name}\""));
                }
            }
        }
        Ok(Painter { tree })
    }

    fn node(&self, model: &Model, layer: Layer, index: usize) -> Option<&usvg::Node> {
        let part = model.parts.get(index)?;
        let name = match layer {
            Layer::Contour => &part.contour,
            Layer::Ink => &part.ink,
            Layer::Art => &part.art,
        };
        name.as_deref().and_then(|name| self.tree.node_by_id(name))
    }

    pub fn sprites(&self, model: &Model, scale: f32) -> Sprites {
        let pad = SPRITE_PAD as f32;
        let mut items = Vec::new();
        for &(layer, index) in &model.draw {
            let Some(node) = self.node(model, layer, index) else {
                continue;
            };
            let Some(bounds) = node.abs_layer_bounding_box() else {
                continue;
            };
            let width = (bounds.width() * scale).ceil() as u32 + 2 * SPRITE_PAD;
            let height = (bounds.height() * scale).ceil() as u32 + 2 * SPRITE_PAD;
            let Some(mut pixmap) = Pixmap::new(width.max(1), height.max(1)) else {
                continue;
            };
            resvg::render_node(
                node,
                Transform::from_translate(pad, pad).pre_scale(scale, scale),
                &mut pixmap.as_mut(),
            );
            items.push(Sprite {
                layer,
                part: index,
                bounds: (bounds.x(), bounds.y(), bounds.width(), bounds.height()),
                pixmap,
            });
        }
        Sprites { scale, items }
    }

    pub fn paint(&self, model: &Model, values: &[Values], view: &View, pixmap: &mut Pixmap) {
        let placed = world(model, values);
        let root = root(model, view);
        let mut layer_pixmap: Option<Pixmap> = None;
        for &(layer, index) in &model.draw {
            let Some(&(world, alpha)) = placed.get(index) else {
                continue;
            };
            if alpha <= 0.004 {
                continue;
            }
            let Some(node) = self.node(model, layer, index) else {
                continue;
            };
            let Some(bounds) = node.abs_layer_bounding_box() else {
                continue;
            };
            let transform = root.pre_concat(world).pre_translate(bounds.x(), bounds.y());
            if alpha >= 0.996 {
                resvg::render_node(node, transform, &mut pixmap.as_mut());
            } else {
                if layer_pixmap.is_none() {
                    layer_pixmap = Pixmap::new(pixmap.width(), pixmap.height());
                }
                let Some(scratch) = layer_pixmap.as_mut() else {
                    continue;
                };
                scratch.fill(resvg::tiny_skia::Color::TRANSPARENT);
                resvg::render_node(node, transform, &mut scratch.as_mut());
                let paint = PixmapPaint {
                    opacity: alpha.min(1.0),
                    ..PixmapPaint::default()
                };
                pixmap.draw_pixmap(0, 0, scratch.as_ref(), &paint, Transform::identity(), None);
            }
        }
    }
}

pub const ICON_IDS: [&str; 9] = [
    "icon-laser",
    "icon-ball",
    "icon-corner",
    "icon-seen",
    "icon-settings",
    "icon-quit",
    "icon-check",
    "icon-back",
    "icon-pencil",
];

pub fn render_groups(svg: &str, ids: &[&str], scale: f32) -> Result<Vec<Pixmap>, String> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
        .map_err(|error| format!("unreadable drawing: {error}"))?;
    let side = (tree.size().width() * scale).ceil().max(1.0) as u32;
    ids.iter()
        .map(|id| {
            let node = tree
                .node_by_id(id)
                .ok_or_else(|| format!("the drawing has no group \"{id}\""))?;
            let mut pixmap =
                Pixmap::new(side, side).ok_or_else(|| "a drawing of no size".to_string())?;
            if let Some(bounds) = node.abs_layer_bounding_box() {
                resvg::render_node(
                    node,
                    Transform::from_scale(scale, scale).pre_translate(bounds.x(), bounds.y()),
                    &mut pixmap.as_mut(),
                );
            }
            Ok(pixmap)
        })
        .collect()
}

pub fn yarn_layers(svg: &str, scale: f32) -> Result<[Pixmap; 3], String> {
    let [under, strands, over]: [Pixmap; 3] =
        render_groups(svg, &["yarn-under", "yarn-strands", "yarn-over"], scale)?
            .try_into()
            .map_err(|_| "three layers expected".to_string())?;
    Ok([under, strands, over])
}

pub fn assemble(model: &Model, values: &[Values], view: &View, sprites: &Sprites) -> Vec<Quad> {
    let placed = world(model, values);
    let root = root(model, view);
    let (inverse, pad) = (1.0 / sprites.scale, SPRITE_PAD as f32);
    sprites
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, sprite)| {
            let &(world, alpha) = placed.get(sprite.part)?;
            (alpha > 0.004).then(|| Quad {
                sprite: index,
                transform: root
                    .pre_concat(world)
                    .pre_translate(sprite.bounds.0, sprite.bounds.1)
                    .pre_scale(inverse, inverse)
                    .pre_translate(-pad, -pad),
                alpha: alpha.min(1.0),
            })
        })
        .collect()
}

pub fn draw_quads(quads: &[Quad], sprites: &Sprites, pixmap: &mut Pixmap) {
    for quad in quads {
        let Some(sprite) = sprites.items.get(quad.sprite) else {
            continue;
        };
        let paint = PixmapPaint {
            opacity: quad.alpha,
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        pixmap.draw_pixmap(0, 0, sprite.pixmap.as_ref(), &paint, quad.transform, None);
    }
}

fn world(model: &Model, values: &[Values]) -> Vec<(Transform, f32)> {
    let mut placed: Vec<(Transform, f32)> = Vec::with_capacity(model.parts.len());
    for (part, value) in model.parts.iter().zip(values) {
        let local = local_transform(part.pivot, value);
        let parent = part.parent.and_then(|parent| placed.get(parent));
        let next = match parent {
            Some(&(world, opacity)) => (world.pre_concat(local), opacity * value.o),
            None => (local, value.o),
        };
        placed.push(next);
    }
    placed
}

fn root(model: &Model, view: &View) -> Transform {
    let mut root = Transform::from_translate(view.dx, view.dy).pre_scale(view.scale, view.scale);
    if view.turn != 0.0 {
        root = root.pre_concat(Transform::from_rotate_at(
            view.turn,
            model.canvas.0 / 2.0,
            model.ground,
        ));
    }
    if view.flip {
        root = root.pre_translate(model.canvas.0, 0.0).pre_scale(-1.0, 1.0);
    }
    root
}

pub const GAZE_FULL: f32 = 60.0;

pub fn gaze(
    model: &Model,
    view: &View,
    eye: (f32, f32),
    target: (f32, f32),
    reach: (f32, f32),
) -> (f32, f32) {
    let root = root(model, view);
    let mut at = resvg::tiny_skia::Point::from_xy(eye.0, eye.1);
    root.map_point(&mut at);
    let (dx, dy) = (target.0 - at.x, target.1 - at.y);
    let distance = (dx * dx + dy * dy).sqrt();
    let Some(inverse) = root.invert().filter(|_| distance >= 0.5) else {
        return (0.0, 0.0);
    };
    let mut from = at;
    let mut to = resvg::tiny_skia::Point::from_xy(at.x + dx / distance, at.y + dy / distance);
    inverse.map_point(&mut from);
    inverse.map_point(&mut to);
    let (ux, uy) = (to.x - from.x, to.y - from.y);
    let length = (ux * ux + uy * uy).sqrt().max(1e-6);
    let strength = (distance / GAZE_FULL).min(1.0);
    (
        ux / length * reach.0 * strength,
        uy / length * reach.1 * strength,
    )
}

pub fn locate(model: &Model, values: &[Values], part: usize, point: (f32, f32)) -> (f32, f32) {
    let chain: Vec<usize> =
        std::iter::successors(Some(part), |&index| model.parts.get(index)?.parent).collect();
    let mut transform = Transform::identity();
    for &index in chain.iter().rev() {
        if let (Some(part), Some(value)) = (model.parts.get(index), values.get(index)) {
            transform = transform.pre_concat(local_transform(part.pivot, value));
        }
    }
    let mut mapped = resvg::tiny_skia::Point::from_xy(point.0, point.1);
    transform.map_point(&mut mapped);
    (mapped.x, mapped.y)
}

#[expect(
    clippy::many_single_char_names,
    reason = "the affine matrix keeps its usual names, a to f"
)]
fn local_transform(pivot: (f32, f32), value: &Values) -> Transform {
    let (px, py) = pivot;
    let (sin, cos) = value.r.to_radians().sin_cos();
    let (a, b, c, d) = (
        cos * value.sx,
        sin * value.sx,
        -sin * value.sy,
        cos * value.sy,
    );
    let e = px + value.x - (a * px + c * py);
    let f = py + value.y - (b * px + d * py);
    Transform::from_row(a, b, c, d, e, f)
}
