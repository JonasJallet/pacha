use pacha_puppet::builtin;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_puppet::paint::Painter;
use pacha_puppet::texts::Texts;
use serde_json::Value;

use super::settings::CLOSE_CHOICES;
use super::{Stage, note};

pub(super) const LANGUAGE_VALUES: [&str; 4] = ["auto", "fr", "en", "ja"];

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
    pub(super) fn from(value: &Value, coats: &Coats) -> Prefs {
        let defaults = Prefs::default();
        let coat = value["coat"]
            .as_str()
            .filter(|coat| coats.label(coat).is_some());
        let pattern = value["pattern"]
            .as_str()
            .filter(|pattern| builtin::pattern(pattern).is_some());
        Prefs {
            coat: coat.map_or(defaults.coat, String::from),
            pattern: pattern.map_or(defaults.pattern, String::from),
            sound: value["sound"].as_bool().unwrap_or(defaults.sound),
            volume: value["volume"]
                .as_u64()
                .filter(|volume| *volume <= 100)
                .map_or(defaults.volume, |volume| volume as u8),
            close_ms: match value.get("closeMs") {
                Some(Value::Null) => None,
                Some(ms) => ms
                    .as_u64()
                    .and_then(|ms| u32::try_from(ms).ok())
                    .filter(|ms| CLOSE_CHOICES.contains(&Some(*ms)))
                    .or(defaults.close_ms),
                None => defaults.close_ms,
            },
            hooked: value["hooked"].as_bool(),
            outdated: value["outdated"].as_bool().unwrap_or(false),
            discreet: value["discreet"].as_bool().unwrap_or(false),
            language: value["language"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES.contains(code))
                .map_or(defaults.language, String::from),
            language_shown: value["languageShown"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES[1..].contains(code))
                .map_or(defaults.language_shown, String::from),
            language_system: value["languageSystem"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES[1..].contains(code))
                .map_or(defaults.language_system, String::from),
        }
    }
}

impl Stage {
    pub(super) fn apply_prefs(&mut self, value: &Value) {
        let prefs = Prefs::from(value, &self.coats);
        if prefs.coat != self.prefs.coat || prefs.pattern != self.prefs.pattern {
            let dressed = builtin::pattern(&prefs.pattern)
                .ok_or_else(|| format!("unknown pattern: {}", prefs.pattern))
                .and_then(|template| self.coats.dress(template, &prefs.coat))
                .and_then(|svg| Painter::new(&svg, &self.model));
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
