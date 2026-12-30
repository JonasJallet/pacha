use std::sync::Arc;

use crate::fonts::{BOLD, MEDIUM};
use eframe::egui;
use pacha_puppet::builtin;
use pacha_puppet::paint::{ICON_IDS, render_groups};
use pacha_puppet::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::panel::PANEL_WIDTH;
use super::theme::{Palette, colors, heavier};

pub(super) const SIDE: f32 = 16.0;
pub(super) const OVER: f32 = 8.0;
pub(super) const TAIL: f32 = 23.0;
pub(super) const UNDER: f32 = 6.0;
const TAIL_LEAN: f32 = 7.0;
const TAIL_FOOT: f32 = 29.0;
const TAIL_ROOM: f32 = 9.0;
const TAIL_SIZE: egui::Vec2 = egui::vec2(40.0, 28.0);
const ROUNDED: f32 = 22.0;
const INSIDE: egui::Margin = egui::Margin {
    left: 16,
    right: 16,
    top: 14,
    bottom: 16,
};
pub(super) const LASER: egui::Color32 = egui::Color32::from_rgb(0xff, 0x2d, 0x2d);

pub(super) struct Framed {
    pub(super) height: f32,
    pub(super) cross: egui::Rect,
    pub(super) closed: bool,
    pub(super) back: egui::Rect,
    pub(super) went_back: bool,
}

pub(super) fn tail_left(frame: egui::Rect, tail_x: f32) -> f32 {
    let (least, most) = (
        frame.left() + ROUNDED + 2.0,
        frame.right() - ROUNDED - 2.0 - TAIL_FOOT,
    );
    (tail_x + TAIL_LEAN).clamp(least, most)
}

pub(super) fn tail_pixmaps(scale: f32) -> Option<[Pixmap; 2]> {
    let size = TAIL_SIZE * scale;
    let mut path = PathBuilder::new();
    path.move_to(0.0, 0.0);
    path.cubic_to(5.0, 9.0, 3.0, 18.0, -TAIL_LEAN, 24.0);
    path.cubic_to(10.0, 25.0, 24.0, 16.0, TAIL_FOOT, 0.0);
    let path = path.finish()?;
    let place = Transform::from_scale(scale, scale).pre_translate(TAIL_ROOM, 2.0);
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let blank = || Pixmap::new(size.x.ceil() as u32, size.y.ceil() as u32);
    let (mut inside, mut around) = (blank()?, blank()?);
    inside.fill_path(&path, &paint, FillRule::Winding, place, None);
    let stroke = Stroke {
        width: 2.0,
        ..Stroke::default()
    };
    around.stroke_path(&path, &paint, &stroke, place, None);
    Some([inside, around])
}

fn round_control(
    ui: &egui::Ui,
    name: &str,
    center: egui::Pos2,
    mark: impl FnOnce(&egui::Painter, egui::Color32),
) -> (egui::Rect, bool) {
    let colors = colors(ui);
    let area = egui::Rect::from_center_size(center, egui::vec2(30.0, 30.0));
    let response = ui.interact(area, ui.scope_id().with(name), egui::Sense::click());
    if response.hovered() {
        ui.painter().circle_filled(center, 15.0, colors.field);
    }
    let color = if response.hovered() {
        colors.ink
    } else {
        colors.muted
    };
    mark(ui.painter(), color);
    (area, response.clicked())
}

fn cast_a_shadow(frame: egui::Rect, colors: &Palette) -> Vec<egui::Shape> {
    let around = egui::CornerRadius::same(ROUNDED as u8);
    let mut under: Vec<egui::Shape> = colors
        .shadows
        .iter()
        .map(|shadow| shadow.as_shape(frame, around).into())
        .collect();
    under.push(egui::Shape::rect_filled(
        frame.expand(1.0),
        ROUNDED + 1.0,
        colors.rim,
    ));
    under
}

