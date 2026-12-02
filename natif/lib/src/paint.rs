//! Le dessin du chat : chaque pièce du dessin maître (un groupe SVG) est rendue à sa
//! place du moment.
//!
//! Deux façons, pour le même chat :
//! - `Painter::paint` : le rendu vectoriel complet, sur le processeur (3 à 4 ms par image).
//!   Il sert à la silhouette (forme d'entrée, « sur le chat ? ») et aux essais.
//! - `Painter::sprites` puis `assemble` : chaque couche de chaque pièce est peinte une fois
//!   dans sa propre image ; à chaque image, il ne reste que des quadrilatères à poser, que
//!   la carte graphique dessine (01/12/2026 : le chat doit être très peu gourmand).
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use resvg::usvg;

use crate::skin::{Layer, Model, Values};

/// Où s'accroche la pastille du nombre de notifications : un point lié à la tête, dans le
/// dessin au repos, juste à côté d'elle en haut à droite (hors du chat, dans toutes ses
/// poses : demande de Jonas du 30/11/2026). La tête réduite à 0,92 le 01/12/2026 : le
/// point suit, autour de son point d'attache (200, 222). Décalé de 8 vers la droite et de 3
/// vers le bas le 02/12/2026 (« un tout petit peu ») : son liseré touchait l'oreille, et la
/// recouvrait quand le chat a les oreilles basses.
pub const BADGE_AT: (f32, f32) = (320.0, 98.0);

/// Passage du dessin (400 × 400) aux points de l'image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Points d'image par unité de dessin.
    pub scale: f32,
    /// Place du coin haut-gauche du dessin dans l'image, en points d'image.
    pub dx: f32,
    pub dy: f32,
    /// Vrai : le chat regarde à droite (dessin retourné).
    pub flip: bool,
    /// Quart de tour (ou autre angle, en degrés) autour de son point d'appui — milieu du
    /// dessin, au sol —, une fois retourné : le chat contre un bord, pendant l'escalade.
    pub turn: f32,
}

impl View {
    /// La vue d'un chat dessiné à l'échelle `scale` dans une image plus large que son
    /// dessin : `top` unités libres au-dessus (la place d'un saut), `spare` unités libres
    /// sur le côté où va sa queue.
    pub fn framed(scale: f32, top: f32, spare: f32, flip: bool) -> View {
        // À l'endroit sa queue dépasse à droite ; retourné, à gauche : le dessin se décale.
        View { scale, dx: if flip { spare * scale } else { 0.0 }, dy: top * scale, flip, turn: 0.0 }
    }

    /// L'abscisse, dans l'image, d'un point d'abscisse `x` dans le dessin.
    pub fn x(&self, model: &Model, x: f32) -> f32 {
        self.dx + (if self.flip { model.canvas.0 - x } else { x }) * self.scale
    }
}

pub struct Painter {
    tree: usvg::Tree,
}

/// Marge, en pixels, autour de l'image de chaque couche : son bord lissé n'est pas coupé.
pub const SPRITE_PAD: u32 = 2;

/// Une couche d'une pièce, peinte une fois.
pub struct Sprite {
    pub layer: Layer,
    pub part: usize,
    /// Le cadre de la couche dans le dessin au repos : x, y, largeur, hauteur (unités).
    pub bounds: (f32, f32, f32, f32),
    pub pixmap: Pixmap,
}

/// Les couches du chat, dans l'ordre de dessin, peintes à `scale` pixels par unité.
pub struct Sprites {
    pub scale: f32,
    pub items: Vec<Sprite>,
}

/// Une couche posée dans l'image : de ses pixels à l'image (`transform`), et son opacité.
#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub sprite: usize,
    pub transform: Transform,
    pub alpha: f32,
}

impl Quad {
    /// Les coins de l'image de la couche, posés dans l'image : haut-gauche, haut-droit,
    /// bas-droit, bas-gauche.
    pub fn corners(&self, sprites: &Sprites) -> [(f32, f32); 4] {
        let pixmap = &sprites.items[self.sprite].pixmap;
        let (width, height) = (pixmap.width() as f32, pixmap.height() as f32);
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)].map(|(x, y)| {
            let mut point = resvg::tiny_skia::Point::from_xy(x, y);
            self.transform.map_point(&mut point);
            (point.x, point.y)
        })
    }
}

