use crate::texts::Texts;
use pacha_core::conductor::ViewPrefs;
use pacha_core::languages;
use pacha_puppet::builtin;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_puppet::paint::Painter;

use super::settings::CLOSE_CHOICES;
use super::{Stage, note};
use crate::error::Failure;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Prefs {
    pub(super) coat: String,
    pub(super) pattern: String,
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
            sound: true,
            volume: 50,
            close_ms: Some(10_000),
            hooked: None,
            outdated: false,
            discreet: false,
            language: "en".into(),
            language_shown: "en".into(),
            language_system: "en".into(),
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
            .filter(|pattern| builtin::pattern(pattern).is_some());
        let shown = |code: &str, default: String| {
            languages::file(code).map_or(default, |_| code.to_string())
        };
        Prefs {
            coat: coat.map_or(defaults.coat, String::from),
            pattern: pattern.map_or(defaults.pattern, String::from),
            sound: prefs.sound,
            volume: Some(prefs.volume)
                .filter(|volume| volume.fract() == 0.0 && (0.0..=100.0).contains(volume))
                .map_or(defaults.volume, |volume| volume as u8),
            close_ms: prefs.close_ms.and_then(|wanted| {
                CLOSE_CHOICES
                    .into_iter()
                    .flatten()
                    .find(|choice| f64::from(*choice).total_cmp(&wanted).is_eq())
                    .or(defaults.close_ms)
            }),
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
    pub(super) fn apply_prefs(&mut self, prefs: &ViewPrefs) {
        let prefs = Prefs::from(prefs, &self.coats);
        if prefs.coat != self.prefs.coat || prefs.pattern != self.prefs.pattern {
            let dressed = builtin::pattern(&prefs.pattern)
                .ok_or_else(|| Failure::UnknownPattern(prefs.pattern.clone()))
                .and_then(|template| {
                    let svg = self.coats.dress(template, &prefs.coat)?;
                    Ok(Painter::new(&svg, &self.model)?)
                });
            match dressed {
                Ok(painter) => {
                    self.painter = painter;
                    self.sprites = None;
                    self.dirty = true;
                    if self.trace {
                        note(&format!("coat {} · pattern {}", prefs.coat, prefs.pattern));
                    }
                }
                Err(error) => note(&format!(
                    "coat {} · pattern {}: {error}",
                    prefs.coat, prefs.pattern
                )),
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
