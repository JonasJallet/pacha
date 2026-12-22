use std::sync::Arc;

use eframe::egui;
use pacha_core::brain::Action;
use pacha_puppet::texts::Texts;
use serde_json::Value;

use super::panel::{CardScroll, Outcome};
use super::widgets::{
    INK, MUTED, PanelIcons, QUIT, SOFT, URGENT, WIRED, balloon, big_button, pill,
};

#[derive(Debug, Clone)]
pub(super) struct Bubble {
    pub(super) id: u64,
    pub(super) session: Option<String>,
    pub(super) lines: Vec<String>,
    pub(super) actions: bool,
    pub(super) choices: Vec<(String, Action)>,
    pub(super) decision: Option<Decision>,
    pub(super) armed_since: Option<f64>,
    pub(super) pressed_at: Option<f64>,
    pub(super) open: bool,
    pub(super) revealed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Decision {
    pub(super) request_id: String,
    pub(super) kind: String,
    pub(super) tool: String,
    pub(super) name: String,
    pub(super) lines: Vec<CardLine>,
    pub(super) choices: Vec<String>,
    pub(super) masked: bool,
    pub(super) truncated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CardLine {
    pub(super) text: String,
    pub(super) tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tone {
    Plain,
    Muted,
    Removed,
    Added,
}

pub(super) const CARD_CLOSED: usize = 3;
pub(super) const CARD_OPEN: usize = 8;
pub(super) const ARM_SECONDS: f64 = 0.5;
pub(super) const CARD_FILL: egui::Color32 = egui::Color32::from_rgb(0xf4, 0xed, 0xe7);
pub(super) const CARD_EDGE: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xda, 0xd1);

pub(super) fn decision(data: &Value) -> Option<Decision> {
    let value = data.get("decision").filter(|value| value.is_object())?;
    let text = |key: &str| value[key].as_str().unwrap_or("").to_string();
    let request_id = value["requestId"]
        .as_str()
        .filter(|id| !id.is_empty())?
        .to_string();
    let lines = value["lines"].as_array().map_or_default(|lines| {
        lines
            .iter()
            .filter_map(|line| {
                let tone = match line["tone"].as_str() {
                    Some("muted") => Tone::Muted,
                    Some("removed") => Tone::Removed,
                    Some("added") => Tone::Added,
                    _ => Tone::Plain,
                };
                Some(CardLine {
                    text: line["text"].as_str()?.to_string(),
                    tone,
                })
            })
            .collect()
    });
    let choices = value["choices"].as_array().map_or_default(|labels| {
        labels
            .iter()
            .filter_map(|label| label.as_str().map(String::from))
            .collect()
    });
    Some(Decision {
        request_id,
        kind: text("kind"),
        tool: text("tool"),
        name: text("name"),
        lines,
        choices,
        masked: value["masked"].as_bool().unwrap_or(false),
        truncated: value["truncated"].as_bool().unwrap_or(false),
    })
}

pub(super) fn card_view(rows: usize, open: bool) -> (usize, bool) {
    (
        rows.min(if open { CARD_OPEN } else { CARD_CLOSED }),
        rows > CARD_CLOSED,
    )
}

pub(super) fn card_scrolls(rows: usize, open: bool) -> bool {
    rows > if open { CARD_OPEN } else { CARD_CLOSED }
}

pub(super) fn more_below(content: f32, offset: f32, height: f32) -> bool {
    content - offset - height > 1.0
}

pub(super) fn armed(since: Option<f64>, now: f64) -> bool {
    since.is_some_and(|since| now - since >= ARM_SECONDS)
}

pub(super) fn accepts(press_start: Option<f64>, since: Option<f64>) -> bool {
    matches!((press_start, since), (Some(press), Some(since)) if press - since >= ARM_SECONDS)
}

pub(super) fn header_widths(available: f32, name: f32, tool: f32) -> (f32, f32) {
    let tool = tool.min(available * 0.45);
    (name.min(available - tool - 7.0).max(0.0), tool)
}

pub(super) fn allow_enabled(masked: bool, revealed: bool, armed: bool) -> bool {
    armed && (!masked || revealed)
}

pub(super) fn wide(letter: char) -> bool {
    matches!(letter as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6)
}

pub(super) fn answer_fits(labels: &[String]) -> bool {
    (2..=3).contains(&labels.len())
        && labels.iter().all(|label| {
            label
                .chars()
                .map(|letter| if wide(letter) { 2 } else { 1 })
                .sum::<usize>()
                <= 14
        })
}

pub(super) fn choices(data: &Value) -> Vec<(String, Action)> {
    data["choices"].as_array().map_or_default(|list| {
        list.iter()
            .filter_map(|choice| {
                let action = match choice["action"]["type"].as_str()? {
                    "hookup" => Action::Hookup,
                    "hookupLater" => Action::HookupLater,
                    _ => return None,
                };
                Some((choice["label"].as_str()?.to_string(), action))
            })
            .collect()
    })
}

pub(super) fn read_bubble(data: &Value) -> Bubble {
    Bubble {
        id: data["id"].as_u64().unwrap_or(0),
        session: data["sessionId"].as_str().map(String::from),
        lines: data["lines"].as_array().map_or_default(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(String::from))
                .collect()
        }),
        actions: data["actions"].as_bool().unwrap_or(false),
        choices: choices(data),
        decision: decision(data),
        armed_since: None,
        pressed_at: None,
        open: false,
        revealed: false,
    }
}

