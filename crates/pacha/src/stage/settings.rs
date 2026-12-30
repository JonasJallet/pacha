use std::sync::LazyLock;

use crate::fonts::BOLD;
use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::conductor::CLOSE_DELAYS;
use pacha_puppet::cat::Pattern;
use pacha_puppet::tiny_skia::Pixmap;

use super::panel::Outcome;
use super::prefs::Prefs;
use super::theme::{LIGHT, Palette, Theme, colors, heavier};
use super::widgets::{PanelIcons, balloon, flag_button, swatch};

pub(super) static CLOSE_CHOICES: LazyLock<Vec<Option<u32>>> =
    LazyLock::new(|| CLOSE_DELAYS.into_iter().map(Some).chain([None]).collect());

pub(super) fn close_label(texts: &Texts, close_ms: Option<u32>) -> String {
    match close_ms {
        Some(ms) if ms < 60000 => {
            texts.fill("settings.seconds", &[("n", &(ms / 1000).to_string())])
        }
        Some(ms) => texts.fill("settings.minutes", &[("n", &(ms / 60000).to_string())]),
        None => texts.get("settings.never"),
    }
}

pub(super) fn close_index(close_ms: Option<u32>) -> usize {
    CLOSE_CHOICES
        .iter()
        .position(|ms| *ms == close_ms)
        .unwrap_or(1)
}

