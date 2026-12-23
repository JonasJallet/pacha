use std::sync::Arc;

use crate::texts::Texts;
use eframe::egui;
use eframe::egui::emath::GuiRounding;
use pacha_core::brain::Action;
use pacha_core::engine::{self, Choice, ChoiceAction, DecisionCard, Verdict};
use pacha_core::ids::{RequestId, SessionId};
use pacha_core::reader::{Label, Line, RequestKind, Tone, buttons_fit};

use super::panel::{CardScroll, Outcome};
use super::widgets::{
    INK, MUTED, PanelIcons, QUIT, SOFT, URGENT, WIRED, balloon, big_button, big_label_width, pill,
};

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one bubble, not the phases of one thing"
)]
pub(super) struct Bubble {
    pub(super) id: u64,
    pub(super) session: Option<SessionId>,
    pub(super) lines: Vec<String>,
    pub(super) actions: bool,
    pub(super) choices: Vec<(String, Action)>,
    pub(super) decision: Option<Decision>,
    pub(super) armed_since: Option<f64>,
    pub(super) pressed_at: Option<f64>,
    pub(super) open: bool,
    pub(super) revealed: bool,
    pub(super) written: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Decision {
    pub(super) request_id: RequestId,
    pub(super) kind: RequestKind,
    pub(super) tool: String,
    pub(super) name: String,
    pub(super) folder: Option<String>,
    pub(super) lines: Vec<Line>,
    pub(super) choices: Vec<Label>,
    pub(super) masked: bool,
    pub(super) truncated: bool,
    pub(super) unread: bool,
}

pub(super) const QUESTION_SIZE: f32 = 15.0;
pub(super) const FOLDER_SIZE: f32 = 11.5;

pub(super) const CARD_CLOSED: usize = 3;
pub(super) const CARD_OPEN: usize = 8;
pub(super) const CARD_MOST: usize = 16;
pub(super) const CARD_EDGE_ROOM: f32 = 7.0;
pub(super) const ARM_SECONDS: f64 = 0.5;
pub(super) const CARD_FILL: egui::Color32 = egui::Color32::from_rgb(0xf4, 0xed, 0xe7);
pub(super) const CARD_EDGE: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xda, 0xd1);

pub(super) fn decision(card: DecisionCard) -> Decision {
    let unread = card.truncated && card.lines.is_empty();
    Decision {
        request_id: card.request_id,
        kind: card.kind,
        tool: card.tool,
        name: card.name,
        folder: card.folder,
        lines: card.lines,
        choices: card.choices.unwrap_or_default(),
        masked: card.masked,
        truncated: card.truncated,
        unread,
    }
}

fn card_limit(open: bool, red: usize) -> usize {
    let (least, after) = if open {
        (CARD_OPEN, 8)
    } else {
        (CARD_CLOSED, 2)
    };
    least.max(red + after).min(CARD_MOST)
}

pub(super) fn card_view(rows: usize, open: bool, red: usize) -> (usize, bool) {
    let closed = card_limit(false, red);
    let more = rows > closed && closed < card_limit(true, red);
    (rows.min(card_limit(open, red)), more)
}

pub(super) fn card_scrolls(rows: usize, open: bool, red: usize) -> bool {
    rows > card_limit(open, red)
}

pub(super) fn red_lines(decision: &Decision, hidden: bool) -> usize {
    let can_run = matches!(decision.kind, RequestKind::Command | RequestKind::Other);
    if hidden || !can_run {
        return 0;
    }
    let is_red = |line: &&Line| line.tone == Tone::Removed;
    decision.lines.iter().take_while(is_red).count()
}

fn red_rows(galley: &egui::Galley, lines: usize) -> usize {
    let mut left = lines;
    let is_red = |row: &&egui::epaint::text::PlacedRow| {
        let red = left > 0;
        left -= usize::from(red && row.ends_with_newline);
        red
    };
    galley.rows.iter().take_while(is_red).count()
}

