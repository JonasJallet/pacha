use super::Conductor;
use super::config::LANGUAGES;
use crate::host::Host;
use crate::js::{self, serialize_number, serialize_optional_number};
use serde::Serialize;
use serde_json::Value;

const CLOSE_CHOICES: [f64; 7] = [
    5000.0, 10_000.0, 20_000.0, 30_000.0, 60_000.0, 120_000.0, 180_000.0,
];
const SOUND: bool = true;
const VOLUME: f64 = 50.0;
const CLOSE_MS: f64 = 10_000.0;
pub(super) const VIEW_LANGUAGE: &str = "en";
const SCREEN_MAX: usize = 64;
const PREF_NAME_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewPrefs {
    pub coat: Option<String>,
    pub pattern: Option<String>,
    pub sound: bool,
    #[serde(serialize_with = "serialize_number")]
    pub volume: f64,
    #[serde(serialize_with = "serialize_optional_number")]
    pub close_ms: Option<f64>,
    pub language: String,
    pub hooked: Option<bool>,
    pub outdated: bool,
    pub discreet: bool,
    pub language_shown: String,
    pub language_system: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Home {
    pub screen: Option<String>,
    #[serde(serialize_with = "serialize_number")]
    pub fraction: f64,
}

fn pref_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && value.len() <= PREF_NAME_MAX
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte == b'-')
}

pub(super) fn valid_language(value: &str) -> bool {
    value == "auto" || LANGUAGES.contains(&value)
}

fn valid_pref(key: &str, value: &Value) -> bool {
    match key {
        "coat" | "pattern" => value.as_str().is_some_and(pref_name),
        "sound" => value.is_boolean(),
        "volume" => value
            .as_f64()
            .is_some_and(|volume| volume.fract() == 0.0 && (0.0..=100.0).contains(&volume)),
        "closeMs" => {
            value.is_null()
                || value
                    .as_f64()
                    .is_some_and(|close| CLOSE_CHOICES.contains(&close))
        }
        "language" => value.as_str().is_some_and(valid_language),
        _ => false,
    }
}

pub(super) fn valid_home(value: Option<&Value>) -> Option<Home> {
    let fraction = |value: &Value| {
        value
            .as_f64()
            .filter(|fraction| fraction.is_finite() && (0.0..=1.0).contains(fraction))
    };
    let value = value?;
    if let Some(fraction) = fraction(value) {
        return Some(Home {
            screen: None,
            fraction,
        });
    }
    let fraction = value.get("fraction").and_then(fraction)?;
    let screen = match value.get("screen") {
        None | Some(Value::Null) => None,
        Some(Value::String(screen)) if (1..=SCREEN_MAX).contains(&js::utf16_len(screen)) => {
            Some(screen.clone())
        }
        Some(_) => return None,
    };
    Some(Home { screen, fraction })
}

impl<H: Host> Conductor<H> {
    fn valid(&self, key: &str) -> Option<&Value> {
        self.prefs.get(key).filter(|value| valid_pref(key, value))
    }

    pub(super) fn language(&self) -> String {
        let chosen = self
            .valid("language")
            .and_then(Value::as_str)
            .unwrap_or(&self.default_language);
        if chosen == "auto" {
            self.system_language.clone()
        } else {
            chosen.to_owned()
        }
    }

    pub(super) fn view_prefs(&self) -> ViewPrefs {
        let name = |key: &str| self.valid(key).and_then(Value::as_str).map(str::to_owned);
        ViewPrefs {
            coat: name("coat"),
            pattern: name("pattern"),
            sound: self
                .valid("sound")
                .and_then(Value::as_bool)
                .unwrap_or(SOUND),
            volume: self
                .valid("volume")
                .and_then(Value::as_f64)
                .unwrap_or(VOLUME),
            close_ms: self.valid("closeMs").map_or(Some(CLOSE_MS), Value::as_f64),
            language: name("language").unwrap_or_else(|| self.default_language.clone()),
            hooked: self.hooked,
            outdated: self.outdated,
            discreet: self.prefs.get("discreet") == Some(&Value::Bool(true)),
            language_shown: self.language(),
            language_system: self.system_language.clone(),
        }
    }
}
