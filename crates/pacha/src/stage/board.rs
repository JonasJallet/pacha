use eframe::egui;
use pacha_core::brain::Action;
use pacha_puppet::texts::Texts;
use serde_json::Value;

use super::bubble::CARD_EDGE;
use super::panel::Outcome;
use super::widgets::{
    CALM, INFO, INK, MUTED, PILL, PILL_HOVER, PanelIcons, ROUND, ROW_HOVER, SELECTION, URGENT,
    balloon, draw_icon, round_button, seen_pill, small_pill, tile,
};

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Renaming {
    pub(super) session: String,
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
pub(super) const CROSS_ROOM: f32 = 21.0;
pub(super) const NAME_ROW: f32 = 22.0;
pub(super) const STATE_ROW: f32 = 20.0;
pub(super) const NICKNAME_MAX: usize = 32;

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "split when the stage is reshaped"
)]
pub(super) fn session_row(
    ui: &mut egui::Ui,
    session: &Value,
    discreet: bool,
    texts: &Texts,
    icons: &PanelIcons,
    renaming: &mut Option<Renaming>,
    outcome: &mut Outcome,
    unseen: &dyn Fn(&Value) -> bool,
) {
    let id = session["id"].as_str().unwrap_or("");
    let name = session["name"].as_str().unwrap_or("session");
    let nickname = session["nickname"].as_str();
    let offered = nickname.unwrap_or_else(|| name.strip_suffix('…').map_or(name, str::trim_end));
    let editing = renaming.as_ref().is_some_and(|open| open.session == id);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.y;
    let row = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(width, NAME_ROW + gap + STATE_ROW),
    );
    let hovered = ui.rect_contains_pointer(row);
    outcome.controls.push((format!("row {name}"), row));
    if hovered && !editing && !discreet {
        ui.painter()
            .rect_filled(row.expand2(egui::vec2(4.0, 2.0)), 8.0, ROW_HOVER);
    }
    let color = match session["state"].as_str() {
        Some("permission" | "question" | "failed") => URGENT,
        Some("done") => INFO,
        Some("busy") => CALM,
        _ => MUTED,
    };
    let dot = if session["seen"] == true {
        egui::Color32::from_gray(200)
    } else {
        color
    };
    ui.allocate_ui_with_layout(
        egui::vec2(width, NAME_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let (spot, _) = ui.allocate_exact_size(egui::vec2(11.0, 16.0), egui::Sense::hover());
            ui.painter().circle_filled(spot.center(), 4.5, dot);
            let room = (ui.available_width() - PENCIL - ui.spacing().item_spacing.x).max(10.0);
            if let Some(open) = renaming.as_mut().filter(|open| open.session == id) {
                let field = egui::Id::unique(("nickname", id));
                if open.fresh {
                    let mut edit =
                        egui::text_edit::TextEditState::load(ui.ctx(), field).unwrap_or_default();
                    let length = open.draft.chars().count();
                    edit.cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(length),
                        )));
                    edit.store(ui.ctx(), field);
                    ui.memory_mut(|memory| memory.request_focus(field));
                    open.fresh = false;
                }
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
                ui.painter().rect_filled(rect, NAME_ROW / 2.0, PILL);
                let mut draft = open.draft.clone();
                let edit = egui::TextEdit::singleline(&mut draft)
                    .id(field)
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::proportional(13.5))
                    .text_color(INK)
                    .char_limit(NICKNAME_MAX)
                    .desired_width(room - 18.0);
                let visuals = ui.visuals_mut();
                visuals.text_cursor.stroke.color = INK;
                visuals.selection.bg_fill = SELECTION;
                visuals.selection.stroke.color = INK;
                let response = ui.put(rect.shrink2(egui::vec2(9.0, 2.0)), edit);
                outcome.controls.push((texts.get("table.nickname"), rect));
                open.draft = draft;
                let window = ui.input(|input| input.focused);
                let left = open.held && !window;
                open.held |= window;
                let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
                if escaped || left || response.lost_focus() {
                    let wanted = open
                        .draft
                        .chars()
                        .map(|letter| if letter.is_control() { ' ' } else { letter })
                        .collect::<String>()
                        .trim()
                        .to_string();
                    let before = offered;
                    if !escaped && wanted != before && !(wanted.is_empty() && nickname.is_none()) {
                        outcome.actions.push(Action::Rename {
                            session_id: id.to_string(),
                            name: wanted,
                        });
                    }
                    *renaming = None;
                }
            } else {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
                ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                )
                .add(egui::Label::new(egui::RichText::new(name).size(13.5).color(INK)).truncate());
                let shown = hovered && !discreet && renaming.is_none();
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(PENCIL, PENCIL),
                    if shown {
                        egui::Sense::click()
                    } else {
                        egui::Sense::hover()
                    },
                );
                if shown {
                    let label = format!("{} {name}", texts.get("table.rename"));
                    let over = response.hovered();
                    ui.painter().circle_filled(
                        rect.center(),
                        PENCIL / 2.0,
                        if over { PILL_HOVER } else { PILL },
                    );
                    draw_icon(
                        ui.painter(),
                        icons.pencil,
                        rect.center(),
                        18.0,
                        if over { INK } else { MUTED },
                    );
                    outcome.controls.push((label, rect));
                    if response.on_hover_text(texts.get("table.rename")).clicked() {
                        *renaming = Some(Renaming {
                            session: id.to_string(),
                            draft: offered.to_string(),
                            fresh: true,
                            held: false,
                        });
                        outcome.focus = true;
                    }
                }
            }
        },
    );
    ui.allocate_ui_with_layout(
        egui::vec2(width, STATE_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(21.0);
            if editing && renaming.is_some() {
                ui.label(
                    egui::RichText::new(texts.get("table.renameHelp"))
                        .size(11.5)
                        .color(MUTED),
                );
            } else {
                let label = format!(
                    "{} · {}",
                    session["label"].as_str().unwrap_or(""),
                    session["sinceText"].as_str().unwrap_or("")
                );
                ui.label(egui::RichText::new(label).size(12.0).color(MUTED));
                if unseen(session)
                    && small_pill(ui, &texts.get("bubble.seen"), icons.check).clicked()
                {
                    outcome.actions.push(Action::Seen {
                        session_id: id.to_string(),
                    });
                }
            }
        },
    );
}