pub(super) fn more_below(content: f32, top: f32, height: f32) -> bool {
    content - top - height > 1.0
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

pub(super) fn choices(offered: Option<Vec<Choice>>) -> Vec<(String, Action)> {
    offered
        .into_iter()
        .flatten()
        .map(|choice| {
            let action = match choice.action {
                ChoiceAction::Hookup => Action::Hookup,
                ChoiceAction::HookupLater => Action::HookupLater,
            };
            (choice.label, action)
        })
        .collect()
}

pub(super) fn read_bubble(bubble: engine::Bubble) -> Bubble {
    Bubble {
        id: bubble.id,
        session: bubble.session_id,
        lines: bubble.lines,
        actions: bubble.actions,
        choices: choices(bubble.choices),
        decision: bubble.decision.map(decision),
        armed_since: None,
        pressed_at: None,
        open: false,
        revealed: false,
        written: false,
    }
}

pub(super) fn close_action(bubble: &Bubble) -> Action {
    match &bubble.session {
        Some(session) => Action::Seen {
            session_id: session.clone(),
        },
        None => Action::BubbleClosed { id: bubble.id },
    }
}

const CROSS: f32 = 26.0;
const STEP_IN: f32 = 10.0;

fn is_hidden(bubble: &Bubble, decision: &Decision) -> bool {
    decision.masked && !bubble.revealed
}

pub(super) fn card(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    outcome: &mut Outcome,
) {
    let hidden = is_hidden(bubble, decision);
    let inner = ui.available_width() - 2.0 * 5.0 - 2.0;
    let red = red_lines(decision, hidden);
    let job = card_text(decision, hidden);
    let (galley, scrolls, red) = lay_out(ui, job, inner, bubble.open, red);
    let rows = galley.rows.len();
    let row = galley.size().y / rows.max(1) as f32;
    let (visible, long) = card_view(rows, bubble.open, red);
    let shown = egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(egui::Stroke::new(1.0, CARD_EDGE))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(5, 0))
        .show(ui, |ui| {
            ui.set_width(inner);
            show_text(ui, bubble.id, &galley, visible as f32 * row, scrolls)
        });
    let (offset, top, content, height) = shown.inner;
    if scrolls {
        outcome.card_scroll = Some(CardScroll {
            area: shown.response.rect,
            offset,
            room: (content - height).max(0.0),
        });
    }
    if scrolls && more_below(content, top, height) {
        fade_the_end(ui, shown.response.rect.shrink(1.0));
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
    red_lines: usize,
) -> (Arc<egui::Galley>, bool, usize) {
    job.wrap.max_width = inner - STEP_IN;
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job.clone()));
    let mut red = red_rows(&galley, red_lines);
    let scrolls = card_scrolls(galley.rows.len(), open, red);
    if scrolls {
        job.wrap.max_width = inner - STEP_IN - 12.0;
        galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
        red = red_rows(&galley, red_lines);
    }
    step_in(&mut galley);
    (galley, scrolls, red)
}

fn step_in(galley: &mut Arc<egui::Galley>) {
    let mut continued = false;
    for row in &mut Arc::make_mut(galley).rows {
        if continued {
            row.pos.x += STEP_IN;
        }
        continued = !row.ends_with_newline;
    }
}

fn mark_what_goes_on(painter: &egui::Painter, from: egui::Pos2, galley: &egui::Galley) {
    for pair in galley.rows.windows(2) {
        let [before, row] = pair else { continue };
        if before.ends_with_newline {
            continue;
        }
        let place = row.rect().translate(from.to_vec2());
        let line = egui::Rect::from_x_y_ranges(from.x - 4.0..=from.x - 2.0, place.y_range());
        if line.intersects(painter.clip_rect()) {
            painter.rect_filled(line, 0.0, SOFT);
        }
    }
}

fn show_folder(ui: &mut egui::Ui, folder: &str) {
    let font = egui::FontId::proportional(FOLDER_SIZE);
    let width = ui.available_width() - STEP_IN;
    let mut job = egui::text::LayoutJob::simple(folder.to_owned(), font, MUTED, width);
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
    step_in(&mut galley);
    let label = ui.add(egui::Label::new(galley.clone()).selectable(false));
    mark_what_goes_on(ui.painter(), label.rect.min, &galley);
}

fn top_of_the_nearest_row(galley: &egui::Galley, offset: f32) -> f32 {
    let tops = galley.rows.iter().map(|row| row.pos.y);
    tops.min_by(|one, other| (one - offset).abs().total_cmp(&(other - offset).abs()))
        .unwrap_or_default()
}