pub(super) struct PageView {
    pub(super) coats: Vec<(String, String, [u8; 3], [u8; 3])>,
    pub(super) prefs: Prefs,
    pub(super) volume: u8,
    pub(super) startup_on: bool,
    pub(super) startup_note: Option<String>,
    pub(super) version: &'static str,
    pub(super) flags: Vec<(&'static str, String, egui::TextureId)>,
    pub(super) mascot: Option<(egui::TextureId, egui::Vec2)>,
}

pub(super) const CLAUDE_MASCOT: [&str; 5] = [
    "...############...",
    "...##o######o##...",
    ".################.",
    "...############...",
    "....#.#....#.#....",
];
const CLAUDE_ORANGE: egui::Color32 = egui::Color32::from_rgb(0xd9, 0x77, 0x57);

pub(super) fn mascot_pixmap(height: u32) -> Option<Pixmap> {
    use pacha_puppet::tiny_skia::{FillRule, Paint, PathBuilder, Rect, Transform};
    let cell_h = height as f32 / CLAUDE_MASCOT.len() as f32;
    let cell_w = cell_h / 2.0;
    let mut pixmap = Pixmap::new(
        (cell_w * CLAUDE_MASCOT[0].len() as f32).ceil() as u32,
        height,
    )?;
    for (marks, color) in [("#o", CLAUDE_ORANGE), ("o", LIGHT.ink)] {
        let mut builder = PathBuilder::new();
        for (row, line) in CLAUDE_MASCOT.iter().enumerate() {
            for (column, mark) in line.chars().enumerate() {
                if marks.contains(mark) {
                    builder.push_rect(Rect::from_xywh(
                        column as f32 * cell_w,
                        row as f32 * cell_h,
                        cell_w,
                        cell_h,
                    )?);
                }
            }
        }
        let mut paint = Paint::default();
        paint.set_color_rgba8(color.r(), color.g(), color.b(), 255);
        paint.anti_alias = true;
        pixmap.fill_path(
            &builder.finish()?,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    Some(pixmap)
}

#[derive(Clone, Copy)]
enum Icon {
    Power,
    Eye,
    Sound,
    Clock,
}

pub(super) fn close_step(index: usize, delta: i32) -> usize {
    (index as i64 + i64::from(delta)).clamp(0, CLOSE_CHOICES.len() as i64 - 1) as usize
}

fn arc(center: egui::Pos2, radius: f32, from: f32, to: f32) -> Vec<egui::Pos2> {
    (0..=16)
        .map(|step| from + (to - from) * step as f32 / 16.0)
        .map(|angle| center + egui::vec2(angle.cos(), angle.sin()) * radius)
        .collect()
}

fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, colors: &Palette) {
    let stroke = egui::Stroke::new(1.5, colors.muted);
    let center = rect.center();
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y);
    match icon {
        Icon::Power => {
            painter.add(egui::Shape::line(
                arc(
                    center + egui::vec2(0.0, 0.8),
                    5.6,
                    -1.0,
                    std::f32::consts::PI + 1.0,
                ),
                stroke,
            ));
            painter.line_segment([at(8.0, 1.6), at(8.0, 7.4)], stroke);
        }
        Icon::Eye => {
            let upper: Vec<egui::Pos2> = (0..=16)
                .map(|step| step as f32 / 16.0)
                .map(|t| at(1.5 + 13.0 * t, 8.0 - 6.0 * (std::f32::consts::PI * t).sin()))
                .collect();
            let lower: Vec<egui::Pos2> = (0..=16)
                .map(|step| step as f32 / 16.0)
                .map(|t| at(1.5 + 13.0 * t, 8.0 + 6.0 * (std::f32::consts::PI * t).sin()))
                .collect();
            painter.add(egui::Shape::line(upper, stroke));
            painter.add(egui::Shape::line(lower, stroke));
            painter.circle_filled(center, 2.1, colors.muted);
            painter.line_segment(
                [at(2.5, 13.5), at(13.5, 2.5)],
                egui::Stroke::new(3.2, colors.field),
            );
            painter.line_segment([at(2.5, 13.5), at(13.5, 2.5)], stroke);
        }
        Icon::Sound => {
            painter.add(egui::Shape::closed_line(
                vec![
                    at(2.0, 6.0),
                    at(4.5, 6.0),
                    at(8.0, 3.0),
                    at(8.0, 13.0),
                    at(4.5, 10.0),
                    at(2.0, 10.0),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                arc(at(9.0, 8.0), 2.8, -0.9, 0.9),
                egui::Stroke::new(1.4, colors.muted),
            ));
            painter.add(egui::Shape::line(
                arc(at(9.0, 8.0), 5.2, -0.9, 0.9),
                egui::Stroke::new(1.4, colors.muted),
            ));
        }
        Icon::Clock => {
            painter.circle_stroke(at(8.0, 8.5), 5.8, stroke);
            painter.add(egui::Shape::line(
                vec![at(8.0, 5.2), at(8.0, 8.5), at(10.4, 10.0)],
                stroke,
            ));
            painter.line_segment([at(6.4, 1.4), at(9.6, 1.4)], stroke);
        }
    }
}

pub(super) fn switch(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let colors = colors(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 20.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, if on { colors.calm } else { colors.switch_off });
    let knob = egui::pos2(
        if on {
            rect.right() - 10.0
        } else {
            rect.left() + 10.0
        },
        rect.center().y,
    );
    painter.circle_filled(
        knob + egui::vec2(0.0, 0.7),
        8.0,
        egui::Color32::from_black_alpha(45),
    );
    painter.circle_filled(knob, 8.0, LIGHT.paper);
    response
}

fn stepper(
    ui: &mut egui::Ui,
    label: &str,
    at_start: bool,
    at_end: bool,
) -> (egui::Response, egui::Response) {
    let colors = colors(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 24.0), egui::Sense::hover());
    let shorter =
        egui::Rect::from_min_size(rect.min + egui::vec2(1.0, 1.0), egui::vec2(24.0, 22.0));
    let longer = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 25.0, rect.top() + 1.0),
        egui::vec2(24.0, 22.0),
    );
    let previous = ui.interact(shorter, ui.scope_id().with("shorter"), egui::Sense::click());
    let next = ui.interact(longer, ui.scope_id().with("longer"), egui::Sense::click());
    let painter = ui.painter();
    painter.rect(
        rect,
        12.0,
        colors.paper,
        egui::Stroke::new(1.0, colors.edge),
        egui::StrokeKind::Inside,
    );
    for (response, area, end, left) in [
        (&previous, shorter, at_start, true),
        (&next, longer, at_end, false),
    ] {
        if response.hovered() && !end {
            painter.rect_filled(area, 11.0, colors.field);
        }
        let color = if end {
            colors.ink.gamma_multiply(0.3)
        } else {
            colors.ink
        };
        let c = area.center();
        let (tip, back) = if left { (-2.0, 1.5) } else { (2.0, -1.5) };
        painter.add(egui::Shape::line(
            vec![
                c + egui::vec2(back, -3.0),
                c + egui::vec2(tip, 0.0),
                c + egui::vec2(back, 3.0),
            ],
            egui::Stroke::new(1.6, color),
        ));
    }
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        colors.ink,
    );
    (previous, next)
}

