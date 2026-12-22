use std::time::Duration;

use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::director::Gesture;

use super::games::stalled;
use super::{Stage, note};

pub(super) const GRIP_SECONDS: f64 = 0.3;
pub(super) const GRIP_DISTANCE: f32 = 6.0;

pub(super) fn ends_the_yarn_game(clicked: bool, on_cat: bool, shaped: bool) -> bool {
    clicked && (on_cat || !shaped)
}

pub(super) fn grip_after(pressed_at: f64, now: f64, moved: f32) -> bool {
    now - pressed_at >= GRIP_SECONDS - 1e-9 || moved >= GRIP_DISTANCE
}

#[derive(Default)]
pub(super) struct Rub {
    last_x: Option<f32>,
    direction: f32,
    turns: u32,
    travel: f32,
    since: f64,
    last_pet: f64,
}

impl Rub {
    #[expect(
        clippy::float_cmp,
        reason = "a direction is -1, 0 or 1, as signum gives it"
    )]
    pub(super) fn track(&mut self, x: Option<f32>, at: f64) -> bool {
        let Some(x) = x else {
            self.last_x = None;
            self.turns = 0;
            self.travel = 0.0;
            return false;
        };
        if at - self.since > 1.5 {
            self.since = at;
            self.turns = 0;
            self.travel = 0.0;
        }
        if let Some(last) = self.last_x {
            let step = x - last;
            if step.abs() > 0.5 {
                if self.direction != 0.0 && step.signum() != self.direction {
                    self.turns += 1;
                }
                self.direction = step.signum();
                self.travel += step.abs();
            }
        }
        self.last_x = Some(x);
        if self.turns >= 3 && self.travel >= 50.0 && at - self.last_pet > 0.4 {
            self.last_pet = at;
            self.turns = 1;
            self.travel = 0.0;
            self.since = at;
            return true;
        }
        false
    }
}

impl Stage {
    pub(super) fn on_cat(
        &self,
        ctx: &egui::Context,
        rect: egui::Rect,
        position: egui::Pos2,
    ) -> bool {
        let Some(pixmap) = &self.pixmap else {
            return false;
        };
        let density = ctx.pixels_per_point();
        let (x, y) = (
            ((position.x - rect.left()) * density) as i64,
            ((position.y - rect.top()) * density) as i64,
        );
        if x < 0 || y < 0 {
            return false;
        }
        pixmap
            .pixel(x as u32, y as u32)
            .is_some_and(|pixel| pixel.alpha() > 24)
    }
}

impl Stage {
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "split when the stage is reshaped"
    )]
    pub(super) fn interact(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        whole: egui::Rect,
        rect: egui::Rect,
        at: f64,
        wide: bool,
        playing: bool,
    ) {
        if self.trace {
            for line in button_events(ctx) {
                note(&format!("cat window at {at:.3} s: {line}"));
            }
        }
        let response = ui.allocate_rect(whole, egui::Sense::click());
        if self.game.is_some() {
            self.over = false;
            let carrying = self
                .game
                .as_ref()
                .is_some_and(|game| game.carried.is_some() || game.falling);
            if carrying {
                self.carry_input(ctx, whole, at);
            } else if playing && wide && self.veil.is_none() {
                self.play_input(ctx, &response, whole, at);
            } else if stalled(playing, wide, self.veil.is_some())
                && let Some(game) = self.game.as_mut().filter(|game| !game.abandoned)
            {
                game.abandoned = true;
                note(&format!(
                    "game: the window ({:.0}x{:.0}) is not the play strip ({:.0}x{:.0}), the game stops",
                    whole.width(),
                    whole.height(),
                    game.terrain.width,
                    game.terrain.height
                ));
                self.cat.play(None);
            }
            return;
        }

        let pointer = response
            .hover_pos()
            .filter(|position| self.on_cat(ctx, rect, *position));
        if pointer.is_some() && !self.over {
            self.cat.gesture(Gesture::Hover);
        }
        self.over = pointer.is_some();
        let scrolled =
            pointer.is_some() && ctx.input(|input| input.smooth_scroll_delta.length_sq() > 0.0);
        let (pressed_now, primary_down, latest) = ctx.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
            )
        });
        if pressed_now && self.over {
            self.pressed = latest.map(|position| (at, position));
        }
        if let Some((since, from)) = self.pressed {
            if !primary_down {
                self.pressed = None;
            } else if let Some(now) = latest {
                if grip_after(since, at, (now - from).length()) {
                    self.pressed = None;
                    let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
                    self.start_carry(ctx, corner + (now - whole.min));
                    return;
                }
                ctx.request_repaint_after(Duration::from_secs_f64(
                    (since + GRIP_SECONDS - at).max(0.01),
                ));
            }
        }
        let rubbed = self.pressed.is_none()
            && self.yarn.is_none()
            && self.rub.track(pointer.map(|position| position.x), at);
        if rubbed || (scrolled && at - self.rub.last_pet > 0.4) {
            self.rub.last_pet = at;
            self.cat.gesture(Gesture::Pet);
        }
        if self.trace && (response.clicked() || response.secondary_clicked()) {
            note(&format!(
                "click on the cat window (on the cat: {})",
                self.over
            ));
        }
        let on_badge = response
            .hover_pos()
            .is_some_and(|position| self.on_badge(rect, at, position));
        let hand = self.over || on_badge;
        if hand {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if hand != self.hand {
            self.hand = hand;
            if self.trace {
                note(if hand {
                    "cursor: hand"
                } else {
                    "cursor: arrow"
                });
            }
        }
        let clicked = response.clicked() || response.secondary_clicked();
        if self.yarn.is_some() {
            if ends_the_yarn_game(
                clicked || response.middle_clicked(),
                self.over || on_badge,
                self.input_shaped(),
            ) {
                if self.trace {
                    note("yarn: click, the game stops");
                }
                self.cat.yarn(None);
            }
        } else {
            if clicked && (self.over || on_badge) {
                self.menu = !self.menu;
                self.page = false;
                if self.menu {
                    self.cat.action(Action::MenuOpened);
                }
            }
            if response.middle_clicked() && self.over {
                self.cat.action(Action::Play);
            }
        }

        if !self.menu {
            self.panel_deadline = None;
            self.renaming = None;
        }
        if self.menu || self.bubble.is_some() {
            self.panel(ctx);
        }
    }
}

pub(super) fn button_events(ctx: &egui::Context) -> Vec<String> {
    ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => Some(format!(
                    "{button:?} {} at ({:.0}, {:.0})",
                    if *pressed { "pressed" } else { "released" },
                    pos.x,
                    pos.y
                )),
                egui::Event::PointerGone => Some("pointer gone".into()),
                _ => None,
            })
            .collect()
    })
}

pub(super) fn quiet_keys(ctx: &egui::Context, typing: bool) {
    if !typing {
        ctx.input_mut(|input| {
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Key { .. }));
        });
    }
}
