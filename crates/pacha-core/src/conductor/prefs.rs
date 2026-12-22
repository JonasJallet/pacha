use super::Conductor;
use super::config::LANGUAGES;
use crate::brain::{Action, Stage};
use crate::engine::{self, BubbleClose, Engine, EnvironmentChange, Verdict};
use crate::host::{Host, Level};
use crate::js::{self, serialize_number, serialize_optional_number};
use crate::time::Millis;
use serde::Serialize;
use serde_json::{Map, Value};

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

fn home(screen: Option<String>, fraction: f64) -> Option<Home> {
    let placed = fraction.is_finite() && (0.0..=1.0).contains(&fraction);
    let named = screen
        .as_deref()
        .is_none_or(|screen| (1..=SCREEN_MAX).contains(&js::utf16_len(screen)));
    (placed && named).then_some(Home { screen, fraction })
}

pub(super) fn valid_home(value: Option<&Value>) -> Option<Home> {
    let value = value?;
    if let Some(fraction) = value.as_f64() {
        return home(None, fraction);
    }
    let fraction = value.get("fraction").and_then(Value::as_f64)?;
    let screen = match value.get("screen") {
        None | Some(Value::Null) => None,
        Some(Value::String(screen)) => Some(screen.clone()),
        Some(_) => return None,
    };
    home(screen, fraction)
}

fn home_value(home: Home) -> Value {
    let mut value = Map::new();
    value.insert(
        "screen".to_owned(),
        home.screen.map_or(Value::Null, Value::String),
    );
    value.insert("fraction".to_owned(), js::number(home.fraction));
    Value::Object(value)
}

fn finite(number: f64) -> Option<Value> {
    number.is_finite().then(|| js::number(number))
}

pub(super) fn bubble_close(close_ms: Option<f64>) -> BubbleClose {
    close_ms.map_or(BubbleClose::Never, |close| {
        BubbleClose::After(Millis::from_f64(close))
    })
}

fn verdict(value: &str) -> Option<Verdict> {
    match value {
        "allow" => Some(Verdict::Allow),
        "deny" => Some(Verdict::Deny),
        _ => None,
    }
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

impl<H: Host> Conductor<H> {
    pub(crate) fn action(&mut self, stage: &mut Stage, action: Action, now: Millis) {
        if !self.alive || self.engine.is_none() {
            return;
        }
        self.act(stage, action, now);
        self.pump(stage, now);
    }

    fn act(&mut self, stage: &mut Stage, action: Action, now: Millis) {
        match action {
            Action::Seen { session_id } => {
                self.engine_act(&engine::Action::Seen { session_id }, now);
            }
            Action::SeenAll => self.engine_act(&engine::Action::SeenAll, now),
            Action::BubbleClosed { id: Some(id) } => {
                self.engine_act(&engine::Action::BubbleClosed { id }, now);
            }
            Action::BubbleClosed { id: None } => {
                if let Some(engine) = self.engine.as_mut() {
                    engine.tick(now);
                }
            }
            Action::BubbleHover { on } => {
                self.engine_act(&engine::Action::BubbleHover { on }, now);
            }
            Action::Pet => self.engine_act(&engine::Action::Pet, now),
            Action::Decide { request_id, value } => match verdict(&value) {
                Some(value) => self.engine_act(&engine::Action::Decide { request_id, value }, now),
                None => {
                    if let Some(engine) = self.engine.as_mut() {
                        engine.tick(now);
                    }
                }
            },
            Action::Answer { request_id, label } => {
                self.engine_act(&engine::Action::Answer { request_id, label }, now);
            }
            Action::Quiet { value } => self.set_preference("quiet", Value::Bool(value), now),
            Action::Discreet { value } => {
                self.set_preference("discreet", Value::Bool(value), now);
                stage.apply_prefs(self.view_prefs());
            }
            Action::Coat { value } => self.choose(stage, "coat", Some(Value::String(value)), now),
            Action::Pattern { value } => {
                self.choose(stage, "pattern", Some(Value::String(value)), now);
            }
            Action::Sound { value } => self.choose(stage, "sound", Some(Value::Bool(value)), now),
            Action::Volume { value } => self.choose(stage, "volume", finite(value), now),
            Action::CloseMs { value } => {
                let value = value.map_or(Some(Value::Null), finite);
                self.choose(stage, "closeMs", value, now);
            }
            Action::Play => stage.start_play(),
            Action::Yarn => self.start_yarn(stage),
            Action::Home { screen, fraction } => {
                if let Some(home) = home(screen, fraction) {
                    self.set_preference("home", home_value(home), now);
                }
            }
            Action::ResetHome => self.reset_home(stage, now),
            Action::MenuOpened => {
                if let Some(engine) = self.engine.as_mut() {
                    engine.request_refresh(now);
                }
            }
            Action::Rename { session_id, name } => self.rename(&session_id, &name, now),
            Action::Hookup => self.hookup(now),
            Action::HookupLater => self.hookup_later(now),
            Action::Language { value } => {
                if valid_language(&value) {
                    self.switch_language(value, now);
                }
            }
        }
    }

    fn engine_act(&mut self, action: &engine::Action, now: Millis) {
        if let Some(engine) = self.engine.as_mut() {
            engine.action(action, now);
        }
    }

    pub(super) fn set_preference(&mut self, key: &str, value: Value, now: Millis) {
        let on = value == Value::Bool(true);
        self.prefs.insert(key.to_owned(), value);
        let change = match key {
            "quiet" => {
                self.manual_quiet = on;
                Some(EnvironmentChange {
                    quiet: Some(self.manual_quiet),
                    ..EnvironmentChange::default()
                })
            }
            "discreet" => Some(EnvironmentChange {
                discreet: Some(on),
                ..EnvironmentChange::default()
            }),
            _ => None,
        };
        if let Some(change) = change
            && let Some(engine) = self.engine.as_mut()
        {
            engine.set_environment(&change, now);
        }
        let text = js::stringify(&Value::Object(self.prefs.clone()));
        Self::write_counted(&mut self.host, &mut self.later, &self.paths.prefs, &text);
    }

    fn choose(&mut self, stage: &mut Stage, key: &str, value: Option<Value>, now: Millis) {
        let Some(value) = value.filter(|value| valid_pref(key, value)) else {
            return;
        };
        let close = (key == "closeMs").then(|| bubble_close(value.as_f64()));
        self.set_preference(key, value, now);
        if let Some(close) = close
            && let Some(engine) = self.engine.as_mut()
        {
            let change = EnvironmentChange {
                close: Some(close),
                ..EnvironmentChange::default()
            };
            engine.set_environment(&change, now);
        }
        stage.apply_prefs(self.view_prefs());
    }

    pub(super) fn start_yarn(&mut self, stage: &mut Stage) {
        if self.engine.as_ref().is_some_and(Engine::bubble_shown) {
            self.host
                .log(Level::Info, "[pacha] yarn refused: a bubble is waiting");
            return;
        }
        if self.viewing {
            stage.start_yarn();
        }
    }

    pub(super) fn reset_home(&mut self, stage: &mut Stage, now: Millis) {
        stage.reset_home();
        self.set_preference("home", Value::Null, now);
    }
}