pub(super) fn balloon(
    ui: &mut egui::Ui,
    tail_x: f32,
    closable: bool,
    icons: &PanelIcons,
    back: bool,
    content: impl FnOnce(&mut egui::Ui),
) -> Framed {
    let colors = colors(ui);
    let behind = ui.painter().add(egui::Shape::Noop);
    let rect = egui::Frame::new()
        .fill(colors.paper)
        .corner_radius(ROUNDED)
        .inner_margin(INSIDE)
        .outer_margin(egui::Margin {
            left: SIDE as i8,
            right: SIDE as i8,
            top: OVER as i8,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(PANEL_WIDTH - INSIDE.sum().x);
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            content(ui);
        })
        .response
        .rect;
    let rect = egui::Rect::from_min_max(
        rect.min + egui::vec2(SIDE, OVER),
        rect.max - egui::vec2(SIDE, 0.0),
    );
    let tail = egui::Rect::from_min_size(
        egui::pos2(
            tail_left(rect, tail_x) - TAIL_ROOM,
            rect.bottom() - 1.0 - 2.0,
        ),
        TAIL_SIZE,
    );
    let mut under = cast_a_shadow(rect, colors);
    under.push(picture(icons.tail_rim, tail, colors.rim));
    let painter = ui.painter();
    painter.set(behind, under);
    painter
        .with_clip_rect(tail.with_min_y(rect.bottom() - 1.0))
        .add(picture(icons.tail, tail, colors.paper));
    let mut framed = Framed {
        height: rect.bottom() + TAIL + UNDER,
        cross: egui::Rect::NOTHING,
        closed: false,
        back: egui::Rect::NOTHING,
        went_back: false,
    };
    if closable {
        let center = rect.right_top() + egui::vec2(-CROSS_INSET, CROSS_INSET);
        (framed.cross, framed.closed) = round_control(ui, "close", center, |painter, color| {
            for lean in [-1.0, 1.0] {
                let arm = egui::vec2(4.5, 4.5 * lean);
                painter.line_segment([center - arm, center + arm], egui::Stroke::new(2.0, color));
            }
        });
    }
    if back {
        let center = rect.left_top() + egui::vec2(CROSS_INSET, CROSS_INSET);
        (framed.back, framed.went_back) = round_control(ui, "back", center, |painter, color| {
            draw_icon(painter, icons.back, center, 17.0, color);
        });
    }
    framed
}

pub(super) fn pill(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let colors = colors(ui);
    let font = heavier(ui.ctx(), MEDIUM, 13.0);
    let size = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), colors.ink)
        .size();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(size.x + 22.0, 28.0), egui::Sense::click());
    let (fill, text) = if response.hovered() {
        (colors.field_over, colors.ink)
    } else {
        (colors.field, colors.muted)
    };
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text,
    );
    response
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Weight {
    Plain,
    First,
    Agree,
}

const CHECK_ROOM: f32 = 14.0 + 6.0;
pub(super) const BUTTON: f32 = 40.0;

fn big_label(
    ui: &egui::Ui,
    label: &str,
    weight: Weight,
    color: egui::Color32,
    room: f32,
) -> (f32, Arc<egui::Galley>) {
    let font = heavier(
        ui.ctx(),
        if weight == Weight::Plain {
            MEDIUM
        } else {
            BOLD
        },
        14.0,
    );
    let check = if weight == Weight::Agree {
        CHECK_ROOM
    } else {
        0.0
    };
    let mut job = egui::text::LayoutJob::simple(label.into(), font, color, room - check);
    job.halign = egui::Align::LEFT;
    (check, ui.ctx().fonts_mut(|fonts| fonts.layout_job(job)))
}

pub(super) fn big_label_width(ui: &egui::Ui, label: &str, weight: Weight) -> f32 {
    let (check, galley) = big_label(ui, label, weight, egui::Color32::BLACK, f32::INFINITY);
    check + galley.size().x + 16.0
}