fn show_text(
    ui: &mut egui::Ui,
    id: u64,
    galley: &Arc<egui::Galley>,
    height: f32,
    scrolls: bool,
) -> (f32, f32, f32, f32) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
    let place = ui.available_rect_before_wrap();
    let first_row = place.min + egui::vec2(0.0, CARD_EDGE_ROOM);
    let rows = egui::Rect::from_min_size(first_row, egui::vec2(place.width(), height));
    let rooms = egui::vec2(0.0, 2.0 * CARD_EDGE_ROOM);
    let first_row = first_row.round_to_pixels(ui.pixels_per_point());
    let area = egui::ScrollArea::vertical()
        .id_salt(("card", id))
        .max_height(height + rooms.y)
        .scroll_bar_rect(rows)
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
        .show_viewport(ui, |ui, seen| {
            ui.allocate_exact_size(galley.size() + rooms, egui::Sense::hover());
            let top = top_of_the_nearest_row(galley, seen.top());
            let from = first_row - egui::vec2(0.0, top);
            let (margin, letters) = ui.clip_rect().split_left_right_at_x(from.x - 2.0);
            let painter = ui.painter();
            painter
                .with_clip_rect(letters)
                .galley(from, galley.clone(), INK);
            let margin = margin.shrink2(egui::vec2(0.0, CARD_EDGE_ROOM / 2.0));
            mark_what_goes_on(&painter.with_clip_rect(margin), from, galley);
            top
        });
    (
        area.state.clamped_offset().y,
        area.inner,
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
    let (middle, low) = (rect.center().x, rect.bottom() - 2.0);
    let arrow = [(-5.0, -3.0), (0.0, 0.0), (5.0, -3.0)];
    painter.line(
        arrow.map(|(x, y)| egui::pos2(middle + x, low + y)).into(),
        egui::Stroke::new(1.5, MUTED),
    );
}

fn say_what_is_missing(ui: &mut egui::Ui, decision: &Decision, texts: &Texts) {
    let note = texts.get(if decision.unread {
        "bubble.unread"
    } else {
        "bubble.cut"
    });
    ui.add(egui::Label::new(egui::RichText::new(note).size(11.5).italics().color(MUTED)).wrap());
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

struct Speech<'a> {
    bubble: &'a Bubble,
    texts: &'a Texts,
    icons: &'a PanelIcons,
    ready: bool,
    pressed_in_time: bool,
}

impl Speech<'_> {
    fn header(&self, ui: &mut egui::Ui, outcome: &mut Outcome) {
        let seen = self.texts.get("bubble.seen");
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 22.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let response = pill(ui, &seen, self.icons.check);
                outcome.controls.push((seen.clone(), response.rect));
                if (self.bubble.decision.is_none() || self.pressed_in_time)
                    && response.clicked_by(egui::PointerButton::Primary)
                {
                    outcome.actions.push(close_action(self.bubble));
                }
                if let Some(decision) = &self.bubble.decision {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        card_title(ui, decision, self.texts);
                    });
                }
            },
        );
    }

    fn answers(&self, decision: &Decision) -> Vec<(String, Action, bool, bool)> {
        let answer = |label: &Label| Action::Answer {
            request_id: decision.request_id.clone(),
            label: label.sent.clone(),
        };
        let decide = |value| Action::Decide {
            request_id: decision.request_id.clone(),
            value,
        };
        if decision.kind == RequestKind::Question {
            if buttons_fit(&decision.choices) {
                decision
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(index, label)| {
                        (label.shown.clone(), answer(label), index == 0, self.ready)
                    })
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            vec![
                (
                    self.texts.get("bubble.deny"),
                    decide(Verdict::Deny),
                    false,
                    self.ready,
                ),
                (
                    self.texts.get("bubble.allow"),
                    decide(Verdict::Allow),
                    true,
                    allow_enabled(decision.masked, self.bubble.revealed, self.ready),
                ),
            ]
        }
    }

    fn show_answers(&self, ui: &mut egui::Ui, decision: &Decision, outcome: &mut Outcome) {
        let gap = 8.0;
        let answers = self.answers(decision);
        if !answers.is_empty() {
            ui.add_space(2.0);
            let row = ui.available_width();
            let share = (row - gap * (answers.len() - 1) as f32) / answers.len() as f32;
            let too_wide = answers
                .iter()
                .any(|(label, _, primary, _)| big_label_width(ui, label, *primary) > share);
            let (width, layout) = if too_wide {
                (row, egui::Layout::top_down(egui::Align::Min))
            } else {
                (share, egui::Layout::left_to_right(egui::Align::Center))
            };
            ui.allocate_ui_with_layout(egui::vec2(row, 34.0), layout, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                for (label, action, primary, enabled) in answers {
                    let response = big_button(ui, &label, width, primary, enabled);
                    outcome.controls.push((label, response.rect));
                    if enabled
                        && self.pressed_in_time
                        && response.clicked_by(egui::PointerButton::Primary)
                    {
                        outcome.actions.push(action);
                    }
                }
            });
        }
    }

    fn show_choices(&self, ui: &mut egui::Ui, outcome: &mut Outcome) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            for (index, (label, action)) in self.bubble.choices.iter().enumerate() {
                let text = egui::RichText::new(label).size(13.0).color(if index == 0 {
                    INK
                } else {
                    MUTED
                });
                let response = ui.button(text);
                outcome.controls.push((label.clone(), response.rect));
                if self.pressed_in_time && response.clicked_by(egui::PointerButton::Primary) {
                    outcome.actions.push(action.clone());
                    outcome
                        .actions
                        .push(Action::BubbleClosed { id: self.bubble.id });
                }
            }
        });
    }
}

