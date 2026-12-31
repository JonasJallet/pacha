use std::time::{Duration, Instant};

use crate::fonts::MEDIUM;
use crate::texts::{Texts, languages};
use eframe::egui;
use pacha_core::brain::{Action, Board};
use pacha_core::engine::folder_has_only_the_cut_mark;
use pacha_core::reader::{
    FLAG_ROOM, FOLDER_ROOM, Line, QUESTION_ROOM, RequestKind, Tone, buttons_fit,
};
use pacha_desk::error::DeskError;
use pacha_puppet::flags;
use serde_json::json;

use super::board::{Renaming, TableView, board_holds, keep_renaming, table};
use super::bubble::{ARM_SECONDS, Bubble, QUESTION_SIZE, armed, quota_told, speech};
use super::card::{FOLDER_SIZE, red_lines};
use super::input::{button_events, quiet_keys};
use super::letters::Letters;
use super::settings::{PageView, mascot_pixmap, settings};
use super::theme::heavier;
use super::widgets::{PanelIcons, SIDE, UNDER, icon_scale, panel_icons};
use super::window::{ABOVE, TALL, panel};
use super::{Stage, note};
use crate::veil::{After, Veil};

pub(super) const PANEL_WIDTH: f32 = 300.0;
pub(super) const PANEL_WINDOW: f32 = PANEL_WIDTH + 2.0 * SIDE;
pub(super) const CARD_SIZE: f32 = 12.5;
const PANEL: &str = "pacha-panel";
const AHEAD: f32 = 26.0;
pub(super) const OVER: f32 = 18.0;
const BEFORE_THE_TAIL: f32 = 139.0;
const GROW: f64 = 0.22;
const SHRINK: f64 = 0.14;

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one frame, not the phases of one thing"
)]
pub(super) struct Outcome {
    pub(super) actions: Vec<Action>,
    pub(super) close_menu: bool,
    pub(super) quit: bool,
    pub(super) height: f32,
    pub(super) controls: Vec<(String, egui::Rect)>,
    pub(super) settings: bool,
    pub(super) back: bool,
    pub(super) startup: Option<bool>,
    pub(super) volume_draft: Option<u8>,
    pub(super) try_volume: Option<u8>,
    hovered: bool,
    hidden: bool,
    pub(super) bubble_open: Option<bool>,
    pub(super) bubble_revealed: Option<bool>,
    pub(super) bubble_pressed: Option<f64>,
    pub(super) card_scroll: Option<CardScroll>,
    pub(super) focus: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct CardScroll {
    pub(super) area: egui::Rect,
    pub(super) offset: f32,
    pub(super) room: f32,
}

#[derive(Debug, Clone, Copy)]
struct Spot {
    place: egui::Pos2,
    height: f32,
    tail_x: f32,
}

impl Spot {
    fn zoom(&self, ui: &egui::Ui, size: f32) {
        let tip = egui::pos2(self.tail_x, self.height - UNDER);
        let about = egui::emath::TSTransform::new(tip.to_vec2() * (1.0 - size), size);
        ui.ctx()
            .graphics_mut(|drawn| drawn.entry(ui.layer_id()).transform(about));
    }