pub(super) fn big_button(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    weight: Weight,
    enabled: bool,
) -> egui::Response {
    let colors = colors(ui);
    let text = if weight == Weight::Plain {
        colors.ink
    } else {
        colors.on_go
    };
    let fade = |color: egui::Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(0.4)
        }
    };
    let (check, galley) = big_label(ui, label, weight, fade(text), width - 20.0);
    let height = (galley.size().y + 20.0).max(BUTTON);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let fill = match (weight, enabled && response.hovered()) {
        (Weight::Plain, false) => colors.field,
        (Weight::Plain, true) => colors.field_over,
        (_, false) => colors.go,
        (_, true) => colors.go_over,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, fade(fill));
    let left = rect.center().x - f32::midpoint(check, galley.size().x);
    if weight == Weight::Agree {
        let y = rect.center().y;
        let points = [(2.0, 0.6), (5.4, 4.0), (12.0, -3.4)];
        painter.line(
            points
                .map(|(x, down)| egui::pos2(left + x, y + down))
                .into(),
            egui::Stroke::new(2.2, fade(text)),
        );
    }
    let place = egui::pos2(left + check, rect.center().y - galley.size().y / 2.0);
    painter.galley(place, galley, fade(text));
    response
}

pub(super) fn gauge(ui: &mut egui::Ui, share: f32) {
    let colors = colors(ui);
    ui.add_space(4.0);
    let size = egui::vec2(ui.available_width(), 6.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let full = rect.with_max_x(rect.left() + rect.width() * share.clamp(0.0, 1.0));
    ui.painter().rect_filled(rect, 3.0, colors.field);
    ui.painter().rect_filled(full, 3.0, colors.urgent);
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PanelIcons {
    pub(super) laser: egui::TextureId,
    pub(super) ball: egui::TextureId,
    pub(super) corner: egui::TextureId,
    pub(super) seen: egui::TextureId,
    pub(super) settings: egui::TextureId,
    pub(super) quit: egui::TextureId,
    pub(super) check: egui::TextureId,
    pub(super) back: egui::TextureId,
    pub(super) pencil: egui::TextureId,
    pub(super) tail: egui::TextureId,
    pub(super) tail_rim: egui::TextureId,
}

pub(super) fn panel_icons(
    ctx: &egui::Context,
    scale: f32,
) -> Option<(Vec<egui::TextureHandle>, PanelIcons)> {
    let tails = tail_pixmaps(scale * TAIL_SCALE)?;
    let handles: Vec<egui::TextureHandle> = render_groups(builtin::ICONS, &ICON_IDS, scale)
        .ok()?
        .into_iter()
        .chain(tails)
        .zip(ICON_IDS.into_iter().chain(["tail", "tail-rim"]))
        .map(|(pixmap, id)| {
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            ctx.load_texture(id, image, egui::TextureOptions::LINEAR)
        })
        .collect();
    let id = |index: usize| handles.get(index).map(eframe::egui::TextureHandle::id);
    let icons = PanelIcons {
        laser: id(0)?,
        ball: id(1)?,
        corner: id(2)?,
        seen: id(3)?,
        settings: id(4)?,
        quit: id(5)?,
        check: id(6)?,
        back: id(7)?,
        pencil: id(8)?,
        tail: id(9)?,
        tail_rim: id(10)?,
    };
    Some((handles, icons))
}

pub(super) fn icon_scale(ppp: f32) -> f32 {
    2.0 * ppp * 18.0 / 24.0
}

const TAIL_SCALE: f32 = 24.0 / 18.0;
const CROSS_INSET: f32 = 23.0;
const TILE_HEIGHT: f32 = 38.0;
pub(super) const ROUND: f32 = 32.0;
const FADED: f32 = 0.38;

fn picture(texture: egui::TextureId, area: egui::Rect, tint: egui::Color32) -> egui::Shape {
    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    egui::Shape::image(texture, area, whole, tint)
}

pub(super) fn draw_icon(
    painter: &egui::Painter,
    texture: egui::TextureId,
    center: egui::Pos2,
    size: f32,
    tint: egui::Color32,
) {
    let area = egui::Rect::from_center_size(center, egui::vec2(size, size));
    painter.add(picture(texture, area, tint));
}

pub(super) fn seen_pill(ui: &mut egui::Ui, label: &str, icon: egui::TextureId) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            ui.painter()
                .layout_no_wrap(
                    label.to_string(),
                    egui::FontId::proportional(12.0),
                    colors.ink,
                )
                .size()
                .x
                + 36.0,
            22.0,
        ),
        egui::Sense::click(),
    );
    let hovered = response.hovered();
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        if hovered { colors.ink } else { colors.muted },
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        11.0,
        if hovered {
            colors.field_over
        } else {
            colors.field
        },
    );
    draw_icon(
        painter,
        icon,
        egui::pos2(rect.left() + 14.0, rect.center().y),
        15.0,
        if hovered { colors.ink } else { colors.muted },
    );
    painter.galley(
        egui::pos2(rect.left() + 25.0, rect.center().y - galley.size().y / 2.0),
        galley,
        if hovered { colors.ink } else { colors.muted },
    );
    response
}

