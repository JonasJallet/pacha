use std::ops::Range;

use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::engine::{self, Choice, ChoiceAction, DecisionCard, Verdict};
use pacha_core::ids::{RequestId, SessionId};
use pacha_core::reader::{Label, Line, RequestKind, buttons_fit};

use super::card::{card, is_hidden, say_what_is_missing, show_folder};
use super::panel::Outcome;
use super::widgets::{INK, MUTED, PanelIcons, URGENT, balloon, big_button, big_label_width, pill};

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
    pub(super) text_at: Option<Range<usize>>,
    pub(super) unread: bool,
}

pub(super) const QUESTION_SIZE: f32 = 15.0;

pub(super) const ARM_SECONDS: f64 = 0.5;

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
        text_at: card.text_at,
        unread,
    }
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
