use std::time::Duration;

use eframe::egui;
use pacha_puppet::cat::Marks;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{SMOOTH, Stage, note};

const SHAPE_SECONDS: f64 = 0.5;
const SOON_SHAPED: f64 = 0.1;
const OUTGROWN: f64 = 8.0;

#[derive(Default)]
pub(super) struct Outline {
    at: f64,
    pub(super) marks: Option<Marks>,
    pub(super) is_current: bool,
}

fn x11_id(frame: &eframe::Frame) -> Option<u32> {
    match frame.winit_window()?.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as u32),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

impl Stage {
    pub(super) fn dress_new_windows(&mut self, frame: &eframe::Frame) {
        if self.clear_tries == 0 {
            return;
        }
        self.clear_tries -= 1;
        let Some(shaper) = self.shaper.as_mut() else {
            return;
        };
        let new = shaper.dress_new_windows();
        if self.yarn_shown
            && let Some(cat) = x11_id(frame)
        {
            shaper.keep_in_front(&new, cat);
        }
        if self.trace {
            for id in new {
                note(&format!("transparent background: window {id:#x}"));
            }
        }
    }

    pub(super) fn let_the_panel_type(&mut self) {
        let types = self.renaming.is_some();
        if let Some(shaper) = self.shaper.as_mut() {
            shaper.let_the_panel_type(types);
        }
    }

    pub(super) fn keep_the_outline(
        &mut self,
        frame: &eframe::Frame,
        wide: bool,
        at: f64,
        ctx: &egui::Context,
    ) {
        if self.is_outgrown(at) || wide != self.was_wide {
            self.shape(frame, at);
            self.outline = Outline {
                at,
                marks: self.shown.map(|(marks, _)| marks),
                is_current: true,
            };
        }
        if !self.outline.is_current && self.actor.is_settled() {
            let left = (self.outline.at + SHAPE_SECONDS - at).max(0.0) + SMOOTH;
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    fn is_outgrown(&self, at: f64) -> bool {
        let scale = f64::from(self.look.scale() * self.density);
        let moved = self
            .shown
            .zip(self.outline.marks)
            .is_none_or(|((shown, _), outlined)| shown.away_from(&outlined) * scale > OUTGROWN);
        let wait = if moved { SOON_SHAPED } else { SHAPE_SECONDS };
        !self.outline.is_current && at - self.outline.at > wait
    }

    fn shape(&mut self, frame: &eframe::Frame, at: f64) {
        let density = self.density;
        let mut extra = Vec::new();
        if let Some((left, top, width, height)) = self.badge_square(density) {
            extra.push(x11rb::protocol::xproto::Rectangle {
                x: left as i16,
                y: top as i16,
                width: width as u16,
                height: height as u16,
            });
        }
        let (Some(shaper), Some(pixmap), Some(window), Some(id)) = (
            self.shaper.as_mut(),
            self.pixmap.as_ref(),
            frame.winit_window(),
            x11_id(frame),
        ) else {
            return;
        };
        let size = window.inner_size();
        let size = (size.width, size.height);
        if let Some(game) = self.game.as_ref().filter(|game| !game.over) {
            let pixels = |value: f32| (value * density).round();
            let rects: Vec<(i16, i16, u16, u16)> = game
                .areas
                .iter()
                .map(|area| {
                    let (x, y) = (
                        pixels(area.left - game.terrain.left),
                        pixels(area.top - game.terrain.top),
                    );
                    (
                        x as i16,
                        y as i16,
                        pixels(area.width) as u16,
                        pixels(area.height) as u16,
                    )
                })
                .collect();
            shaper.cover(id, size, &rects);
            if self.trace {
                note(&format!("shape: the screens, at {at:.3} s"));
            }
            return;
        }
        shaper.apply(id, size, pixmap, &extra);
        if self.trace {
            note(&format!(
                "shape: the silhouette {}x{}, at {at:.3} s",
                pixmap.width(),
                pixmap.height()
            ));
        }
    }
}