pub(super) fn close_action(bubble: &Bubble) -> Action {
    match &bubble.session {
        Some(session) => Action::Seen {
            session_id: session.clone(),
        },
        None => Action::BubbleClosed {
            id: Some(bubble.id),
        },
    }
}

const CROSS: f32 = 26.0;

pub(super) fn card(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    outcome: &mut Outcome,
) {
    let hidden = decision.masked && !bubble.revealed;
    let inner = ui.available_width() - 2.0 * 10.0 - 2.0;
    let (galley, scrolls) = lay_out(ui, card_text(decision, hidden), inner, bubble.open);
    let rows = galley.rows.len();
    let row = galley.size().y / rows.max(1) as f32;
    let (visible, long) = card_view(rows, bubble.open);
    let shown = egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(egui::Stroke::new(1.0, CARD_EDGE))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(inner);
            show_text(ui, bubble.id, &galley, visible as f32 * row, scrolls)
        });
    let (offset, content, height) = shown.inner;
    if scrolls {
        outcome.card_scroll = Some(CardScroll {
            area: shown.response.rect,
            offset,
            room: (content - height).max(0.0),
        });
    }
    if long && !bubble.open && !hidden && more_below(content, offset, height) {
        fade_the_end(ui, shown.response.rect.shrink(1.0));
    }
    if decision.truncated && !hidden {
        say_it_is_cut(ui, texts);
    }
    let toggles = card_toggles(bubble, decision, texts, long && !hidden);
    if toggles.is_empty() {
        return;
    }
    show_toggles(ui, toggles, bubble, outcome);
}

fn card_text(decision: &Decision, hidden: bool) -> egui::text::LayoutJob {
    let font = egui::FontId::monospace(13.0);
    let mut job = egui::text::LayoutJob::default();
    let format = |color: egui::Color32| egui::TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    if hidden {
        job.append("•••••• ••• ••••••••", 0.0, format(SOFT));
    } else {
        for (index, line) in decision.lines.iter().enumerate() {
            let color = match line.tone {
                Tone::Plain => INK,
                Tone::Muted => MUTED,
                Tone::Removed => QUIT,
                Tone::Added => WIRED,
            };
            let text = if index + 1 < decision.lines.len() {
                format!("{}\n", line.text)
            } else {
                line.text.clone()
            };
            job.append(&text, 0.0, format(color));
        }
    }
    job
}

