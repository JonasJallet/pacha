use crate::texts::Texts;
use eframe::egui;
use pacha_core::conductor::{
    DEFAULT_CLOSE_MS, DEFAULT_SOUND, DEFAULT_VOLUME, VIEW_LANGUAGE, ViewPrefs, close_delay,
};
use pacha_core::languages;
use pacha_puppet::cat::Pattern;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};

use super::theme::Theme;
use super::{Stage, note};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Prefs {
    pub(super) coat: String,
    pub(super) pattern: String,
    pub(super) theme: Theme,
    pub(super) sound: bool,
    pub(super) volume: u8,
    pub(super) close_ms: Option<u32>,
    pub(super) hooked: Option<bool>,
    pub(super) outdated: bool,
    pub(super) discreet: bool,
    pub(super) language: String,
    pub(super) language_shown: String,
    pub(super) language_system: String,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            coat: DEFAULT_COAT.into(),
            pattern: DEFAULT_PATTERN.into(),
            theme: Theme::System,
            sound: DEFAULT_SOUND,
            volume: DEFAULT_VOLUME,
            close_ms: Some(DEFAULT_CLOSE_MS),
            hooked: None,
            outdated: false,
            discreet: false,
            language: VIEW_LANGUAGE.into(),
            language_shown: VIEW_LANGUAGE.into(),
            language_system: VIEW_LANGUAGE.into(),
        }
    }
}

impl Prefs {
    pub(super) fn from(prefs: &ViewPrefs, coats: &Coats) -> Prefs {
        let defaults = Prefs::default();
        let coat = prefs
            .coat
            .as_deref()
            .filter(|coat| coats.label(coat).is_some());
        let pattern = prefs
            .pattern
            .as_deref()
            .filter(|pattern| Pattern::named(pattern).is_some());
        let shown = |code: &str, default: String| {
            languages::file(code).map_or(default, |_| code.to_string())
        };
        Prefs {
            coat: coat.map_or(defaults.coat, String::from),
            pattern: pattern.map_or(defaults.pattern, String::from),
            theme: prefs
                .theme
                .as_deref()
                .and_then(Theme::named)
                .unwrap_or(defaults.theme),
            sound: prefs.sound,
            volume: Some(prefs.volume)
                .filter(|volume| volume.fract() == 0.0 && (0.0..=100.0).contains(volume))
                .map_or(defaults.volume, |volume| volume as u8),
            close_ms: prefs
                .close_ms
                .and_then(|wanted| close_delay(wanted).or(defaults.close_ms)),
            hooked: prefs.hooked,
            outdated: prefs.outdated,
            discreet: prefs.discreet,
            language: Some(&prefs.language)
                .filter(|code| languages::is_choice(code))
                .map_or(defaults.language, String::clone),
            language_shown: shown(&prefs.language_shown, defaults.language_shown),
            language_system: shown(&prefs.language_system, defaults.language_system),
        }
    }
}

impl Stage {
    pub(super) fn apply_prefs(&mut self, prefs: &ViewPrefs, ctx: &egui::Context) {
        let prefs = Prefs::from(prefs, &self.coats);
        if prefs.theme == Theme::System
            && (self.prefs.theme != Theme::System || self.system.is_unknown())
        {
            self.system.ask(ctx);
        }
        if prefs.coat != self.prefs.coat || prefs.pattern != self.prefs.pattern {
            let pattern = Pattern::named(&prefs.pattern).unwrap_or_default();
            if let Some(outfit) = self.coats.outfit(&prefs.coat, pattern) {
                self.outfit = outfit;
                self.dirty = true;
                if self.trace {
                    note(&format!("coat {} · pattern {}", prefs.coat, prefs.pattern));
                }
            }
        }
        self.voice.set(prefs.sound, prefs.volume);
        if prefs.language_shown != self.texts.code() {
            self.texts = Texts::new(&prefs.language_shown);
            self.dirty = true;
            if self.trace {
                note(&format!("language: {}", prefs.language_shown));
            }
        }
        self.prefs = prefs;
    }
}