impl Painter {
    /// Prépare le dessin maître. Échoue si une pièce du pantin n'y est pas.
    pub fn new(svg: &str, model: &Model) -> Result<Painter, String> {
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
            .map_err(|error| format!("dessin illisible : {error}"))?;
        for part in &model.parts {
            for name in [&part.art, &part.ink, &part.contour].into_iter().flatten() {
                if tree.node_by_id(name).is_none() {
                    return Err(format!("le dessin n'a pas de groupe « {name} »"));
                }
            }
        }
        Ok(Painter { tree })
    }

    /// Le groupe SVG d'une couche d'une pièce, s'il existe.
    fn node(&self, model: &Model, layer: Layer, index: usize) -> Option<&usvg::Node> {
        let part = &model.parts[index];
        let name = match layer {
            Layer::Contour => &part.contour,
            Layer::Ink => &part.ink,
            Layer::Art => &part.art,
        };
        name.as_deref().and_then(|name| self.tree.node_by_id(name))
    }

    /// Peint une fois chaque couche dessinée, à `scale` pixels par unité de dessin.
    pub fn sprites(&self, model: &Model, scale: f32) -> Sprites {
        let pad = SPRITE_PAD as f32;
        let mut items = Vec::new();
        for &(layer, index) in &model.draw {
            let Some(node) = self.node(model, layer, index) else { continue };
            let Some(bounds) = node.abs_layer_bounding_box() else { continue };
            let width = (bounds.width() * scale).ceil() as u32 + 2 * SPRITE_PAD;
            let height = (bounds.height() * scale).ceil() as u32 + 2 * SPRITE_PAD;
            let Some(mut pixmap) = Pixmap::new(width.max(1), height.max(1)) else { continue };
            // resvg pose le coin de la couche à l'origine de la transformation.
            resvg::render_node(node, Transform::from_translate(pad, pad).pre_scale(scale, scale), &mut pixmap.as_mut());
            items.push(Sprite { layer, part: index, bounds: (bounds.x(), bounds.y(), bounds.width(), bounds.height()), pixmap });
        }
        Sprites { scale, items }
    }

    /// Dessine le chat dans `pixmap` (sans l'effacer d'abord).
    pub fn paint(&self, model: &Model, values: &[Values], view: &View, pixmap: &mut Pixmap) {
        let (world, opacity) = world(model, values);
        let root = root(model, view);
        let mut layer_pixmap: Option<Pixmap> = None;
        for &(layer, index) in &model.draw {
            let alpha = opacity[index];
            if alpha <= 0.004 {
                continue;
            }
            let Some(node) = self.node(model, layer, index) else { continue };
            // resvg ramène le coin de la pièce à l'origine : on le remet à sa place.
            let Some(bounds) = node.abs_layer_bounding_box() else { continue };
            let transform = root.pre_concat(world[index]).pre_translate(bounds.x(), bounds.y());
            if alpha >= 0.996 {
                resvg::render_node(node, transform, &mut pixmap.as_mut());
            } else {
                // Pièce à demi effacée : rendue à part, puis posée avec son opacité.
                let scratch = layer_pixmap.get_or_insert_with(|| {
                    Pixmap::new(pixmap.width(), pixmap.height()).expect("image de taille non nulle")
                });
                scratch.fill(resvg::tiny_skia::Color::TRANSPARENT);
                resvg::render_node(node, transform, &mut scratch.as_mut());
                let paint = PixmapPaint { opacity: alpha.min(1.0), ..PixmapPaint::default() };
                pixmap.draw_pixmap(0, 0, scratch.as_ref(), &paint, Transform::identity(), None);
            }
        }
    }
}

/// Le chat assemblé : pour chaque couche visible, dans l'ordre de dessin, sa place dans
/// l'image et son opacité. Les mêmes transformations que `Painter::paint`.
pub fn assemble(model: &Model, values: &[Values], view: &View, sprites: &Sprites) -> Vec<Quad> {
    let (world, opacity) = world(model, values);
    let root = root(model, view);
    let (inverse, pad) = (1.0 / sprites.scale, SPRITE_PAD as f32);
    sprites
        .items
        .iter()
        .enumerate()
        .filter(|(_, sprite)| opacity[sprite.part] > 0.004)
        .map(|(index, sprite)| Quad {
            sprite: index,
            transform: root
                .pre_concat(world[sprite.part])
                .pre_translate(sprite.bounds.0, sprite.bounds.1)
                .pre_scale(inverse, inverse)
                .pre_translate(-pad, -pad),
            alpha: opacity[sprite.part].min(1.0),
        })
        .collect()
}

