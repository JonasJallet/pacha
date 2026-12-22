use std::time::Instant;

use eframe::egui;
use pacha_core::engine::{Badge, BadgeTone};
use pacha_puppet::paint::{BADGE_AT, View, assemble, gaze, locate};
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
use pacha_puppet::skin::Model;
use pacha_puppet::tiny_skia::{Color, Pixmap};

use super::games::yarn_look;
use super::motion::leaning;
use super::widgets::{INFO, URGENT};
use super::window::{RIGHT, TOP};
use super::{Stage, note};

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
pub(super) fn badge_square(
    model: &Model,
    values: &[pacha_puppet::skin::Values],
    view: &View,
    reach: f32,
) -> Option<(f32, f32, f32, f32)> {
    let head = model.part("head")?;
    let (x, y) = locate(model, values, head, BADGE_AT);
    let (cx, cy) = (view.x(model, x), view.dy + y * view.scale);
    let (left, top) = ((cx - reach).max(0.0), (cy - reach).max(0.0));
    Some((left, top, cx + reach - left, cy + reach - top))
}

pub(super) const GAZE_REACH: (f32, f32) = (11.0, 7.0);

impl Stage {
    pub(super) fn view(&self, density: f32, at: f64) -> View {
        let scale = self.look.scale(&self.model) * density;
        if let Some((right, weight)) = self.game.as_ref().and_then(|game| game.lean(at)) {
            return leaning(
                egui::Pos2::ZERO,
                egui::Pos2::ZERO,
                right,
                weight,
                scale,
                self.model.ground,
            )
            .0;
        }
        View::framed(
            scale,
            TOP,
            RIGHT,
            self.game.as_ref().is_some_and(|game| game.right)
                || self.yarn.as_ref().is_some_and(|yarn| yarn.right),
        )
    }

    pub(super) fn render(&mut self, ctx: &egui::Context, rect: egui::Rect, at: f64) {
        let density = ctx.pixels_per_point();
        let (width, height) = (
            (rect.width() * density).round() as u32,
            (rect.height() * density).round() as u32,
        );
        if width == 0 || height == 0 {
            return;
        }
        if self
            .pixmap
            .as_ref()
            .is_none_or(|pixmap| pixmap.width() != width || pixmap.height() != height)
        {
            self.pixmap = Pixmap::new(width, height);
        }
        if self.trace && self.rendered != Some((width, height)) {
            note(&format!("render {width}x{height}"));
            self.rendered = Some((width, height));
        }
        let view = self.view(density, at);
        let Some(pixmap) = self.pixmap.as_mut() else {
            return;
        };
        let started = Instant::now();
        pixmap.fill(Color::TRANSPARENT);
        self.painter
            .paint(&self.model, &self.player.values(at), &view, pixmap);
        self.drawn.0 += 1;
        self.drawn.1 += started.elapsed();
    }

    pub(super) fn ensure_layers(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale(&self.model) * ctx.pixels_per_point() * 2.0;
        if self
            .sprites
            .as_ref()
            .is_some_and(|sprites| (sprites.scale - scale).abs() < 1e-4)
        {
            return;
        }
        let started = Instant::now();
        let sprites = self.painter.sprites(&self.model, scale);
        self.layer_textures = sprites
            .items
            .iter()
            .enumerate()
            .map(|(index, sprite)| {
                let size = [
                    sprite.pixmap.width() as usize,
                    sprite.pixmap.height() as usize,
                ];
                let image = egui::ColorImage::from_rgba_premultiplied(size, sprite.pixmap.data());
                ctx.load_texture(
                    format!("cat-layer-{index}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            })
            .collect();
        if self.trace {
            note(&format!(
                "cat layers: {} images at {scale:.2} pixels per unit, painted in {:.1} ms",
                sprites.items.len(),
                started.elapsed().as_secs_f64() * 1000.0
            ));
        }
        self.sprites = Some(sprites);
    }

    pub(super) fn paint_layers(&self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some(sprites) = &self.sprites else { return };
        let view = self.view(1.0, at);
        let mut values = self.player.values(at);
        let dot = self
            .game
            .as_ref()
            .filter(|game| !game.over && game.carried.is_none())
            .and_then(|game| game.dot);
        let dot = dot.or_else(|| {
            self.ball_center(at)
                .zip(self.anchor)
                .map(|(ball, anchor)| yarn_look(ball, anchor.min, rect.min))
        });
        if let (Some(dot), Some(eyes)) = (dot, self.model.part("eyes"))
            && let Some(part) = self.model.parts.get(eyes)
        {
            let eye = locate(&self.model, &values, eyes, part.pivot);
            let (dx, dy) = gaze(
                &self.model,
                &view,
                eye,
                (dot.x - rect.min.x, dot.y - rect.min.y),
                GAZE_REACH,
            );
            if let Some(value) = values.get_mut(eyes) {
                value.x += dx;
                value.y += dy;
            }
        }
        let painter = ui.painter();
        for quad in assemble(&self.model, &values, &view, sprites) {
            let Some(texture) = self.layer_textures.get(quad.sprite) else {
                continue;
            };
            let color = egui::Color32::from_white_alpha((quad.alpha * 255.0).round() as u8);
            let mut mesh = egui::Mesh::with_texture(texture.id());
            let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            for ((x, y), (u, v)) in quad.corners(sprites).into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: rect.min + egui::vec2(x, y),
                    uv: egui::pos2(u, v),
                    color,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
        }
    }

    pub(super) fn counted_badge(&self) -> Option<Badge> {
        let badge = self.board.as_ref()?.view.badge;
        badge.filter(|badge| badge.count > 0)
    }

    pub(super) fn badge_spot(
        &self,
        rect: egui::Rect,
        at: f64,
    ) -> Option<(egui::Pos2, f32, usize, bool)> {
        let badge = self.counted_badge()?;
        let head = self.model.part("head")?;
        let view = self.view(1.0, at);
        let (x, y) = locate(&self.model, &self.player.values(at), head, BADGE_AT);
        let point = egui::pos2(
            rect.left() + view.x(&self.model, x),
            rect.top() + view.dy + y * view.scale,
        );
        let urgent = badge.tone == BadgeTone::Urgent;
        Some((point, view.scale, badge.count, urgent))
    }

    pub(super) fn badge_radius(&self) -> f32 {
        (11.0 * (self.look.height / 170.0)).max(8.0)
    }

    pub(super) fn on_badge(&self, rect: egui::Rect, at: f64, position: egui::Pos2) -> bool {
        self.badge_spot(rect, at)
            .is_some_and(|(center, ..)| position.distance(center) <= self.badge_radius() + 4.0)
    }

    pub(super) fn badge(&mut self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some((center, _, count, urgent)) = self.badge_spot(rect, at) else {
            return;
        };
        let radius = self.badge_radius();
        if self.trace && self.badge_noted != Some((count, center.x as i32, center.y as i32)) {
            self.badge_noted = Some((count, center.x as i32, center.y as i32));
            note(&format!(
                "badge {count} at ({:.0}, {:.0}), radius {radius:.0}",
                center.x, center.y
            ));
        }
        let color = if urgent { URGENT } else { INFO };
        let painter = ui.painter();
        painter.circle(
            center,
            radius + 2.0,
            egui::Color32::WHITE,
            egui::Stroke::NONE,
        );
        painter.circle(center, radius, color, egui::Stroke::NONE);
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            if count > 9 {
                "9+".to_string()
            } else {
                count.to_string()
            },
            egui::FontId::proportional(radius * 1.25),
            egui::Color32::WHITE,
        );
    }
}
