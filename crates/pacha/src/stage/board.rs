use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::{Action, Board};
use pacha_core::engine::{QuotaLine, QuotaView, SessionLine, SessionState};
use pacha_core::ids::{Nickname, SessionId};

use super::panel::Outcome;
use super::theme::{Palette, colors};
use super::widgets::{
    PanelIcons, ROUND, balloon, draw_icon, round_button, seen_pill, small_pill, tile,
};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Renaming {
    pub(super) session: SessionId,
    pub(super) draft: String,
    pub(super) fresh: bool,
    pub(super) held: bool,
}

pub(super) fn keep_renaming(renaming: &mut Option<Renaming>, menu: bool, page: bool) {
    if !menu || page {
        *renaming = None;
    }
}

pub(super) fn board_holds(hovered: bool, renaming: Option<&Renaming>) -> bool {
    hovered || renaming.is_some_and(|open| open.held)
}

pub(super) fn tile_tips(texts: &Texts, yarn_allowed: bool, moved: bool) -> [String; 3] {
    [
        format!(
            "{} · {}",
            texts.get("table.play"),
            texts.get("table.middleClick")
        ),
        texts.get(if yarn_allowed {
            "table.yarn"
        } else {
            "table.bubbleWaits"
        }),
        texts.get(if moved { "table.home" } else { "table.atHome" }),
    ]
}
const CROSS_ROOM: f32 = 24.0;
const TITLE_ROW: f32 = 18.0;
const NAME_ROW: f32 = 22.0;
const STATE_ROW: f32 = 20.0;
const NICKNAME_MAX: usize = 32;
const PENCIL: f32 = 22.0;

struct Row<'a> {
    session: &'a SessionLine,
    discreet: bool,
    texts: &'a Texts,
    icons: &'a PanelIcons,
}

fn unseen(session: &SessionLine) -> bool {
    !session.seen
        && matches!(
            session.state,
            SessionState::Permission
                | SessionState::Question
                | SessionState::Failed
                | SessionState::Done
        )
}

fn dot_color(session: &SessionLine, colors: &Palette) -> egui::Color32 {
    let color = match session.state {
        SessionState::Permission | SessionState::Question | SessionState::Failed => colors.urgent,
        SessionState::Done => colors.info,
        SessionState::Busy => colors.calm,
        SessionState::Idle => colors.muted,
    };
    if session.seen { colors.edge } else { color }
}

fn select_all(ui: &egui::Ui, field: egui::Id, open: &Renaming) {
    let mut edit = egui::text_edit::TextEditState::load(ui.ctx(), field).unwrap_or_default();
    let length = open.draft.chars().count();
    edit.cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(length),
        )));
    edit.store(ui.ctx(), field);
    ui.memory_mut(|memory| memory.request_focus(field));
}

