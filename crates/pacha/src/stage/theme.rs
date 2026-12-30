use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui;
use pacha_desk::scheme;

use super::{Stage, note};

const fn rgb(hex: u32) -> egui::Color32 {
    let [_, red, green, blue] = hex.to_be_bytes();
    egui::Color32::from_rgb(red, green, blue)
}

#[derive(Debug, PartialEq)]
pub(super) struct Palette {
    pub(super) paper: egui::Color32,
    pub(super) field: egui::Color32,
    pub(super) field_over: egui::Color32,
    pub(super) row: egui::Color32,
    pub(super) rule: egui::Color32,
    pub(super) edge: egui::Color32,
    pub(super) selection: egui::Color32,
    pub(super) switch_off: egui::Color32,
    pub(super) ink: egui::Color32,
    pub(super) muted: egui::Color32,
    pub(super) soft: egui::Color32,
    pub(super) urgent: egui::Color32,
    pub(super) info: egui::Color32,
    pub(super) calm: egui::Color32,
    pub(super) removed: egui::Color32,
    pub(super) removed_fill: egui::Color32,
    pub(super) added: egui::Color32,
    pub(super) added_fill: egui::Color32,
    pub(super) go: egui::Color32,
    pub(super) go_over: egui::Color32,
    pub(super) on_go: egui::Color32,
    pub(super) rim: egui::Color32,
    pub(super) shadows: [egui::Shadow; 2],
}

pub(super) const LIGHT: Palette = Palette {
    paper: rgb(0x00ff_fbfb),
    field: rgb(0x00f8_ebed),
    field_over: rgb(0x00f1_dee2),
    row: rgb(0x00fb_f2f3),
    rule: rgb(0x00ee_dfe2),
    edge: rgb(0x00de_cbd0),
    selection: rgb(0x00f4_c9d0),
    switch_off: rgb(0x00dc_cdd1),
    ink: rgb(0x003a_2b31),
    muted: rgb(0x0076_616a),
    soft: rgb(0x00a8_939b),
    urgent: rgb(0x00d9_434b),
    info: rgb(0x003b_82c4),
    calm: rgb(0x004f_9f69),
    removed: rgb(0x00b0_2c40),
    removed_fill: rgb(0x00fb_e4e7),
    added: rgb(0x0028_713f),
    added_fill: rgb(0x00e2_f2e7),
    go: rgb(0x00f3_a9b4),
    go_over: rgb(0x00ef_9aa7),
    on_go: rgb(0x003a_2b31),
    rim: egui::Color32::TRANSPARENT,
    shadows: [
        egui::Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: egui::Color32::from_rgba_premultiplied(8, 3, 5, 46),
        },
        egui::Shadow {
            offset: [0, 8],
            blur: 22,
            spread: 0,
            color: egui::Color32::from_rgba_premultiplied(8, 3, 5, 51),
        },
    ],
};