pub(super) const PENCIL: f32 = 22.0;

pub(super) fn bubble_waits(renaming: Option<&Renaming>) -> bool {
    renaming.is_some()
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "split when the stage is reshaped"
)]
pub(super) fn table(
    ui: &mut egui::Ui,
    state: &Value,
    tail_x: f32,
    moved: bool,
    yarn_allowed: bool,
    texts: &Texts,
    icons: &PanelIcons,
    renaming: &mut Option<Renaming>,
) -> Outcome {
    let mut outcome = Outcome::default();
    let framed = balloon(ui, tail_x, true, None, |ui| {
        let sessions = state["sessions"].as_array().cloned().unwrap_or_default();
        let unseen = |session: &Value| {
            session["seen"] == false
                && matches!(
                    session["state"].as_str(),
                    Some("permission" | "question" | "failed" | "done")
                )
        };
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(texts.get("table.title"))
                        .size(12.5)
                        .color(MUTED),
                );
                if sessions.iter().any(unseen) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(CROSS_ROOM);
                        let label = texts.get("table.allSeen");
                        let response = seen_pill(ui, &label, icons.seen);
                        outcome.controls.push((label, response.rect));
                        if response.clicked() {
                            outcome.actions.push(Action::SeenAll);
                        }
                    });
                }
            },
        );
        if sessions.is_empty() {
            ui.label(
                egui::RichText::new(texts.get("table.empty"))
                    .size(14.0)
                    .color(INK),
            );
        }
        let shown: Vec<&Value> = sessions.iter().take(8).collect();
        if renaming.as_ref().is_some_and(|open| {
            !shown
                .iter()
                .any(|session| session["id"].as_str() == Some(open.session.as_str()))
        }) {
            *renaming = None;
        }
        let discreet = state["discreet"] == true;
        if discreet {
            *renaming = None;
        }
        for session in shown {
            session_row(
                ui,
                session,
                discreet,
                texts,
                icons,
                renaming,
                &mut outcome,
                &unseen,
            );
        }
        if sessions.len() > 8 {
            ui.label(
                egui::RichText::new(
                    texts.fill("table.more", &[("n", &(sessions.len() - 8).to_string())]),
                )
                .size(12.0)
                .color(MUTED),
            );
        }

        if let Some(line) = quota_line(
            texts,
            state["quota"]["fiveHour"]["pct"].as_f64(),
            state["quota"]["sevenDay"]["pct"].as_f64(),
        ) {
            ui.label(egui::RichText::new(line).size(12.0).color(MUTED));
        }
        let (rule, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 9.0), egui::Sense::hover());
        ui.painter().hline(
            rule.x_range(),
            rule.center().y,
            egui::Stroke::new(1.0, CARD_EDGE),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 12.0) / 3.0;
            let [laser_tip, yarn_tip, corner_tip] = tile_tips(texts, yarn_allowed, moved);
            let tiles = [
                (
                    texts.get("table.laser"),
                    icons.laser,
                    true,
                    laser_tip,
                    Action::Play,
                    true,
                ),
                (
                    texts.get("table.ball"),
                    icons.ball,
                    yarn_allowed,
                    yarn_tip,
                    Action::Yarn,
                    true,
                ),
                (
                    texts.get("table.corner"),
                    icons.corner,
                    moved,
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
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if let Some(health) = state["health"].as_str() {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 2.0 * ROUND - 6.0 - 8.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for line in health.split(" · ") {
                        ui.label(egui::RichText::new(line).size(10.5).color(MUTED));
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (settings_label, quit_label) =
                    (texts.get("table.settings"), texts.get("table.quit"));
                let quit = round_button(ui, icons.quit, true, &quit_label);
                let settings = round_button(ui, icons.settings, false, &settings_label);
                outcome.controls.push((settings_label, settings.rect));
                outcome.controls.push((quit_label, quit.rect));
                if settings.clicked() {
                    outcome.settings = true;
                }
                if quit.clicked() {
                    outcome.quit = true;
                }
            });
        });
    });
    outcome.height = framed.height;
    outcome
        .controls
        .push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
        outcome
            .actions
            .retain(|action| !matches!(action, Action::Rename { .. }));
        *renaming = None;
    }
    outcome
}

pub(super) fn quota_line(
    texts: &Texts,
    five_hour: Option<f64>,
    seven_day: Option<f64>,
) -> Option<String> {
    let part = |label: &str, pct: f64| {
        texts.fill(
            "table.quotaPart",
            &[("label", &texts.get(label)), ("pct", &format!("{pct:.0}"))],
        )
    };
    let parts: Vec<String> = [
        five_hour.map(|pct| part("quota.5h", pct)),
        seven_day.map(|pct| part("quota.7d", pct)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| texts.fill("table.quota", &[("parts", &parts.join(" · "))]))
}