impl Row<'_> {
    fn nickname(&self) -> Option<&str> {
        self.session.nickname.as_ref().map(Nickname::as_str)
    }

    fn offered(&self) -> &str {
        let name = self.session.name.as_str();
        self.nickname()
            .unwrap_or_else(|| name.strip_suffix('…').map_or(name, str::trim_end))
    }

    fn name_line(
        &self,
        ui: &mut egui::Ui,
        hovered: bool,
        renaming: &mut Option<Renaming>,
        outcome: &mut Outcome,
    ) {
        let colors = colors(ui);
        let (spot, _) = ui.allocate_exact_size(egui::vec2(11.0, 16.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(spot.center(), 4.5, dot_color(self.session, colors));
        let room = (ui.available_width() - PENCIL - ui.spacing().item_spacing.x).max(10.0);
        if let Some(open) = renaming
            .as_mut()
            .filter(|open| open.session == self.session.id)
        {
            if self.field_is_left(ui, room, open, outcome) {
                *renaming = None;
            }
        } else {
            self.show_name(ui, room);
            self.pencil(ui, hovered, renaming, outcome);
        }
    }

    fn field_is_left(
        &self,
        ui: &mut egui::Ui,
        room: f32,
        open: &mut Renaming,
        outcome: &mut Outcome,
    ) -> bool {
        let colors = colors(ui);
        let field = egui::Id::unique(("nickname", self.session.id.as_str()));
        if open.fresh {
            select_all(ui, field, open);
            open.fresh = false;
        }
        let (rect, _) = ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
        ui.painter().rect_filled(rect, NAME_ROW / 2.0, colors.field);
        let mut draft = open.draft.clone();
        let edit = egui::TextEdit::singleline(&mut draft)
            .id(field)
            .frame(egui::Frame::NONE)
            .font(egui::FontId::proportional(13.5))
            .text_color(colors.ink)
            .char_limit(NICKNAME_MAX)
            .desired_width(room - 18.0);
        let visuals = ui.visuals_mut();
        visuals.text_cursor.stroke.color = colors.ink;
        visuals.selection.bg_fill = colors.selection;
        visuals.selection.stroke.color = colors.ink;
        let response = ui.put(rect.shrink2(egui::vec2(9.0, 2.0)), edit);
        outcome
            .controls
            .push((self.texts.get("table.nickname"), rect));
        open.draft = draft;
        let window = ui.input(|input| input.focused);
        let left = open.held && !window;
        open.held |= window;
        let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
        let closes = escaped || left || response.lost_focus();
        if closes {
            let wanted = open
                .draft
                .chars()
                .map(|letter| if letter.is_control() { ' ' } else { letter })
                .collect::<String>()
                .trim()
                .to_string();
            let before = self.offered();
            if !escaped && wanted != before && !(wanted.is_empty() && self.nickname().is_none()) {
                outcome.actions.push(Action::Rename {
                    session_id: self.session.id.clone(),
                    name: wanted,
                });
            }
        }
        closes
    }

    fn show_name(&self, ui: &mut egui::Ui, room: f32) {
        let colors = colors(ui);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        )
        .add(
            egui::Label::new(
                egui::RichText::new(&self.session.name)
                    .size(13.5)
                    .color(colors.ink),
            )
            .truncate(),
        );
    }

    fn pencil(
        &self,
        ui: &mut egui::Ui,
        hovered: bool,
        renaming: &mut Option<Renaming>,
        outcome: &mut Outcome,
    ) {
        let colors = colors(ui);
        let shown = hovered && !self.discreet && renaming.is_none();
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(PENCIL, PENCIL),
            if shown {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        if shown {
            let label = format!("{} {}", self.texts.get("table.rename"), self.session.name);
            let over = response.hovered();
            ui.painter().circle_filled(
                rect.center(),
                PENCIL / 2.0,
                if over {
                    colors.field_over
                } else {
                    colors.field
                },
            );
            draw_icon(
                ui.painter(),
                self.icons.pencil,
                rect.center(),
                18.0,
                if over { colors.ink } else { colors.muted },
            );
            outcome.controls.push((label, rect));
            if response
                .on_hover_text(self.texts.get("table.rename"))
                .clicked()
            {
                *renaming = Some(Renaming {
                    session: self.session.id.clone(),
                    draft: self.offered().to_string(),
                    fresh: true,
                    held: false,
                });
                outcome.focus = true;
            }
        }
    }

    fn state_line(&self, ui: &mut egui::Ui, typing: bool, outcome: &mut Outcome) {
        let colors = colors(ui);
        ui.add_space(21.0);
        if typing {
            ui.label(
                egui::RichText::new(self.texts.get("table.renameHelp"))
                    .size(11.5)
                    .color(colors.muted),
            );
        } else {
            let label = format!("{} · {}", self.session.label, self.session.since_text);
            ui.label(egui::RichText::new(label).size(12.0).color(colors.muted));
            if unseen(self.session)
                && small_pill(ui, &self.texts.get("bubble.seen"), self.icons.check).clicked()
            {
                outcome.actions.push(Action::Seen {
                    session_id: self.session.id.clone(),
                });
            }
        }
    }
}

fn session_row(
    ui: &mut egui::Ui,
    row: &Row,
    renaming: &mut Option<Renaming>,
    outcome: &mut Outcome,
) {
    let colors = colors(ui);
    let editing = renaming
        .as_ref()
        .is_some_and(|open| open.session == row.session.id);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.y;
    let area = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(width, NAME_ROW + gap + STATE_ROW),
    );
    let hovered = ui.rect_contains_pointer(area);
    outcome
        .controls
        .push((format!("row {}", row.session.name), area));
    if hovered && !editing && !row.discreet {
        ui.painter()
            .rect_filled(area.expand2(egui::vec2(4.0, 2.0)), 8.0, colors.row);
    }
    ui.allocate_ui_with_layout(
        egui::vec2(width, NAME_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| row.name_line(ui, hovered, renaming, outcome),
    );
    let typing = editing && renaming.is_some();
    ui.allocate_ui_with_layout(
        egui::vec2(width, STATE_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| row.state_line(ui, typing, outcome),
    );
}

pub(super) fn bubble_waits(renaming: Option<&Renaming>) -> bool {
    renaming.is_some()
}

pub(super) struct TableView<'a> {
    pub(super) board: Option<&'a Board>,
    pub(super) tail_x: f32,
    pub(super) moved: bool,
    pub(super) yarn_allowed: bool,
    pub(super) texts: &'a Texts,
    pub(super) icons: &'a PanelIcons,
}

impl TableView<'_> {
    fn header(&self, ui: &mut egui::Ui, sessions: &[SessionLine], outcome: &mut Outcome) {
        let line = egui::vec2(ui.available_width(), TITLE_ROW);
        let (line, _) = ui.allocate_exact_size(line, egui::Sense::hover());
        let around = egui::UiBuilder::new()
            .max_rect(line.expand2(egui::vec2(0.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        let ui = &mut ui.new_child(around);
        ui.label(
            egui::RichText::new(self.texts.get("table.title"))
                .size(12.5)
                .color(colors(ui).muted),
        );
        if sessions.iter().any(unseen) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(CROSS_ROOM);
                let label = self.texts.get("table.allSeen");
                let response = seen_pill(ui, &label, self.icons.seen);
                outcome.controls.push((label, response.rect));
                if response.clicked() {
                    outcome.actions.push(Action::SeenAll);
                }
            });
        }
    }

    fn rows(
        &self,
        ui: &mut egui::Ui,
        sessions: &[SessionLine],
        renaming: &mut Option<Renaming>,
        outcome: &mut Outcome,
    ) {
        let colors = colors(ui);
        if sessions.is_empty() {
            ui.label(
                egui::RichText::new(self.texts.get("table.empty"))
                    .size(14.0)
                    .color(colors.ink),
            );
        }
        let shown = sessions.get(..8).unwrap_or(sessions);
        if renaming
            .as_ref()
            .is_some_and(|open| !shown.iter().any(|session| session.id == open.session))
        {
            *renaming = None;
        }
        let discreet = self.board.is_some_and(|board| board.view.discreet);
        if discreet {
            *renaming = None;
        }
        for session in shown {
            let row = Row {
                session,
                discreet,
                texts: self.texts,
                icons: self.icons,
            };
            session_row(ui, &row, renaming, outcome);
        }
        if sessions.len() > 8 {
            let hidden = sessions.len() - 8;
            let count = hidden.to_string();
            let more = if hidden == 1 {
                self.texts.fill("table.more.one", &[("n", &count)])
            } else {
                self.texts.fill("table.more", &[("n", &count)])
            };
            ui.label(egui::RichText::new(more).size(12.0).color(colors.muted));
        }
    }

    fn quota(&self, ui: &mut egui::Ui) {
        let colors = colors(ui);
        if let Some(line) = self
            .board
            .and_then(|board| quota_line(self.texts, &board.view.quota))
        {
            ui.label(egui::RichText::new(line).size(12.0).color(colors.muted));
        }
    }

    fn tiles(&self, ui: &mut egui::Ui, outcome: &mut Outcome) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 12.0) / 3.0;
            let [laser_tip, yarn_tip, corner_tip] =
                tile_tips(self.texts, self.yarn_allowed, self.moved);
            let tiles = [
                (
                    self.texts.get("table.laser"),
                    self.icons.laser,
                    true,
                    laser_tip,
                    Action::Play,
                    true,
                ),
                (
                    self.texts.get("table.ball"),
                    self.icons.ball,
                    self.yarn_allowed,
                    yarn_tip,
                    Action::Yarn,
                    true,
                ),
                (
                    self.texts.get("table.corner"),
                    self.icons.corner,
                    self.moved,
                    corner_tip,
                    Action::ResetHome,
                    false,
                ),
            ];
            for (label, icon, enabled, tip, action, closes) in tiles {
                let response = tile(ui, width, &label, icon, enabled, &tip);
                outcome.controls.push((label, response.rect));
                if enabled && response.clicked() {
                    outcome.actions.push(action);
                    outcome.close_menu |= closes;
                }
            }
        });
    }

    fn health(&self, ui: &mut egui::Ui) {
        let colors = colors(ui);
        if let Some(board) = self.board.filter(|board| !board.health.is_empty()) {
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - 2.0 * ROUND - 6.0 - 8.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                for line in board.health.split(" · ") {
                    ui.label(egui::RichText::new(line).size(10.5).color(colors.muted));
                }
            });
        }
    }

    fn round_buttons(&self, ui: &mut egui::Ui, outcome: &mut Outcome) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (settings_label, quit_label) = (
                self.texts.get("table.settings"),
                self.texts.get("table.quit"),
            );
            let quit = round_button(ui, self.icons.quit, true, &quit_label);
            let settings = round_button(ui, self.icons.settings, false, &settings_label);
            outcome.controls.push((settings_label, settings.rect));
            outcome.controls.push((quit_label, quit.rect));
            if settings.clicked() {
                outcome.settings = true;
            }
            if quit.clicked() {
                outcome.quit = true;
            }
        });
    }
}