fn card_title(ui: &mut egui::Ui, decision: &Decision, texts: &Texts) {
    ui.spacing_mut().item_spacing.x = 7.0;
    let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(dot.center(), 4.0, URGENT);
    let tool = format!(
        "· {}",
        if decision.kind == RequestKind::Question {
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
    let name_width = measure(&decision.name, egui::FontId::proportional(13.0));
    let tool_width = measure(&tool, egui::FontId::proportional(13.0));
    let (name_room, tool_room) =
        header_widths(ui.available_width() - 8.0 - 7.0, name_width, tool_width);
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
            egui::Label::new(egui::RichText::new(&tool).size(13.0).color(MUTED))
                .truncate()
                .selectable(false),
        );
    });
}

fn show_lines(ui: &mut egui::Ui, bubble: &Bubble) {
    for (index, line) in bubble.lines.iter().enumerate() {
        if index == 0 {
            let text = egui::RichText::new(line).size(QUESTION_SIZE).color(INK);
            let width = ui.available_width() - if bubble.actions { 0.0 } else { CROSS };
            ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
                ui.add(egui::Label::new(text).wrap())
            });
        } else {
            ui.add(egui::Label::new(egui::RichText::new(line).size(13.0).color(MUTED)).wrap());
        }
    }
}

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
    let speech = Speech {
        bubble,
        texts,
        icons,
        ready: armed(bubble.armed_since, now),
        pressed_in_time: accepts(pressed_now.or(bubble.pressed_at), bubble.armed_since),
    };
    let framed = balloon(ui, tail_x, !bubble.actions, None, |ui| {
        if bubble.actions {
            speech.header(ui, &mut outcome);
        }
        show_lines(ui, bubble);
        if let Some(decision) = &bubble.decision {
            let hidden = is_hidden(bubble, decision);
            if let Some(folder) = decision.folder.as_ref().filter(|_| !hidden) {
                show_folder(ui, folder);
            }
            if !decision.lines.is_empty() {
                card(ui, bubble, decision, texts, &mut outcome);
            }
            if decision.truncated && (!hidden || decision.lines.is_empty()) {
                say_what_is_missing(ui, decision, texts);
            }
            speech.show_answers(ui, decision, &mut outcome);
        }
        if !bubble.choices.is_empty() {
            speech.show_choices(ui, &mut outcome);
        }
    });
    outcome.height = framed.height;
    if !bubble.actions {
        outcome
            .controls
            .push((texts.get("common.close"), framed.cross));
    }
    if framed.closed {
        outcome.actions.push(Action::BubbleClosed { id: bubble.id });
    }
    outcome
}