    fn holds(&self, window: Option<egui::Rect>) -> bool {
        window.is_some_and(|rect| {
            (rect.left() - self.place.x).abs() <= 1.0
                && (rect.top() - self.place.y).abs() <= 1.0
                && (rect.width() - PANEL_WINDOW).abs() <= 1.0
                && (rect.height() - self.height).abs() <= 1.0
        })
    }
}

#[derive(Debug, Clone)]
pub(super) struct Parting {
    menu: bool,
    page: bool,
    bubble: Option<Bubble>,
    spot: Spot,
    since: Option<f64>,
}

fn arrival(share: f64) -> f32 {
    let along = |first: f64, second: f64, at: f64| {
        let left = 1.0 - at;
        3.0 * left * left * at * first + 3.0 * left * at * at * second + at * at * at
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..14 {
        let middle = f64::midpoint(low, high);
        if along(0.2, 0.4, middle) < share {
            low = middle;
        } else {
            high = middle;
        }
    }
    along(1.25, 1.0, high) as f32
}

struct Shown<'a> {
    menu: bool,
    page: Option<PageView>,
    board: Option<&'a Board>,
    bubble: Option<&'a Bubble>,
    quota: Option<f32>,
    moved: bool,
    yarn_allowed: bool,
    tail_x: f32,
    texts: &'a Texts,
    icons: Option<PanelIcons>,
}

impl Shown<'_> {
    fn draw(&self, ui: &mut egui::Ui, renaming: &mut Option<Renaming>) -> Outcome {
        let icons = self.icons.as_ref();
        if let (Some(page), Some(icons)) = (&self.page, icons) {
            settings(ui, page, self.tail_x, self.texts, icons)
        } else if let (true, Some(icons)) = (self.menu, icons) {
            let view = TableView {
                board: self.board,
                tail_x: self.tail_x,
                moved: self.moved,
                yarn_allowed: self.yarn_allowed,
                texts: self.texts,
                icons,
            };
            table(ui, &view, renaming)
        } else if let (Some(bubble), Some(icons)) = (self.bubble, icons) {
            speech(ui, bubble, self.quota, self.tail_x, self.texts, icons)
        } else {
            Outcome::default()
        }
    }
}

fn note_the_pointer(ui: &egui::Ui, stage_now: f64) {
    let (hover, pressed, released) = ui.input(|input| {
        (
            input.pointer.hover_pos(),
            input.pointer.any_pressed(),
            input.pointer.any_released(),
        )
    });
    if pressed || released {
        note(&format!(
            "panel: pointer {hover:?}, press {pressed}, release {released}, size {:?}",
            ui.max_rect().size()
        ));
    }
    for line in button_events(ui.ctx()) {
        note(&format!("panel at {stage_now:.3} s: {line}"));
    }
}