pub(super) fn small_pill(ui: &mut egui::Ui, label: &str, check: egui::TextureId) -> egui::Response {
    let colors = colors(ui);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(11.5),
        colors.ink,
    );
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 24.0, 18.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        9.0,
        if response.hovered() {
            colors.field_over
        } else {
            colors.field
        },
    );
    draw_icon(
        painter,
        check,
        egui::pos2(rect.left() + 10.0, rect.center().y),
        12.0,
        colors.ink,
    );
    painter.galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0),
        galley,
        colors.ink,
    );
    response
}

pub(super) fn tile(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    icon: egui::TextureId,
    enabled: bool,
    tip: &str,
) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, TILE_HEIGHT),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let painter = ui.painter();
    let hovered = enabled && response.hovered();
    let fade = |color: egui::Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(FADED)
        }
    };
    let fill = if hovered {
        colors.field_over
    } else {
        colors.field
    };
    painter.rect_filled(rect, 14.0, fade(fill));
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        fade(colors.ink),
    );
    let start = rect.center().x - (18.0 + 6.0 + galley.size().x) / 2.0;
    draw_icon(
        painter,
        icon,
        egui::pos2(start + 9.0, rect.center().y),
        18.0,
        fade(egui::Color32::WHITE),
    );
    painter.galley(
        egui::pos2(start + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        fade(colors.ink),
    );
    response.on_hover_text(tip)
}

pub(super) fn round_button(
    ui: &mut egui::Ui,
    icon: egui::TextureId,
    warn: bool,
    tip: &str,
) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ROUND, ROUND), egui::Sense::click());
    let painter = ui.painter();
    let hovered = response.hovered();
    let (fill, tint) = match (hovered, warn) {
        (false, _) => (colors.field, colors.muted),
        (true, false) => (colors.field_over, colors.ink),
        (true, true) => (colors.removed_fill, colors.removed),
    };
    painter.circle_filled(rect.center(), ROUND / 2.0, fill);
    draw_icon(painter, icon, rect.center(), 17.0, tint);
    response.on_hover_text(tip)
}

pub(super) fn flag_button(
    ui: &mut egui::Ui,
    texture: egui::TextureId,
    chosen: bool,
) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(
        texture,
        egui::Rect::from_center_size(center, egui::vec2(2.0 * radius, 2.0 * radius)),
        uv,
        egui::Color32::WHITE,
    );
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, colors.ink));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, colors.ink));
    }
    response
}

pub(super) fn swatch(
    ui: &mut egui::Ui,
    main: [u8; 3],
    light: [u8; 3],
    chosen: bool,
) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let color = |rgb: [u8; 3]| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    painter.circle_filled(center, radius, color(light));
    let half: Vec<egui::Pos2> = (0..=20)
        .map(|step| {
            let angle = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * step as f32 / 20.0;
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        half,
        color(main),
        egui::Stroke::NONE,
    ));
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, colors.ink));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, colors.ink));
    }
    response
}