fn lay_out(
    ui: &egui::Ui,
    mut job: egui::text::LayoutJob,
    inner: f32,
    open: bool,
) -> (Arc<egui::Galley>, bool) {
    job.wrap.max_width = inner;
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job.clone()));
    let scrolls = card_scrolls(galley.rows.len(), open);
    if scrolls {
        job.wrap.max_width = inner - 12.0;
        galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
    }
    (galley, scrolls)
}

fn show_text(
    ui: &mut egui::Ui,
    id: u64,
    galley: &Arc<egui::Galley>,
    height: f32,
    scrolls: bool,
) -> (f32, f32, f32) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
    let area = egui::ScrollArea::vertical()
        .id_salt(("card", id))
        .max_height(height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .scroll_source(if scrolls {
            egui::scroll_area::ScrollSource::ALL
        } else {
            egui::scroll_area::ScrollSource::NONE
        })
        .scroll_bar_visibility(if scrolls {
            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
        } else {
            egui::scroll_area::ScrollBarVisibility::AlwaysHidden
        })
        .show(ui, |ui| {
            ui.add(egui::Label::new(galley.clone()).selectable(false));
        });
    (
        area.state.clamped_offset().y,
        area.content_size.y,
        area.inner_rect.height(),
    )
}

fn fade_the_end(ui: &egui::Ui, rect: egui::Rect) {
    let painter = ui.painter();
    for step in 0..6 {
        let top = rect.bottom() - 22.0 + step as f32 * 3.0;
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), top),
            egui::pos2(rect.right(), (top + 3.0).min(rect.bottom() - 6.0)),
        );
        painter.rect_filled(
            band,
            0.0,
            CARD_FILL.gamma_multiply(0.15 + 0.15 * step as f32),
        );
    }
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 6.0), rect.max),
        egui::CornerRadius {
            sw: 7,
            se: 7,
            ..Default::default()
        },
        CARD_FILL,
    );
}

fn say_it_is_cut(ui: &mut egui::Ui, texts: &Texts) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(texts.get("bubble.cut"))
                .size(11.5)
                .italics()
                .color(MUTED),
        )
        .wrap(),
    );
}

fn card_toggles(
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    long: bool,
) -> Vec<(String, bool)> {
    let mut toggles = Vec::new();
    if decision.masked {
        toggles.push((
            texts.get(if bubble.revealed {
                "bubble.hide"
            } else {
                "bubble.show"
            }),
            true,
        ));
    }
    if long {
        toggles.push((
            texts.get(if bubble.open {
                "bubble.less"
            } else {
                "bubble.more"
            }),
            false,
        ));
    }
    toggles
}

fn show_toggles(
    ui: &mut egui::Ui,
    toggles: Vec<(String, bool)>,
    bubble: &Bubble,
    outcome: &mut Outcome,
) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 18.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            for (label, reveal) in toggles {
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(&label).size(12.0).color(MUTED))
                        .frame(false),
                );
                outcome.controls.push((label, response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    if reveal {
                        outcome.bubble_revealed = Some(!bubble.revealed);
                    } else {
                        outcome.bubble_open = Some(!bubble.open);
                    }
                }
            }
        },
    );
}

