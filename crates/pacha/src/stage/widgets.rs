use std::sync::Arc;

use eframe::egui;
use pacha_puppet::builtin;
use pacha_puppet::paint::{ICON_IDS, render_groups};

use super::bubble::{CARD_EDGE, CARD_FILL};
use super::panel::PANEL_WIDTH;

pub(super) const TAIL: f32 = 12.0;
pub(super) const LASER: egui::Color32 = egui::Color32::from_rgb(0xff, 0x2d, 0x2d);
pub(super) const INK: egui::Color32 = egui::Color32::from_rgb(0x4a, 0x3a, 0x3f);
pub(super) const PAPER: egui::Color32 = egui::Color32::from_rgb(0xfe, 0xfa, 0xf6);
pub(super) const MUTED: egui::Color32 = egui::Color32::from_rgb(0x7d, 0x6c, 0x70);
pub(super) const URGENT: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x55, 0x4f);
pub(super) const INFO: egui::Color32 = egui::Color32::from_rgb(0x3b, 0x82, 0xc4);
pub(super) const CALM: egui::Color32 = egui::Color32::from_rgb(0x5a, 0xa8, 0x72);
pub(super) const QUIT: egui::Color32 = egui::Color32::from_rgb(0xb4, 0x37, 0x4a);
const QUIT_FILL: egui::Color32 = egui::Color32::from_rgb(0xfb, 0xe8, 0xea);
pub(super) const WIRED: egui::Color32 = egui::Color32::from_rgb(0x2f, 0x7a, 0x4b);
pub(super) const WIRED_FILL: egui::Color32 = egui::Color32::from_rgb(0xe4, 0xf3, 0xe8);
pub(super) const PILL: egui::Color32 = egui::Color32::from_rgb(0xef, 0xe6, 0xdf);
pub(super) const PILL_HOVER: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xdb, 0xd3);
pub(super) const SOFT: egui::Color32 = egui::Color32::from_rgb(0xa3, 0x94, 0x9a);
const INK_DEEP: egui::Color32 = egui::Color32::from_rgb(0x3a, 0x2d, 0x31);

pub(super) struct Framed {
    pub(super) height: f32,
    pub(super) cross: egui::Rect,
    pub(super) closed: bool,
    pub(super) back: egui::Rect,
    pub(super) went_back: bool,
}

pub(super) fn tail_base(frame: egui::Rect) -> f32 {
    frame.bottom() - 2.0
}

pub(super) fn tail_points(frame: egui::Rect, tail_x: f32) -> [egui::Pos2; 3] {
    let base = tail_base(frame);
    let x = tail_x.clamp(frame.left() + 26.0, frame.right() - 26.0);
    [
        egui::pos2(x - 9.0, base - 3.0),
        egui::pos2(x + 9.0, base - 3.0),
        egui::pos2(x + 3.0, base + TAIL),
    ]
}

