use std::time::Instant;

use eframe::egui;
use pacha_core::engine::{Badge, BadgeTone};
use pacha_puppet::cat::View;
use pacha_puppet::tiny_skia::{Color, Pixmap};

use super::games::yarn_look;
use super::theme::LIGHT;
use super::window::{ABOVE, ASIDE, BELOW};
use super::{Stage, note};

pub(super) const HELD_BELOW: f32 = 130.0;
pub(super) const CLIMB_BELOW: f32 = 180.0;
const FASTEST: f64 = 1.0 / 75.0;
const UNSEEN: f64 = 0.01;
pub(super) const RING: f32 = 2.0;
const GAZE: (f64, f64) = (330.0, 260.0);
const TOUCH: f64 = 85.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub(super) rect: egui::Rect,
    pub(super) feet: egui::Vec2,
}

impl Spot {
    pub(super) fn at_home(rect: egui::Rect, scale: f32) -> Spot {
        Spot {
            rect,
            feet: egui::vec2(rect.width() / 2.0, rect.height() - BELOW * scale),
        }
    }

    pub(super) fn around(feet: egui::Pos2, scale: f32, below: f32, density: f32) -> Spot {
        let whole = |value: f32| (value * density).floor() / density;
        let wanted = feet - egui::vec2(ASIDE, ABOVE) * scale;
        let corner = egui::pos2(whole(wanted.x), whole(wanted.y));
        let size = egui::vec2(2.0 * ASIDE, ABOVE + below) * scale;
        Spot {
            rect: egui::Rect::from_min_size(corner, egui::vec2(whole(size.x), whole(size.y))),
            feet: feet - corner,
        }
    }

    pub(super) fn stand(&self) -> egui::Pos2 {
        self.rect.min + self.feet
    }
}

impl Stage {
    pub(super) fn render(&mut self, density: f32, spot: Spot, at: f64) {
        let (width, height) = (
            (spot.rect.width() * density).round() as u32,
            (spot.rect.height() * density).round() as u32,
        );
        let fits = self
            .pixmap
            .as_ref()
            .is_some_and(|pixmap| pixmap.width() == width && pixmap.height() == height);
        let marks = self.actor.marks();
        let scale = f64::from(self.look.scale() * density);
        let is_same = self.shown.is_some_and(|(before, feet)| {
            feet == spot.feet && marks.away_from(&before) * scale < UNSEEN
        });
        if fits && !self.dirty && (is_same || at - self.drawn_at < FASTEST) {
            return;
        }
        if !fits {
            self.pixmap = Pixmap::new(width, height);
        }
        let Some(pixmap) = self.pixmap.as_mut() else {
            return;
        };
        if self.trace && self.rendered != Some((width, height)) {
            note(&format!("render {width}x{height}"));
            self.rendered = Some((width, height));
        }
        let started = Instant::now();
        pixmap.fill(Color::TRANSPARENT);
        let view = View {
            x: f64::from(spot.feet.x * density),
            y: f64::from(spot.feet.y * density),
            scale,
        };
        self.actor.draw(pixmap, &self.outfit, view);
        self.drawn.0 += 1;
        self.drawn.1 += started.elapsed();
        self.drawn_at = at;
        self.shown = Some((marks, spot.feet));
        self.dirty = false;
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            self.outline.is_current = false;
        }
        self.sent = false;
    }

    fn send_picture(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.sent, true) {
            return;
        }
        let Some(pixmap) = self.pixmap.as_ref() else {
            return;
        };
        let size = [pixmap.width() as usize, pixmap.height() as usize];
        let image = egui::ColorImage::from_rgba_premultiplied(size, pixmap.data());
        match self.picture.as_mut() {
            Some(picture) => picture.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.picture = Some(ctx.load_texture("cat", image, egui::TextureOptions::LINEAR));
            }
        }
    }

    pub(super) fn paint_cat(&mut self, ui: &egui::Ui, spot: Spot) {
        self.send_picture(ui.ctx());
        if let Some(picture) = &self.picture {
            ui.painter().image(
                picture.id(),
                spot.rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }

    fn away_from_head(&self, spot: Spot, position: egui::Pos2) -> (f64, f64) {
        let scale = f64::from(self.look.scale());
        let away = position - spot.stand();
        let (x, y) = self.actor.head();
        (f64::from(away.x) / scale - x, f64::from(away.y) / scale - y)
    }

    pub(super) fn look_around(&mut self, whole: egui::Rect, spot: Spot, at: f64) {
        let dot = self
            .game
            .as_ref()
            .filter(|game| !game.over && game.carried.is_none())
            .and_then(|game| game.dot);
        let ball = || {
            self.ball_center(at)
                .zip(self.anchor)
                .map(|(ball, anchor)| yarn_look(ball, anchor.min, whole.min))
        };
        let seen = dot.or_else(ball).or(self.near);
        let target = seen.map(|seen| {
            let (x, y) = self.away_from_head(spot, seen);
            (x / GAZE.0, y / GAZE.1)
        });
        self.actor.watch(target);
        let hand = self.near.map(|near| {
            let (x, y) = self.away_from_head(spot, near);
            (x / TOUCH, -y / TOUCH)
        });
        self.actor.feel(hand);
    }

    pub(super) fn counted_badge(&self) -> Option<Badge> {
        let badge = self.board.as_ref()?.view.badge;
        badge.filter(|badge| badge.count > 0)
    }

    pub(super) fn badge_spot(&self, spot: Spot) -> Option<(egui::Pos2, usize, bool)> {
        let badge = self.counted_badge()?;
        let (scale, reach) = (self.look.scale(), self.badge_radius() + RING);
        let (x, y) = self.actor.crown(f64::from(reach / scale));
        let away = egui::vec2(x as f32, y as f32) * scale;
        let urgent = badge.tone == BadgeTone::Urgent;
        let center = spot.rect.shrink(reach).clamp(spot.stand() + away);
        Some((center, badge.count, urgent))
    }

    pub(super) fn badge_radius(&self) -> f32 {
        (11.0 * (self.look.height / 170.0)).max(8.0)
    }

    pub(super) fn on_badge(&self, spot: Spot, position: egui::Pos2) -> bool {
        self.badge_spot(spot)
            .is_some_and(|(center, ..)| position.distance(center) <= self.badge_radius() + 4.0)
    }

    #[cfg(any(test, all(unix, not(target_os = "macos"))))]
    pub(super) fn badge_square(&self, density: f32) -> Option<(f32, f32, f32, f32)> {
        let size = self.look.window();
        let home = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let (center, ..) = self.badge_spot(Spot::at_home(home, self.look.scale()))?;
        let reach = (self.badge_radius() + 4.0) * density;
        let center = center.to_vec2() * density;
        let (left, top) = ((center.x - reach).max(0.0), (center.y - reach).max(0.0));
        Some((left, top, center.x + reach - left, center.y + reach - top))
    }

    pub(super) fn badge(&mut self, ui: &egui::Ui, spot: Spot) {
        let Some((center, count, urgent)) = self.badge_spot(spot) else {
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
        let color = if urgent { LIGHT.urgent } else { LIGHT.info };
        let painter = ui.painter();
        painter.circle(
            center,
            radius + RING,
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