#[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
pub(super) fn speech(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    tail_x: f32,
    texts: &Texts,
    icons: &PanelIcons,
) -> Outcome {
    let mut outcome = Outcome::default();
    let (now, pressed_now) = ui.input(|input| {
        (
            input.time,
            input.pointer.primary_pressed().then_some(input.time),
        )
    });
    outcome.bubble_pressed = pressed_now;
    let ready = armed(bubble.armed_since, now);
    let pressed_in_time = accepts(pressed_now.or(bubble.pressed_at), bubble.armed_since);
    let framed = balloon(ui, tail_x, !bubble.actions, None, |ui| {
        if bubble.actions {
            let seen = texts.get("bubble.seen");
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 22.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let response = pill(ui, &seen, icons.check);
                    outcome.controls.push((seen.clone(), response.rect));
                    if (bubble.decision.is_none() || pressed_in_time)
                        && response.clicked_by(egui::PointerButton::Primary)
                    {
                        outcome.actions.push(close_action(bubble));
                    }
                    if let Some(decision) = &bubble.decision {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, URGENT);
                            let tool = format!(
                                "· {}",
                                if decision.kind == "question" {
                                    texts.get("bubble.question")
                                } else {
                                    decision.tool.clone()
                                }
                            );
                            let measure = |text: &str, font: egui::FontId| {
                                ui.painter()
                                    .layout_no_wrap(text.to_string(), font, INK)
                                    .size()
                                    .x
                                    + 1.0
                            };
                            let name_width =
                                measure(&decision.name, egui::FontId::proportional(13.0));
                            let tool_width = measure(&tool, egui::FontId::proportional(13.0));
                            let (name_room, tool_room) = header_widths(
                                ui.available_width() - 8.0 - 7.0,
                                name_width,
                                tool_width,
                            );
                            ui.allocate_ui(egui::vec2(name_room, 18.0), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&decision.name)
                                            .size(13.0)
                                            .strong()
                                            .color(INK),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            });
                            ui.allocate_ui(egui::vec2(tool_room, 18.0), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&tool).size(13.0).color(MUTED),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            });
                        });
                    }
                },
            );
        }
        for (index, line) in bubble.lines.iter().enumerate() {
            if index == 0 {
                let text = egui::RichText::new(line).size(15.0).color(INK);
                let width = ui.available_width() - if bubble.actions { 0.0 } else { CROSS };
                ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
                    ui.add(egui::Label::new(text).wrap())
                });
            } else {
                ui.add(egui::Label::new(egui::RichText::new(line).size(13.0).color(MUTED)).wrap());
            }
        }
        if let Some(decision) = &bubble.decision {
            if !decision.lines.is_empty() {
                card(ui, bubble, decision, texts, &mut outcome);
            }
            let gap = 8.0;
            let answer = |label: &String| Action::Answer {
                request_id: decision.request_id.clone(),
                label: label.clone(),
            };
            let decide = |value: &str| Action::Decide {
                request_id: decision.request_id.clone(),
                value: value.into(),
            };
            let answers: Vec<(String, Action, bool, bool)> = if decision.kind == "question" {
                if answer_fits(&decision.choices) {
                    decision
                        .choices
                        .iter()
                        .enumerate()
                        .map(|(index, label)| (label.clone(), answer(label), index == 0, ready))
                        .collect()
                } else {
                    Vec::new()
                }
            } else {
                vec![
                    (texts.get("bubble.deny"), decide("deny"), false, ready),
                    (
                        texts.get("bubble.allow"),
                        decide("allow"),
                        true,
                        allow_enabled(decision.masked, bubble.revealed, ready),
                    ),
                ]
            };
            if !answers.is_empty() {
                ui.add_space(2.0);
                let width = (ui.available_width() - gap * (answers.len() - 1) as f32)
                    / answers.len() as f32;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (label, action, primary, enabled) in answers {
                        let response = big_button(ui, &label, width, primary, enabled);
                        outcome.controls.push((label, response.rect));
                        if enabled
                            && pressed_in_time
                            && response.clicked_by(egui::PointerButton::Primary)
                        {
                            outcome.actions.push(action);
                        }
                    }
                });
            }
        }
        if !bubble.choices.is_empty() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (index, (label, action)) in bubble.choices.iter().enumerate() {
                    let text = egui::RichText::new(label).size(13.0).color(if index == 0 {
                        INK
                    } else {
                        MUTED
                    });
                    let response = ui.button(text);
                    outcome.controls.push((label.clone(), response.rect));
                    if response.clicked() {
                        outcome.actions.push(action.clone());
                        outcome.actions.push(Action::BubbleClosed {
                            id: Some(bubble.id),
                        });
                    }
                }
            });
        }
    });
    outcome.height = framed.height;
    if !bubble.actions {
        outcome
            .controls
            .push((texts.get("common.close"), framed.cross));
    }
    if framed.closed {
        outcome.actions.push(Action::BubbleClosed {
            id: Some(bubble.id),
        });
    }
    outcome
}