/// Le même assemblage, rejoué par le processeur (essais ; silhouette au besoin).
pub fn draw_quads(quads: &[Quad], sprites: &Sprites, pixmap: &mut Pixmap) {
    for quad in quads {
        let paint = PixmapPaint { opacity: quad.alpha, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        pixmap.draw_pixmap(0, 0, sprites.items[quad.sprite].pixmap.as_ref(), &paint, quad.transform, None);
    }
}

/// La place de chaque pièce dans le dessin, et son opacité, parents compris.
fn world(model: &Model, values: &[Values]) -> (Vec<Transform>, Vec<f32>) {
    let count = model.parts.len();
    let mut world: Vec<Transform> = Vec::with_capacity(count);
    let mut opacity: Vec<f32> = Vec::with_capacity(count);
    for (index, part) in model.parts.iter().enumerate() {
        let local = local_transform(part.pivot, &values[index]);
        match part.parent {
            Some(parent) => {
                world.push(world[parent].pre_concat(local));
                opacity.push(opacity[parent] * values[index].o);
            }
            None => {
                world.push(local);
                opacity.push(values[index].o);
            }
        }
    }
    (world, opacity)
}

/// Du dessin à l'image : échelle, place, quart de tour contre un mur, retournement.
fn root(model: &Model, view: &View) -> Transform {
    let mut root = Transform::from_translate(view.dx, view.dy).pre_scale(view.scale, view.scale);
    if view.turn != 0.0 {
        root = root.pre_concat(Transform::from_rotate_at(view.turn, model.canvas.0 / 2.0, model.ground));
    }
    if view.flip {
        root = root.pre_translate(model.canvas.0, 0.0).pre_scale(-1.0, 1.0);
    }
    root
}

/// À partir de quelle distance (points de l'image) le regard est entier : plus près, les
/// yeux bougent d'autant moins.
pub const GAZE_FULL: f32 = 60.0;

/// Le regard : de combien décaler la pièce des yeux (unités du dessin) pour que les yeux,
/// en `eye` (dessin), regardent `target` (un point de l'image), au plus `reach` (de côté,
/// en hauteur). Le chemin est ramené dans le dessin : retourné ou contre un mur, les yeux
/// vont toujours vers le point (demande de Jonas du 01/12/2026 : ils suivent le laser).
pub fn gaze(model: &Model, view: &View, eye: (f32, f32), target: (f32, f32), reach: (f32, f32)) -> (f32, f32) {
    let root = root(model, view);
    let mut at = resvg::tiny_skia::Point::from_xy(eye.0, eye.1);
    root.map_point(&mut at);
    let (dx, dy) = (target.0 - at.x, target.1 - at.y);
    let distance = (dx * dx + dy * dy).sqrt();
    let Some(inverse) = root.invert().filter(|_| distance >= 0.5) else { return (0.0, 0.0) };
    let mut from = at;
    let mut to = resvg::tiny_skia::Point::from_xy(at.x + dx / distance, at.y + dy / distance);
    inverse.map_point(&mut from);
    inverse.map_point(&mut to);
    let (ux, uy) = (to.x - from.x, to.y - from.y);
    let length = (ux * ux + uy * uy).sqrt().max(1e-6);
    let strength = (distance / GAZE_FULL).min(1.0);
    (ux / length * reach.0 * strength, uy / length * reach.1 * strength)
}

/// Où se trouve, dans le dessin, un point attaché à une pièce (donné dans le dessin au
/// repos) une fois le pantin dans la pose `values`. Sert à poser la pastille sur la tête.
pub fn locate(model: &Model, values: &[Values], part: usize, point: (f32, f32)) -> (f32, f32) {
    let mut chain = vec![part];
    while let Some(parent) = model.parts[*chain.last().expect("au moins la pièce")].parent {
        chain.push(parent);
    }
    let mut transform = Transform::identity();
    for &index in chain.iter().rev() {
        transform = transform.pre_concat(local_transform(model.parts[index].pivot, &values[index]));
    }
    let mut mapped = resvg::tiny_skia::Point::from_xy(point.0, point.1);
    transform.map_point(&mut mapped);
    (mapped.x, mapped.y)
}

/// Glisser, tourner et étirer une pièce autour de son point d'attache.
fn local_transform(pivot: (f32, f32), value: &Values) -> Transform {
    let (px, py) = pivot;
    let (sin, cos) = value.r.to_radians().sin_cos();
    let (a, b, c, d) = (cos * value.sx, sin * value.sx, -sin * value.sy, cos * value.sy);
    let e = px + value.x - (a * px + c * py);
    let f = py + value.y - (b * px + d * py);
    Transform::from_row(a, b, c, d, e, f)
}