fn setting_row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    note: Option<&str>,
    right_width: f32,
    right: impl FnOnce(&mut egui::Ui),
) {
    let colors = colors(ui);
    let width = ui.available_width();
    let text_width = (width - 16.0 - 9.0 - 9.0 - right_width).max(40.0);
    let title = ui.painter().layout(
        label.to_string(),
        egui::FontId::proportional(12.5),
        colors.ink,
        text_width,
    );
    let note = note.map(|note| {
        ui.painter().layout(
            note.to_string(),
            egui::FontId::proportional(10.5),
            colors.muted,
            text_width,
        )
    });
    let text_height = title.size().y + note.as_ref().map_or(0.0, |note| note.size().y + 1.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, (text_height + 14.0).max(36.0)),
        egui::Sense::hover(),
    );
    let top = rect.center().y - text_height / 2.0;
    let title_height = title.size().y;
    paint_icon(
        ui.painter(),
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), top + title_height / 2.0 - 8.0),
            egui::vec2(16.0, 16.0),
        ),
        icon,
        colors,
    );
    ui.painter()
        .galley(egui::pos2(rect.left() + 25.0, top), title, colors.ink);
    if let Some(note) = note {
        ui.painter().galley(
            egui::pos2(rect.left() + 25.0, top + title_height + 1.0),
            note,
            colors.muted,
        );
    }
    let area =
        egui::Rect::from_min_max(egui::pos2(rect.right() - right_width, rect.top()), rect.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut child);
}

pub(super) fn rule(ui: &mut egui::Ui) {
    let colors = colors(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, colors.rule);
}

fn plain(label: &str, colors: &Palette) -> egui::RichText {
    egui::RichText::new(label).size(12.5).color(colors.ink)
}

fn page_title(ui: &mut egui::Ui, texts: &Texts) {
    let colors = colors(ui);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 22.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(22.0);
            ui.label(
                egui::RichText::new(texts.get("settings.title"))
                    .font(heavier(ui.ctx(), BOLD, 14.5))
                    .color(colors.ink),
            );
        },
    );
}

fn choose_one<const N: usize>(
    ui: &mut egui::Ui,
    choices: [(&'static str, String); N],
    chosen: &str,
    outcome: &mut Outcome,
) -> Option<String> {
    let mut wanted = None;
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = colors(ui).field;
        ui.horizontal_wrapped(|ui| {
            for (id, label) in choices {
                let response = ui.selectable_label(id == chosen, plain(&label, colors(ui)));
                outcome.controls.push((label, response.rect));
                if response.clicked() && id != chosen {
                    wanted = Some(id.to_string());
                }
            }
        });
    });
    wanted
}