impl Stage {
    pub(super) fn panel(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.anchor else { return };
        let spot = self.panel_spot(anchor);
        let builder = panel("Pacha")
            .with_inner_size([PANEL_WINDOW, spot.height])
            .with_position(spot.place);
        let fresh = self.panel_comes_back(ctx);
        let stage_now = self.time();
        self.veil_a_new_panel(fresh, spot.height, stage_now);
        #[cfg(all(unix, not(target_os = "macos")))]
        if fresh {
            self.clear_tries = 3;
        }
        let mut veil = self.panel_veil.take();
        let menu = self.menu;
        self.load_icons(ctx);
        if menu && self.page {
            self.load_flags(ctx);
            self.load_mascot(ctx);
        }
        self.write_out_the_card(ctx);
        self.dress_the_panel(ctx, fresh);
        let seen = Parting {
            menu,
            page: menu && self.page,
            bubble: self.bubble.clone(),
            spot,
            since: None,
        };
        let mut renaming = self.renaming.take();
        keep_renaming(&mut renaming, menu, self.page);
        let shown = self.shown(&seen);
        let trace = self.trace;
        let mut born = self.born;
        let calm = self.look.still;
        let mut outcome = ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(PANEL),
            builder,
            |ui, _class| {
                let in_place = spot.holds(ui.input(|input| input.viewport().inner_rect));
                let hidden = veil
                    .as_mut()
                    .is_some_and(|veil| veil.after(in_place, stage_now) == After::Hidden);
                if hidden {
                    ui.set_invisible();
                } else {
                    born = born.or(Some(stage_now));
                }
                quiet_keys(ui.ctx(), renaming.is_some());
                if trace {
                    note_the_pointer(ui, stage_now);
                }
                let mut outcome = shown.draw(ui, &mut renaming);
                outcome.hovered = ui.input(|input| input.pointer.hover_pos().is_some());
                outcome.hidden = hidden;
                let age = born.map_or(0.0, |born| (stage_now - born) / GROW);
                if !calm && !hidden && age < 1.0 {
                    spot.zoom(ui, 0.55 + 0.45 * arrival(age));
                    ui.ctx().request_repaint();
                }
                outcome
            },
        );
        self.born = born;
        self.parting = (!outcome.hidden && !calm).then_some(seen);
        self.renaming = renaming;
        #[cfg(all(unix, not(target_os = "macos")))]
        self.let_the_panel_type();
        if outcome.focus {
            self.ask_for_the_keyboard(ctx);
        }
        self.show_or_veil_the_panel(ctx, &outcome, veil, stage_now);
        self.keep_the_card(ctx, &outcome, menu, fresh);
        self.send(std::mem::take(&mut outcome.actions));
        if self.trace {
            self.note_the_controls(&outcome);
        }
        self.follow_the_clicks(&outcome);
        self.close_in_time(ctx, outcome.hovered);
        self.tell_the_hover(outcome.hovered);
        if !self.menu {
            self.page = false;
        }
        if outcome.quit {
            self.quit = true;
        }
    }

    fn shown<'a>(&'a self, seen: &'a Parting) -> Shown<'a> {
        Shown {
            menu: seen.menu,
            page: seen.page.then(|| self.page_view()),
            board: self.board.as_ref(),
            quota: self
                .board
                .as_ref()
                .zip(seen.bubble.as_ref())
                .and_then(|(board, bubble)| quota_told(bubble.kind, &board.view.quota)),
            bubble: seen.bubble.as_ref(),
            moved: self.home.is_some(),
            yarn_allowed: self.bubble.is_none(),
            tail_x: seen.spot.tail_x,
            texts: &self.texts,
            icons: self.panel_icons.as_ref().map(|(_, _, icons)| *icons),
        }
    }

    pub(super) fn panel_leaves(&mut self, ctx: &egui::Context) {
        let now = self.time();
        let Some(parting) = self.parting.as_mut() else {
            return;
        };
        let gone = (now - *parting.since.get_or_insert(now)) / SHRINK;
        if gone >= 1.0 {
            self.parting = None;
            return;
        }
        let Some(parting) = self.parting.as_ref() else {
            return;
        };
        let (spot, shown) = (parting.spot, self.shown(parting));
        let builder = panel("Pacha")
            .with_inner_size([PANEL_WINDOW, spot.height])
            .with_position(spot.place);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of(PANEL),
            builder,
            |ui, _class| {
                ui.set_opacity(1.0 - gone as f32);
                shown.draw(ui, &mut None);
                spot.zoom(ui, 1.0 - 0.3 * (gone * gone) as f32);
            },
        );
        ctx.request_repaint();
    }

    fn write_out_the_card(&mut self, ctx: &egui::Context) {
        let Some(bubble) = self.bubble.as_mut().filter(|bubble| !bubble.written) else {
            return;
        };
        let Some(decision) = &mut bubble.decision else {
            return;
        };
        let mut card = Letters::new(ctx, egui::FontId::monospace(CARD_SIZE));
        let mut around = Letters::new(ctx, egui::FontId::proportional(13.0));
        let mut asking = Letters::new(ctx, heavier(ctx, MEDIUM, QUESTION_SIZE));
        for line in &mut decision.lines {
            line.text = card.written(&line.text);
        }
        let flags = red_lines(decision, false);
        for flag in decision.lines.iter_mut().take(flags) {
            if let Some(start) = card.start_of(&flag.text, CARD_SIZE, FLAG_ROOM) {
                flag.text = start;
                decision.truncated = true;
            }
        }
        let asked = bubble.lines.first().cloned().unwrap_or_default();
        let tool = around.written(&decision.tool);
        for line in &mut bubble.lines {
            *line = match decision.kind {
                RequestKind::Question => asking.written(line),
                _ => line.replacen(&decision.tool, &tool, 1),
            };
        }
        if decision.kind == RequestKind::Question
            && let Some(question) = bubble.lines.first_mut()
            && let Some(start) = asking.start_of(question, QUESTION_SIZE, QUESTION_ROOM)
        {
            *question = start;
            let lines = &mut decision.lines;
            if lines.iter().all(|line| line.tone != Tone::Plain) {
                let is_red = |line: &&Line| line.tone == Tone::Removed;
                let flags = lines.iter().take_while(is_red).count();
                let text = card.written(&asked);
                let tone = Tone::Plain;
                lines.insert(flags, Line { text, tone });
                decision.text_at = Some(flags..flags + 1);
            }
        }
        decision.tool = tool;
        decision.name = around.written(&decision.name);
        if let Some(folder) = &mut decision.folder {
            let already_cut = folder_has_only_the_cut_mark(folder);
            *folder = around.written(folder);
            if let Some(ends) = around.ends_of(folder, FOLDER_SIZE, FOLDER_ROOM, already_cut) {
                *folder = ends;
            }
        }
        let labels = decision.choices.clone();
        for label in &mut decision.choices {
            label.shown = around.written(&label.shown);
        }
        if buttons_fit(&labels) && !buttons_fit(&decision.choices) {
            decision.choices.clear();
            decision.lines.extend(labels.iter().map(|label| Line {
                text: card.written(&label.shown),
                tone: Tone::Muted,
            }));
        }
        bubble.written = true;
    }

    fn panel_spot(&self, anchor: egui::Rect) -> Spot {
        let scale = self.look.scale();
        let ahead = if self.actor.is_right() { AHEAD } else { -AHEAD };
        let tip = egui::pos2(
            anchor.center().x + ahead * scale,
            anchor.top() + (ABOVE - TALL - OVER) * scale,
        );
        let (least, top, most) = self.screen.map_or((0.0, 0.0, f32::INFINITY), |screen| {
            (screen.left, screen.top, screen.left + screen.width)
        });
        let left = (tip.x - BEFORE_THE_TAIL - SIDE)
            .min(most - PANEL_WINDOW)
            .max(least);
        let height = self.panel_height;
        Spot {
            place: egui::pos2(left, (tip.y + UNDER - height).max(top)),
            height,
            tail_x: tip.x - left,
        }
    }

    fn panel_comes_back(&mut self, ctx: &egui::Context) -> bool {
        let frame_nr = ctx.cumulative_frame_nr();
        let fresh = self.panel_seen.is_none_or(|seen| seen + 1 < frame_nr);
        self.panel_seen = Some(frame_nr);
        fresh
    }

    fn veil_a_new_panel(&mut self, fresh: bool, height: f32, stage_now: f64) {
        let kind = (
            self.menu,
            self.menu && self.page,
            if self.menu {
                None
            } else {
                self.bubble.as_ref().map(|bubble| bubble.id)
            },
        );
        let same =
            |(menu, _, bubble): &(bool, bool, Option<u64>)| (*menu, *bubble) == (kind.0, kind.2);
        if fresh || !self.panel_kind.as_ref().is_some_and(same) {
            self.born = None;
        }
        if fresh || self.panel_kind != Some(kind) {
            self.panel_veil = Some(Veil::new((PANEL_WINDOW, height), stage_now));
        }
        self.panel_kind = Some(kind);
    }

    fn load_icons(&mut self, ctx: &egui::Context) {
        let icon_scale = icon_scale(ctx.pixels_per_point());
        if self
            .panel_icons
            .as_ref()
            .is_none_or(|(scale, _, _)| (*scale - icon_scale).abs() > 1e-3)
        {
            self.panel_icons =
                panel_icons(ctx, icon_scale).map(|(handles, icons)| (icon_scale, handles, icons));
        }
    }

    fn load_flags(&mut self, ctx: &egui::Context) {
        if self.flag_textures.is_empty() {
            for (code, name) in languages() {
                if let Some(pixmap) = flags::flag(code, 40) {
                    let image = egui::ColorImage::from_rgba_premultiplied([40, 40], pixmap.data());
                    self.flag_textures.push((
                        code,
                        name,
                        ctx.load_texture(
                            format!("flag-{code}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        ),
                    ));
                }
            }
        }
    }

    fn load_mascot(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        if self
            .mascot
            .as_ref()
            .is_none_or(|(known, _)| (*known - ppp).abs() > 0.01)
        {
            let height = (12.0 * ppp).round().max(5.0) as u32;
            self.mascot = mascot_pixmap(height).map(|pixmap| {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                (
                    ppp,
                    ctx.load_texture("claude-code", image, egui::TextureOptions::LINEAR),
                )
            });
        }
    }

    fn page_view(&self) -> PageView {
        PageView {
            coats: self
                .coats
                .names()
                .into_iter()
                .filter_map(|id| {
                    let (main, light) = self.coats.swatch(id)?;
                    Some((
                        id.to_string(),
                        self.texts.get(&format!("coat.{id}")),
                        main,
                        light,
                    ))
                })
                .collect(),
            prefs: self.prefs.clone(),
            volume: self.volume_draft.unwrap_or(self.prefs.volume),
            startup_on: self.startup_on,
            startup_note: self.startup_note.clone(),
            version: self.version,
            flags: self
                .flag_textures
                .iter()
                .map(|(code, name, texture)| (*code, name.clone(), texture.id()))
                .collect(),
            mascot: self
                .mascot
                .as_ref()
                .map(|(ppp, texture)| (texture.id(), texture.size_vec2() / *ppp)),
        }
    }

    fn ask_for_the_keyboard(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd_to(
            egui::ViewportId::from_hash_of(PANEL),
            egui::ViewportCommand::Focus,
        );
        if self.trace {
            note("panel: asks for the keyboard");
        }
    }

    fn show_or_veil_the_panel(
        &mut self,
        ctx: &egui::Context,
        outcome: &Outcome,
        mut veil: Option<Veil>,
        stage_now: f64,
    ) {
        if !outcome.hidden && veil.take().is_some() && self.trace {
            note(&format!("panel: shown at {stage_now:.3} s"));
        }
        if (outcome.height - self.panel_height).abs() > 0.5 && outcome.height > 0.0 {
            self.panel_height = outcome.height;
            match veil.as_mut() {
                Some(veil) => {
                    veil.retarget((PANEL_WINDOW, outcome.height));
                }
                None => veil = Some(Veil::new((PANEL_WINDOW, outcome.height), stage_now)),
            }
        }
        if veil.is_some() {
            ctx.request_repaint();
        }
        self.panel_veil = veil;
    }

    fn keep_the_card(&mut self, ctx: &egui::Context, outcome: &Outcome, menu: bool, fresh: bool) {
        let egui_now = ctx.input(|input| input.time);
        if let Some(bubble) = self.bubble.as_mut() {
            if menu || fresh {
                bubble.armed_since = None;
            }
            if let Some(open) = outcome.bubble_open {
                bubble.open = open;
            }
            if let Some(revealed) = outcome.bubble_revealed {
                bubble.revealed = revealed;
                bubble.armed_since = Some(egui_now);
            }
            if let Some(pressed) = outcome.bubble_pressed {
                bubble.pressed_at = Some(pressed);
            }
            if bubble.armed_since.is_none() && !outcome.hidden && !menu {
                bubble.armed_since = Some(egui_now);
            }
            if !menu && bubble.decision.is_some() && !armed(bubble.armed_since, egui_now) {
                let left = bubble
                    .armed_since
                    .map_or(ARM_SECONDS, |since| ARM_SECONDS - (egui_now - since));
                ctx.request_repaint_after(Duration::from_secs_f64(left.max(0.02)));
            }
        }
    }

    fn send(&mut self, actions: Vec<Action>) {
        for action in actions {
            if self.trace {
                note(&format!("gesture: {}", json!(action)));
            }
            if matches!(action, Action::BubbleClosed { .. }) {
                self.bubble = None;
            }
            self.cat.action(action);
        }
    }

    fn note_the_controls(&mut self, outcome: &Outcome) {
        let controls: Vec<(String, [i32; 4])> = outcome
            .controls
            .iter()
            .map(|(label, rect)| {
                (
                    label.clone(),
                    [rect.left(), rect.top(), rect.width(), rect.height()]
                        .map(|value| value.round() as i32),
                )
            })
            .collect();
        if controls != self.noted {
            for (label, [x, y, width, height]) in &controls {
                note(&format!("control \"{label}\" {x} {y} {width} {height}"));
            }
            self.noted = controls;
        }
        let scroll = outcome.card_scroll.map(|scroll| {
            [
                scroll.area.left(),
                scroll.area.top(),
                scroll.area.width(),
                scroll.area.height(),
                scroll.offset,
                scroll.room,
            ]
            .map(|value| value.round() as i32)
        });
        if scroll != self.scroll_noted {
            if let Some([x, y, width, height, offset, room]) = scroll {
                note(&format!(
                    "card {x} {y} {width} {height} scrolled {offset} of {room}"
                ));
            }
            self.scroll_noted = scroll;
        }
    }

    fn follow_the_clicks(&mut self, outcome: &Outcome) {
        if outcome.settings {
            self.page = true;
            self.startup_note = None;
            self.read_startup();
        }
        if outcome.back {
            self.page = false;
        }
        if let Some(enable) = outcome.startup {
            let result = self.startup.set(&self.startup.target(), enable);
            self.read_startup();
            self.startup_note =
                startup_note(&self.texts, enable, self.startup_on, result.as_ref().err());
        }
        if let Some(volume) = outcome.volume_draft {
            self.volume_draft = Some(volume);
        }
        if let Some(volume) = outcome.try_volume {
            self.volume_draft = None;
            self.voice.set(self.prefs.sound, volume);
            let result = self.voice.play("mrrp");
            if self.trace {
                note(&format!(
                    "sound: mrrp at volume {volume}{}",
                    result.err().map_or_default(|error| format!(" ({error})"))
                ));
            }
        }
        if outcome.close_menu {
            self.menu = false;
        }
    }

    fn close_in_time(&mut self, ctx: &egui::Context, hovered: bool) {
        if self.menu {
            if board_holds(hovered, self.renaming.as_ref()) {
                self.panel_deadline = None;
            } else if self.panel_deadline.is_none() {
                self.panel_deadline = self
                    .prefs
                    .close_ms
                    .map(|ms| Instant::now() + Duration::from_millis(u64::from(ms)));
            }
            if let Some(deadline) = self.panel_deadline {
                let now = Instant::now();
                if now >= deadline {
                    self.menu = false;
                    ctx.request_repaint();
                    if self.trace {
                        note("panel: closed by itself");
                    }
                } else {
                    ctx.request_repaint_after(deadline - now);
                }
            }
        }
        if !self.menu {
            self.panel_deadline = None;
        }
    }

    fn tell_the_hover(&mut self, hovered: bool) {
        if !self.menu && self.bubble.is_some() && hovered != self.bubble_hover {
            self.bubble_hover = hovered;
            self.cat.action(Action::BubbleHover { on: hovered });
        }
    }

    fn read_startup(&mut self) {
        self.startup_on = self.startup.enabled();
        if self.trace {
            note(&format!(
                "settings: autostart {}",
                if self.startup_on { "yes" } else { "no" }
            ));
        }
    }
}

pub(super) fn startup_note(
    texts: &Texts,
    wanted: bool,
    now: bool,
    error: Option<&DeskError>,
) -> Option<String> {
    match error {
        Some(error) => Some(error.to_string()),
        None if wanted != now => Some(texts.get("settings.refused")),
        None => None,
    }
}