pub(super) fn balloon(
    ui: &mut egui::Ui,
    tail_x: f32,
    closable: bool,
    back: Option<egui::TextureId>,
    content: impl FnOnce(&mut egui::Ui),
) -> Framed {
    let frame = egui::Frame::new()
        .fill(PAPER)
        .stroke(egui::Stroke::new(1.5, INK))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(14, 11))
        .outer_margin(egui::Margin::same(2));
    let response = frame
        .show(ui, |ui| {
            ui.set_width(PANEL_WIDTH - 2.0 * 14.0 - 2.0 * 2.0 - 3.0);
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            content(ui);
        })
        .response;
    let base = tail_base(response.rect);
    let [left, right, tip] = tail_points(response.rect, tail_x);
    let edge = |top: egui::Pos2| top + (tip - top) * ((base - top.y) / (tip.y - top.y));
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(
        vec![left, right, tip],
        PAPER,
        egui::Stroke::NONE,
    ));
    painter.line_segment([edge(left), tip], egui::Stroke::new(1.5, INK));
    painter.line_segment([edge(right), tip], egui::Stroke::new(1.5, INK));
    let height = response.rect.height() + TAIL + 2.0;
    if !closable {
        return Framed {
            height,
            cross: egui::Rect::NOTHING,
            closed: false,
            back: egui::Rect::NOTHING,
            went_back: false,
        };
    }
    let cross = egui::Rect::from_center_size(
        egui::pos2(
            response.rect.right() - CROSS_INSET,
            response.rect.top() + CROSS_DROP,
        ),
        egui::vec2(22.0, 22.0),
    );
    let clicked = ui.interact(cross, ui.scope_id().with("close"), egui::Sense::click());
    let painter = ui.painter();
    painter.circle_filled(
        cross.center(),
        11.0,
        if clicked.hovered() { PILL_HOVER } else { PILL },
    );
    let (arm, color) = (4.5, if clicked.hovered() { INK } else { MUTED });
    let center = cross.center();
    painter.line_segment(
        [
            center + egui::vec2(-arm, -arm),
            center + egui::vec2(arm, arm),
        ],
        egui::Stroke::new(1.8, color),
    );
    painter.line_segment(
        [
            center + egui::vec2(-arm, arm),
            center + egui::vec2(arm, -arm),
        ],
        egui::Stroke::new(1.8, color),
    );
    let (back, went_back) = match back {
        Some(chevron) => {
            let spot = egui::Rect::from_center_size(
                egui::pos2(
                    response.rect.left() + CROSS_INSET,
                    response.rect.top() + CROSS_DROP,
                ),
                egui::vec2(22.0, 22.0),
            );
            let pressed = ui.interact(spot, ui.scope_id().with("back"), egui::Sense::click());
            let painter = ui.painter();
            painter.circle_filled(
                spot.center(),
                11.0,
                if pressed.hovered() { PILL_HOVER } else { PILL },
            );
            draw_icon(
                painter,
                chevron,
                spot.center(),
                15.0,
                if pressed.hovered() { INK } else { MUTED },
            );
            (spot, pressed.clicked())
        }
        None => (egui::Rect::NOTHING, false),
    };
    Framed {
        height,
        cross,
        closed: clicked.clicked(),
        back,
        went_back,
    }
}

pub(super) fn pill(ui: &mut egui::Ui, label: &str, check: egui::TextureId) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), INK);
    let size = egui::vec2(galley.size().x + 32.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        11.0,
        if response.hovered() { PILL_HOVER } else { PILL },
    );
    draw_icon(
        painter,
        check,
        egui::pos2(rect.left() + 13.0, rect.center().y),
        15.0,
        INK,
    );
    painter.galley(
        egui::pos2(rect.left() + 23.0, rect.center().y - galley.size().y / 2.0),
        galley,
        INK,
    );
    response
}

fn big_label(
    ui: &egui::Ui,
    label: &str,
    primary: bool,
    color: egui::Color32,
) -> (f32, Arc<egui::Galley>) {
    let font = egui::FontId::proportional(13.5);
    let check = if primary { 13.0 + 6.0 } else { 0.0 };
    let galley = ui.painter().layout_no_wrap(label.into(), font, color);
    (check, galley)
}

pub(super) fn big_label_width(ui: &egui::Ui, label: &str, primary: bool) -> f32 {
    let (check, galley) = big_label(ui, label, primary, INK);
    check + galley.size().x
}

pub(super) fn big_button(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::click());
    let hovered = enabled && response.hovered();
    let fade = |color: egui::Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(0.4)
        }
    };
    let (fill, text) = if primary {
        (if hovered { INK_DEEP } else { INK }, PAPER)
    } else {
        (if hovered { PILL } else { PAPER }, INK)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        17.0,
        fade(fill),
        egui::Stroke::new(1.0, fade(INK)),
        egui::StrokeKind::Inside,
    );
    let (check, galley) = big_label(ui, label, primary, fade(text));
    let content = check + galley.size().x;
    let left = rect.center().x - content / 2.0;
    if primary {
        let y = rect.center().y;
        let points = [
            egui::pos2(left + 1.5, y + 0.5),
            egui::pos2(left + 5.0, y + 4.0),
            egui::pos2(left + 11.5, y - 3.5),
        ];
        painter.add(egui::Shape::line(
            points.to_vec(),
            egui::Stroke::new(2.0, fade(text)),
        ));
    }
    painter.galley(
        egui::pos2(left + check, rect.center().y - galley.size().y / 2.0),
        galley,
        fade(text),
    );
    response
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
}