impl PageView {
    fn startup_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let label = texts.get("settings.startup");
        setting_row(
            ui,
            Icon::Power,
            &label,
            self.startup_note.as_deref(),
            40.0,
            |ui| {
                let response = switch(ui, self.startup_on);
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    outcome.startup = Some(!self.startup_on);
                }
            },
        );
    }

    fn discreet_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let label = texts.get("settings.discreet");
        setting_row(
            ui,
            Icon::Eye,
            &label,
            Some(&texts.get("settings.discreetNote")),
            40.0,
            |ui| {
                let response = switch(ui, self.prefs.discreet);
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    outcome.actions.push(Action::Discreet {
                        value: !self.prefs.discreet,
                    });
                }
            },
        );
    }

    fn sound_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        let label = texts.get("settings.sound");
        let volume_label = texts.get("settings.volume");
        let volume_width = ui
            .painter()
            .layout_no_wrap(
                volume_label.clone(),
                egui::FontId::proportional(11.0),
                colors.muted,
            )
            .size()
            .x;
        setting_row(
            ui,
            Icon::Sound,
            &label,
            None,
            34.0 + 64.0 + volume_width + 20.0,
            |ui| {
                let response = switch(ui, self.prefs.sound);
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    outcome.actions.push(Action::Sound {
                        value: !self.prefs.sound,
                    });
                }
                ui.add_space(4.0);
                let mut volume = self.volume;
                ui.spacing_mut().slider_width = 64.0;
                ui.visuals_mut().widgets.inactive.bg_fill = colors.edge;
                ui.visuals_mut().slider_trailing_fill = true;
                let response = ui.add(egui::Slider::new(&mut volume, 0..=100).show_value(false));
                outcome.controls.push((volume_label.clone(), response.rect));
                if response.changed() {
                    outcome.volume_draft = Some(volume);
                }
                if response.drag_stopped() || response.clicked() {
                    outcome.try_volume = Some(volume);
                    outcome.actions.push(Action::Volume {
                        value: f64::from(volume),
                    });
                }
                ui.label(
                    egui::RichText::new(&volume_label)
                        .size(11.0)
                        .color(colors.muted),
                );
            },
        );
    }

    fn closing_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let label = texts.get("settings.close");
        let index = close_index(self.prefs.close_ms);
        setting_row(
            ui,
            Icon::Clock,
            &label,
            Some(&texts.get("settings.closeNote")),
            100.0,
            |ui| {
                let last = CLOSE_CHOICES.len() - 1;
                let (shorter, longer) = stepper(
                    ui,
                    &close_label(texts, CLOSE_CHOICES.get(index).copied().flatten()),
                    index == 0,
                    index == last,
                );
                outcome
                    .controls
                    .push((texts.get("settings.shorter"), shorter.rect));
                outcome
                    .controls
                    .push((texts.get("settings.longer"), longer.rect));
                for (response, delta) in [(shorter, -1), (longer, 1)] {
                    let step = close_step(index, delta);
                    if step != index
                        && response.clicked_by(egui::PointerButton::Primary)
                        && let Some(&choice) = CLOSE_CHOICES.get(step)
                    {
                        outcome.actions.push(Action::CloseMs {
                            value: choice.map(f64::from),
                        });
                    }
                }
            },
        );
    }

    fn wiring(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        match (self.prefs.hooked, self.prefs.outdated) {
            (Some(true), true) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(texts.get("settings.outdated"))
                            .size(12.0)
                            .color(colors.removed),
                    );
                    let label = texts.get("settings.update");
                    let response = ui.button(plain(&label, colors));
                    outcome.controls.push((label, response.rect));
                    if response.clicked() {
                        outcome.actions.push(Action::Hookup);
                    }
                });
            }
            (Some(false), _) => {
                let label = texts.get("settings.hookup");
                let response = ui.button(plain(&label, colors));
                outcome.controls.push((label, response.rect));
                if response.clicked() {
                    outcome.actions.push(Action::Hookup);
                }
            }
            (Some(true), false) => {
                self.show_it_is_wired(ui, texts, outcome);
            }
            (None, _) => {}
        }
    }

    fn show_it_is_wired(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        let pill = egui::Frame::new()
            .fill(colors.added_fill)
            .corner_radius(9)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        dot.center(),
                        4.0,
                        colors.added_fill.lerp_to_gamma(colors.calm, 0.45),
                    );
                    ui.painter().circle_filled(dot.center(), 2.6, colors.calm);
                    ui.label(
                        egui::RichText::new(texts.get("settings.hooked"))
                            .size(12.0)
                            .color(colors.added),
                    );
                    if let Some((texture, size)) = self.mascot {
                        ui.image((texture, size));
                    }
                });
            });
        outcome
            .controls
            .push((texts.get("settings.hooked"), pill.response.rect));
    }

    fn coats_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        ui.horizontal(|ui| {
            ui.label(plain(&texts.get("settings.coat"), colors));
            for (id, label, main, light) in &self.coats {
                let response =
                    swatch(ui, *main, *light, *id == self.prefs.coat).on_hover_text(label.as_str());
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked() && *id != self.prefs.coat {
                    outcome.actions.push(Action::Coat { value: id.clone() });
                }
            }
        });
    }

    fn theme_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        ui.label(plain(&texts.get("settings.theme"), colors));
        let choices =
            Theme::ALL.map(|theme| (theme.id(), texts.get(&format!("theme.{}", theme.id()))));
        if let Some(value) = choose_one(ui, choices, self.prefs.theme.id(), outcome) {
            outcome.actions.push(Action::Theme { value });
        }
    }

    fn patterns(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        ui.label(plain(&texts.get("settings.pattern"), colors));
        let choices = Pattern::ALL.map(|pattern| {
            (
                pattern.id(),
                texts.get(&format!("pattern.{}", pattern.id())),
            )
        });
        if let Some(value) = choose_one(ui, choices, &self.prefs.pattern, outcome) {
            outcome.actions.push(Action::Pattern { value });
        }
    }

    fn languages_row(&self, ui: &mut egui::Ui, texts: &Texts, outcome: &mut Outcome) {
        let colors = colors(ui);
        ui.horizontal(|ui| {
            ui.label(plain(&texts.get("settings.language"), colors));
            for (code, name, texture) in &self.flags {
                let response = flag_button(ui, *texture, *code == self.prefs.language_shown)
                    .on_hover_text(name.as_str());
                outcome.controls.push((name.clone(), response.rect));
                if response.clicked() && *code != self.prefs.language {
                    outcome.actions.push(Action::Language {
                        value: (*code).to_string(),
                    });
                }
            }
        });
    }

    fn version_line(&self, ui: &mut egui::Ui, outcome: &mut Outcome) {
        let colors = colors(ui);
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let label = egui::RichText::new(format!("Pacha {}", self.version))
                    .size(10.5)
                    .italics()
                    .color(colors.muted);
                let response = ui.label(label);
                outcome
                    .controls
                    .push((format!("version {}", self.version), response.rect));
            },
        );
    }
}