pub(super) const DARK: Palette = Palette {
    paper: rgb(0x0026_2729),
    field: rgb(0x0036_373a),
    field_over: rgb(0x0043_4448),
    row: rgb(0x002d_2e31),
    rule: rgb(0x003b_3c3f),
    edge: rgb(0x0052_5357),
    selection: rgb(0x0074_424e),
    switch_off: rgb(0x0052_5357),
    ink: rgb(0x00f3_f3f4),
    muted: rgb(0x00ba_babd),
    soft: rgb(0x008e_8f92),
    urgent: rgb(0x00ff_8079),
    info: rgb(0x0082_bbf0),
    calm: rgb(0x007c_cf95),
    removed: rgb(0x00ff_9d9d),
    removed_fill: rgb(0x0059_3033),
    added: rgb(0x009b_dcae),
    added_fill: rgb(0x002a_4533),
    go: rgb(0x00f3_a9b4),
    go_over: rgb(0x00f9_bfc8),
    on_go: rgb(0x002a_1d23),
    rim: egui::Color32::from_rgba_premultiplied(70, 70, 70, 70),
    shadows: [
        egui::Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: egui::Color32::from_black_alpha(90),
        },
        egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: egui::Color32::from_black_alpha(140),
        },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    pub(super) const ALL: [Theme; 3] = [Theme::Light, Theme::Dark, Theme::System];

    pub(super) const fn id(self) -> &'static str {
        match self {
            Theme::System => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub(super) fn named(id: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|theme| theme.id() == id)
    }

    pub(super) fn is_dark(self, system: Option<bool>) -> bool {
        match self {
            Theme::System => system.unwrap_or(false),
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

pub(super) fn colors(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

fn visuals(palette: &Palette, base: egui::Visuals) -> egui::Visuals {
    let mut visuals = base;
    let line = |color| egui::Stroke::new(1.0, color);
    visuals.window_fill = palette.paper;
    visuals.window_stroke = line(palette.edge);
    visuals.panel_fill = palette.paper;
    visuals.extreme_bg_color = palette.field;
    visuals.faint_bg_color = palette.row;
    visuals.selection.bg_fill = palette.go;
    visuals.selection.stroke = line(palette.on_go);
    for (state, fill, text) in [
        (
            &mut visuals.widgets.noninteractive,
            palette.paper,
            palette.ink,
        ),
        (&mut visuals.widgets.inactive, palette.field, palette.ink),
        (
            &mut visuals.widgets.hovered,
            palette.field_over,
            palette.ink,
        ),
        (&mut visuals.widgets.active, palette.field_over, palette.ink),
        (&mut visuals.widgets.open, palette.field, palette.ink),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = egui::Stroke::NONE;
        state.fg_stroke = line(text);
        state.corner_radius = egui::CornerRadius::same(10);
        state.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_stroke = line(palette.edge);
    visuals
}

pub(super) fn dress(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Light, visuals(&LIGHT, egui::Visuals::light()));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(&DARK, egui::Visuals::dark()));
    ctx.set_theme(egui::Theme::Light);
}

pub(super) fn heavier(ctx: &egui::Context, weight: &str, size: f32) -> egui::FontId {
    let family = egui::FontFamily::Name(weight.into());
    let known = ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family));
    egui::FontId::new(
        size,
        if known {
            family
        } else {
            egui::FontFamily::Proportional
        },
    )
}

pub(super) const UNKNOWN: u8 = 0;
pub(super) const SEEN_LIGHT: u8 = 1;
pub(super) const SEEN_DARK: u8 = 2;

#[derive(Debug, Clone)]
pub(super) struct SystemTheme {
    pub(super) seen: Arc<AtomicU8>,
    pub(super) prefers_dark: fn() -> Option<bool>,
}

impl Default for SystemTheme {
    fn default() -> SystemTheme {
        SystemTheme {
            seen: Arc::default(),
            prefers_dark: scheme::prefers_dark,
        }
    }
}

impl SystemTheme {
    pub(super) fn is_unknown(&self) -> bool {
        self.seen.load(Ordering::Relaxed) == UNKNOWN
    }

    pub(super) fn ask(&self, ctx: &egui::Context) {
        let (seen, waker, prefers_dark) = (self.seen.clone(), ctx.clone(), self.prefers_dark);
        let read = move || {
            let found = match prefers_dark() {
                None => UNKNOWN,
                Some(false) => SEEN_LIGHT,
                Some(true) => SEEN_DARK,
            };
            if seen.swap(found, Ordering::Relaxed) != found {
                waker.request_repaint();
            }
        };
        let started = std::thread::Builder::new().name("theme".into()).spawn(read);
        if let Err(error) = started {
            note(&format!("theme: the system cannot be asked ({error})"));
        }
    }

    fn is_dark(&self, ctx: &egui::Context) -> Option<bool> {
        match self.seen.load(Ordering::Relaxed) {
            SEEN_LIGHT => Some(false),
            SEEN_DARK => Some(true),
            _ => ctx.system_theme().map(|theme| theme == egui::Theme::Dark),
        }
    }
}

impl Stage {
    pub(super) fn dress_the_panel(&mut self, ctx: &egui::Context, fresh: bool) {
        if fresh && self.prefs.theme == Theme::System {
            self.system.ask(ctx);
        }
        let wanted = if self.prefs.theme.is_dark(self.system.is_dark(ctx)) {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if ctx.theme() != wanted {
            ctx.set_theme(wanted);
            if self.trace {
                note(&format!("theme: {wanted:?}"));
            }
        }
    }
}