pub(super) fn panel_icons(
    ctx: &egui::Context,
    scale: f32,
) -> Option<(Vec<egui::TextureHandle>, PanelIcons)> {
    let handles: Vec<egui::TextureHandle> = render_groups(builtin::ICONS, &ICON_IDS, scale)
        .ok()?
        .into_iter()
        .zip(ICON_IDS)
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
    };
    Some((handles, icons))
}

pub(super) fn icon_scale(ppp: f32) -> f32 {
    2.0 * ppp * 18.0 / 24.0
}

const CROSS_INSET: f32 = 20.0;
const CROSS_DROP: f32 = 25.5;
const TILE_HEIGHT: f32 = 34.0;
pub(super) const ROUND: f32 = 28.0;
const FADED: f32 = 0.38;

pub(super) fn draw_icon(
    painter: &egui::Painter,
    texture: egui::TextureId,
    center: egui::Pos2,
    size: f32,
    tint: egui::Color32,
) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(
        texture,
        egui::Rect::from_center_size(center, egui::vec2(size, size)),
        uv,
        tint,
    );
}

pub(super) fn seen_pill(ui: &mut egui::Ui, label: &str, icon: egui::TextureId) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            ui.painter()
                .layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), INK)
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
        if hovered { INK } else { MUTED },
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 11.0, if hovered { PILL_HOVER } else { PILL });
    draw_icon(
        painter,
        icon,
        egui::pos2(rect.left() + 14.0, rect.center().y),
        15.0,
        if hovered { INK } else { MUTED },
    );
    painter.galley(
        egui::pos2(rect.left() + 25.0, rect.center().y - galley.size().y / 2.0),
        galley,
        if hovered { INK } else { MUTED },
    );
    response
}

pub(super) fn small_pill(ui: &mut egui::Ui, label: &str, check: egui::TextureId) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), egui::FontId::proportional(11.5), INK);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 24.0, 18.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        9.0,
        if response.hovered() { PILL_HOVER } else { PILL },
    );
    draw_icon(
        painter,
        check,
        egui::pos2(rect.left() + 10.0, rect.center().y),
        12.0,
        INK,
    );
    painter.galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0),
        galley,
        INK,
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
    painter.rect_filled(
        rect,
        10.0,
        fade(if hovered { PILL_HOVER } else { CARD_FILL }),
    );
    painter.rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(1.0, fade(CARD_EDGE)),
        egui::StrokeKind::Inside,
    );
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        fade(INK),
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
        fade(INK),
    );
    response.on_hover_text(tip)
}

pub(super) fn round_button(
    ui: &mut egui::Ui,
    icon: egui::TextureId,
    warn: bool,
    tip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ROUND, ROUND), egui::Sense::click());
    let painter = ui.painter();
    let hovered = response.hovered();
    let (fill, tint) = match (hovered, warn) {
        (false, _) => (PAPER, MUTED),
        (true, false) => (PILL, INK),
        (true, true) => (QUIT_FILL, QUIT),
    };
    painter.circle_filled(rect.center(), ROUND / 2.0, fill);
    painter.circle_stroke(
        rect.center(),
        ROUND / 2.0 - 0.5,
        egui::Stroke::new(1.0, CARD_EDGE),
    );
    draw_icon(painter, icon, rect.center(), 17.0, tint);
    response.on_hover_text(tip)
}

pub(super) fn flag_button(
    ui: &mut egui::Ui,
    texture: egui::TextureId,
    chosen: bool,
) -> egui::Response {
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
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

pub(super) fn swatch(
    ui: &mut egui::Ui,
    main: [u8; 3],
    light: [u8; 3],
    chosen: bool,
) -> egui::Response {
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
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

pub(super) const ROW_HOVER: egui::Color32 = egui::Color32::from_rgb(0xf6, 0xf0, 0xea);
pub(super) const SELECTION: egui::Color32 = egui::Color32::from_rgb(0xdd, 0xcb, 0xbd);

pub(super) const GROUP: egui::Color32 = egui::Color32::from_rgb(0xf6, 0xef, 0xe9);
pub(super) const RULE: egui::Color32 = egui::Color32::from_rgb(0xeb, 0xe1, 0xd9);
pub(super) const SWITCH_OFF: egui::Color32 = egui::Color32::from_rgb(0xdd, 0xd1, 0xc9);
pub(super) const EDGE: egui::Color32 = egui::Color32::from_rgb(0xd8, 0xcd, 0xc6);