pub(super) fn settings(
    ui: &mut egui::Ui,
    view: &PageView,
    tail_x: f32,
    texts: &Texts,
    icons: &PanelIcons,
) -> Outcome {
    let colors = colors(ui);
    let mut outcome = Outcome::default();
    let framed = balloon(ui, tail_x, true, icons, true, |ui| {
        page_title(ui, texts);
        ui.add_space(2.0);
        egui::Frame::new()
            .fill(colors.field)
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(10, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                view.startup_row(ui, texts, &mut outcome);
                rule(ui);
                view.discreet_row(ui, texts, &mut outcome);
                rule(ui);
                view.sound_row(ui, texts, &mut outcome);
                rule(ui);
                view.closing_row(ui, texts, &mut outcome);
            });
        ui.add_space(2.0);
        view.wiring(ui, texts, &mut outcome);
        ui.add_space(4.0);
        view.theme_row(ui, texts, &mut outcome);
        view.coats_row(ui, texts, &mut outcome);
        view.patterns(ui, texts, &mut outcome);
        view.languages_row(ui, texts, &mut outcome);
        ui.add_space(2.0);
        view.version_line(ui, &mut outcome);
    });
    outcome.height = framed.height;
    outcome
        .controls
        .push((texts.get("settings.back"), framed.back));
    if framed.went_back {
        outcome.back = true;
    }
    outcome
        .controls
        .push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
    }
    outcome
}