fn separator(ui: &mut egui::Ui) {
    let colors = colors(ui);
    let (rule, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 9.0), egui::Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        egui::Stroke::new(1.0, colors.rule),
    );
}

pub(super) fn table(
    ui: &mut egui::Ui,
    view: &TableView,
    renaming: &mut Option<Renaming>,
) -> Outcome {
    let mut outcome = Outcome::default();
    let framed = balloon(ui, view.tail_x, true, view.icons, false, |ui| {
        let sessions = view
            .board
            .map_or(&[][..], |board| board.view.sessions.as_slice());
        view.header(ui, sessions, &mut outcome);
        view.rows(ui, sessions, renaming, &mut outcome);
        view.quota(ui);
        separator(ui);
        view.tiles(ui, &mut outcome);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            view.health(ui);
            view.round_buttons(ui, &mut outcome);
        });
    });
    outcome.height = framed.height;
    outcome
        .controls
        .push((view.texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
        outcome
            .actions
            .retain(|action| !matches!(action, Action::Rename { .. }));
        *renaming = None;
    }
    outcome
}

pub(super) fn quota_line(texts: &Texts, quota: &QuotaView) -> Option<String> {
    let part = |label: &str, line: Option<QuotaLine>| {
        let pct = line.map(|line| line.pct).filter(|pct| pct.is_finite())? + 0.0;
        Some(texts.fill(
            "table.quotaPart",
            &[("label", &texts.get(label)), ("pct", &format!("{pct:.0}"))],
        ))
    };
    let parts: Vec<String> = [
        part("quota.5h", quota.five_hour),
        part("quota.7d", quota.seven_day),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| texts.fill("table.quota", &[("parts", &parts.join(" · "))]))
}
