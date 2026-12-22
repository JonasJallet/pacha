use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::Action;
use pacha_puppet::flags;
use pacha_puppet::texts::{Texts, languages};
use serde_json::json;

use super::board::{board_holds, keep_renaming, table};
use super::bubble::{ARM_SECONDS, armed, speech};
use super::input::{button_events, quiet_keys};
use super::settings::{PageView, mascot_pixmap, settings};
use super::widgets::{icon_scale, panel_icons};
use super::window::{EARS, TOP, overlay};
use super::{Stage, note};
use crate::veil::{After, Veil};

pub(super) const PANEL_WIDTH: f32 = 300.0;

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "split when the stage is reshaped"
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

impl Stage {
    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    pub(super) fn panel(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.anchor else { return };
        let scale = self.look.scale(&self.model);
        let tip = egui::pos2(
            anchor.left() + 185.0 * scale,
            anchor.top() + (TOP + EARS - 4.0) * scale,
        );
        let left = (anchor.right() - PANEL_WIDTH).min(tip.x - 60.0).max(0.0);
        let height = self.panel_height;
        let place = egui::pos2(left, tip.y - height);
        let builder = overlay("Pacha")
            .with_inner_size([PANEL_WIDTH, height])
            .with_position(place);
        let frame_nr = ctx.cumulative_frame_nr();
        let fresh = self.panel_seen.is_none_or(|seen| seen + 1 < frame_nr);
        self.panel_seen = Some(frame_nr);
        let kind = (
            self.menu,
            self.menu && self.page,
            if self.menu {
                None
            } else {
                self.bubble.as_ref().map(|bubble| bubble.id)
            },
        );
        let now = self.time();
        if fresh || self.panel_kind != Some(kind) {
            self.panel_veil = Some(Veil::new((PANEL_WIDTH, height), now));
        }
        self.panel_kind = Some(kind);
        #[cfg(all(unix, not(target_os = "macos")))]
        if fresh {
            self.clear_tries = 3;
        }
        let mut veil = self.panel_veil.take();
        let (bubble, state, menu, moved) = (
            self.bubble.clone(),
            self.state.clone(),
            self.menu,
            self.home.is_some(),
        );
        let yarn_allowed = self.bubble.is_none();
        let icon_scale = icon_scale(ctx.pixels_per_point());
        if self
            .panel_icons
            .as_ref()
            .is_none_or(|(scale, _, _)| (*scale - icon_scale).abs() > 1e-3)
        {
            self.panel_icons =
                panel_icons(ctx, icon_scale).map(|(handles, icons)| (icon_scale, handles, icons));
        }
        let icons = self.panel_icons.as_ref().map(|(_, _, icons)| *icons);
        if menu && self.page && self.flag_textures.is_empty() {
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
        let ppp = ctx.pixels_per_point();
        if menu
            && self.page
            && self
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
        let page = (menu && self.page).then(|| PageView {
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
        });
        let tail_x = tip.x - left;
        let mut renaming = self.renaming.take();
        keep_renaming(&mut renaming, menu, self.page);
        let trace = self.trace;
        let texts = &self.texts;
        let clock = now;
        let outcome = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("pacha-panel"), builder, |ui, _class| {
            let in_place = ui.input(|input| input.viewport().inner_rect).is_some_and(|rect| {
                (rect.left() - place.x).abs() <= 1.0 && (rect.top() - place.y).abs() <= 1.0 && (rect.width() - PANEL_WIDTH).abs() <= 1.0 && (rect.height() - height).abs() <= 1.0
            });
            let hidden = veil.as_mut().is_some_and(|veil| veil.after(in_place, clock) == After::Hidden);
            if hidden {
                ui.set_invisible();
            }
            quiet_keys(ui.ctx(), renaming.is_some());
            if trace {
                let (hover, pressed, released) = ui.input(|input| (input.pointer.hover_pos(), input.pointer.any_pressed(), input.pointer.any_released()));
                if pressed || released {
                    note(&format!("panel: pointer {hover:?}, press {pressed}, release {released}, size {:?}", ui.max_rect().size()));
                }
                for line in button_events(ui.ctx()) {
                    note(&format!("panel at {clock:.3} s: {line}"));
                }
            }
            let mut outcome = if let (Some(page), Some(icons)) = (&page, icons.as_ref()) {
                settings(ui, page, tail_x, texts, icons)
            } else if let (true, Some(icons)) = (menu, icons.as_ref()) {
                table(ui, &state, tail_x, moved, yarn_allowed, texts, icons, &mut renaming)
            } else if let (Some(bubble), Some(icons)) = (&bubble, icons.as_ref()) {
                speech(ui, bubble, tail_x, texts, icons)
            } else {
                Outcome::default()
            };
            outcome.hovered = ui.input(|input| input.pointer.hover_pos().is_some());
            outcome.hidden = hidden;
            outcome
        });
        self.renaming = renaming;
        if outcome.focus {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::from_hash_of("pacha-panel"),
                egui::ViewportCommand::Focus,
            );
            if trace {
                note("panel: asks for the keyboard");
            }
        }
        if !outcome.hidden && veil.take().is_some() && trace {
            note(&format!("panel: shown at {now:.3} s"));
        }
        if (outcome.height - self.panel_height).abs() > 0.5 && outcome.height > 0.0 {
            self.panel_height = outcome.height;
            match veil.as_mut() {
                Some(veil) => {
                    veil.retarget((PANEL_WIDTH, outcome.height));
                }
                None => veil = Some(Veil::new((PANEL_WIDTH, outcome.height), now)),
            }
        }
        if veil.is_some() {
            ctx.request_repaint();
        }
        self.panel_veil = veil;
        let clock = ctx.input(|input| input.time);
        if let Some(bubble) = self.bubble.as_mut() {
            if let Some(open) = outcome.bubble_open {
                bubble.open = open;
            }
            if let Some(revealed) = outcome.bubble_revealed {
                bubble.revealed = revealed;
                bubble.armed_since = Some(clock);
            }
            if let Some(pressed) = outcome.bubble_pressed {
                bubble.pressed_at = Some(pressed);
            }
            if bubble.armed_since.is_none() && !outcome.hidden && !menu {
                bubble.armed_since = Some(clock);
            }
            if bubble.decision.is_some() && !armed(bubble.armed_since, clock) {
                let left = bubble
                    .armed_since
                    .map_or(ARM_SECONDS, |since| ARM_SECONDS - (clock - since));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.02)));
            }
        }
        for action in outcome.actions {
            if self.trace {
                note(&format!("gesture: {}", json!(action)));
            }
            if matches!(action, Action::BubbleClosed { .. }) {
                self.bubble = None;
            }
            self.cat.action(action);
        }
        if self.trace {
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
            self.startup_note = startup_note(&self.texts, enable, self.startup_on, result);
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
        if self.menu {
            if board_holds(outcome.hovered, self.renaming.as_ref()) {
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
        if !self.menu && self.bubble.is_some() && outcome.hovered != self.bubble_hover {
            self.bubble_hover = outcome.hovered;
            self.cat.action(Action::BubbleHover {
                on: outcome.hovered,
            });
        }
        if !self.menu {
            self.page = false;
        }
        if outcome.quit {
            self.quit = true;
        }
    }

    pub(super) fn read_startup(&mut self) {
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
    result: Result<String, String>,
) -> Option<String> {
    match result {
        Err(error) => Some(error),
        Ok(_) if wanted != now => Some(texts.get("settings.refused")),
        Ok(_) => None,
    }
}
