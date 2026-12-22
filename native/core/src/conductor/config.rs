use super::later::{
    RELOAD_APPLY, RELOAD_KIND_ERROR, RELOAD_LANGUAGE_ERROR, RELOAD_READS, RELOAD_SETTINGS_ERROR,
    RELOAD_STOP, SWITCH_LANGUAGE_APPLY, SWITCH_LANGUAGE_ERROR, Step,
};
use super::{Conductor, Timer, UNREADABLE};
use crate::brain::Stage;
use crate::host::{Host, HostError, Kind, Level, Paths};
use crate::js;
use crate::settings::{Phrases, Settings, merge_phrases, merge_settings};
use crate::text::Format;
use crate::time::Millis;
use serde_json::{Map, Value};

pub const LANGUAGES: [&str; 3] = ["fr", "en", "ja"];
pub const SOURCE_LANGUAGE: &str = "fr";
pub const FALLBACK_LANGUAGE: &str = "en";
pub const FALLBACK_HEALTH: [(&str, &str); 7] = [
    ("safe", "safe mode"),
    ("none", "no event received"),
    ("last", "last event: {duration}"),
    ("noRegistry", "session registry not found"),
    ("lost", "events were lost while stopped"),
    ("noErrors", "no errors"),
    ("errors", "{n} error(s)"),
];

pub(super) const SMALL_MAX: usize = 65_536;
const SNAPSHOT_MAX: usize = 1_048_576;
const MARKER_MAX: usize = 64;
const CONFIG_FILES: [&str; 2] = ["settings.json", "stop"];
const RELOAD_DELAY: Millis = Millis(400);

pub fn system_language(locale: Option<&str>) -> &'static str {
    let code = locale.map(|locale| js::head(locale, 2).to_lowercase());
    LANGUAGES
        .into_iter()
        .find(|language| code.as_deref() == Some(*language))
        .unwrap_or(FALLBACK_LANGUAGE)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Words {
    pub(super) phrases: Map<String, Value>,
    pub(super) format: Format,
}

#[derive(Debug)]
pub(super) struct Start {
    pub(super) defaults: Value,
    pub(super) user_settings: Value,
    pub(super) prefs: Value,
    pub(super) saved: Value,
    pub(super) registry: Option<Kind>,
    pub(super) overflow: Option<Kind>,
    pub(super) locale: Option<String>,
    pub(super) language: Option<String>,
    pub(super) names: Value,
    pub(super) marker: Option<String>,
}

pub(super) fn read_json<H: Host>(host: &mut H, path: &str, max: usize) -> Result<Value, HostError> {
    Ok(host
        .read_bounded(path, max)?
        .and_then(|text| js::parse(&text))
        .unwrap_or(Value::Null))
}

pub(super) fn read_start<H: Host>(host: &mut H, paths: &Paths) -> Result<Start, HostError> {
    let defaults = read_json(host, &format!("{}/settings.json", paths.data), SMALL_MAX);
    let user_settings = read_json(host, &paths.user_settings, SMALL_MAX);
    let prefs = read_json(host, &paths.prefs, SMALL_MAX);
    let saved = read_json(host, &paths.snapshot, SNAPSHOT_MAX);
    let registry = host.kind(&paths.registry);
    let overflow = host.kind(&paths.overflow);
    let locale = host.locale();
    let language = host.default_language();
    let names = read_json(host, &paths.names, SMALL_MAX);
    let marker = host.read_bounded(&paths.marker, MARKER_MAX);
    Ok(Start {
        defaults: defaults?,
        user_settings: user_settings?,
        prefs: prefs?,
        saved: saved?,
        registry: registry?,
        overflow: overflow?,
        locale,
        language,
        names: names?,
        marker: marker?,
    })
}

pub(super) fn load_language<H: Host>(
    host: &mut H,
    paths: &Paths,
    code: &str,
) -> Result<Option<Words>, HostError> {
    let read = |host: &mut H, path: String| read_json(host, &path, SMALL_MAX);
    let source = read(
        host,
        format!("{}/languages/{SOURCE_LANGUAGE}.json", paths.data),
    );
    let shipped = if code == SOURCE_LANGUAGE {
        Ok(Value::Null)
    } else {
        read(host, format!("{}/languages/{code}.json", paths.data))
    };
    let personal = read(host, format!("{}/language-{code}.json", paths.config));
    Ok(layered(&source?, [&shipped?, &personal?]))
}

fn layered(source: &Value, layers: [&Value; 2]) -> Option<Words> {
    let mut phrases = source.get("phrases")?.as_object()?.clone();
    let mut format = clean_format(source.get("format"));
    for layer in layers.into_iter().filter(|layer| layer.is_object()) {
        phrases = merge_phrases(&phrases, layer.get("phrases").unwrap_or(&Value::Null));
        format.extend(clean_format(layer.get("format")));
    }
    Some(Words {
        phrases,
        format: Format::read(&Value::Object(format)),
    })
}

fn is_user_language(name: &str) -> bool {
    name.strip_prefix("language-")
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|code| code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_lowercase()))
}

fn clean_format(format: Option<&Value>) -> Map<String, Value> {
    let Some(format) = format.and_then(Value::as_object) else {
        return Map::new();
    };
    format
        .iter()
        .filter(|(key, value)| match value {
            Value::Array(parts) if key.as_str() == "quote" => {
                parts.len() == 2 && parts.iter().all(Value::is_string)
            }
            Value::String(_) => key.as_str() != "quote",
            _ => false,
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

impl<H: Host> Conductor<H> {
    pub(super) fn on_config_change(&mut self, stage: &mut Stage, name: &str, now: Millis) {
        if CONFIG_FILES.contains(&name) || is_user_language(name) {
            self.deadlines
                .set(Timer::Config, now + RELOAD_DELAY, now, &mut stage.serial);
        }
    }

    pub(super) fn reload_config(&mut self) {
        match self.host.kind(&self.paths.stop) {
            Ok(Some(_)) => self.later.push(RELOAD_STOP, Step::StopRequested),
            Ok(None) => self.later.push(RELOAD_READS, Step::ReloadRead),
            Err(error) => self.later.push(RELOAD_KIND_ERROR, Step::Failed(error.0)),
        }
    }

    pub(super) fn reload_read(&mut self) {
        let user_settings = read_json(&mut self.host, &self.paths.user_settings, SMALL_MAX);
        let code = self.language();
        let language = load_language(&mut self.host, &self.paths, &code);
        let (hops, step) = match (user_settings, language) {
            (Err(error), _) => (RELOAD_SETTINGS_ERROR, Step::Failed(error.0)),
            (Ok(_), Err(error)) => (RELOAD_LANGUAGE_ERROR, Step::Failed(error.0)),
            (Ok(user_settings), Ok(language)) => (
                RELOAD_APPLY,
                Step::ReloadApply {
                    user_settings,
                    language: language.map(Box::new),
                },
            ),
        };
        self.later.push(hops - RELOAD_READS, step);
    }

    pub(super) fn reload_apply(
        &mut self,
        stage: &mut Stage,
        user_settings: &Value,
        language: Option<Box<Words>>,
        now: Millis,
    ) {
        if !self.alive || self.engine.is_none() {
            return;
        }
        let settings = merge_settings(&self.defaults, user_settings);
        let Some(typed) = Settings::read(&settings) else {
            self.on_error(stage, UNREADABLE, now);
            return;
        };
        self.settings = settings;
        let (phrases, format) = language.map(|words| self.adopt(*words)).unzip();
        if let Some(engine) = self.engine.as_mut() {
            engine.configure(Some(typed), phrases, format);
        }
        stage.apply_settings(self.settings.clone(), now);
        self.pump(stage, now);
    }

    fn adopt(&mut self, words: Words) -> (Phrases, Format) {
        let phrases = Phrases::read(&words.phrases);
        let format = words.format.clone();
        self.words = Some(words);
        (phrases, format)
    }

    pub(super) fn switch_language(&mut self, value: String, now: Millis) {
        self.set_preference("language", Value::String(value), now);
        let code = self.language();
        match load_language(&mut self.host, &self.paths, &code) {
            Ok(language) => self.later.push(
                SWITCH_LANGUAGE_APPLY,
                Step::LanguageSwitched(language.map(Box::new)),
            ),
            Err(error) => self
                .later
                .push(SWITCH_LANGUAGE_ERROR, Step::Failed(error.0)),
        }
    }

    pub(super) fn language_switched(
        &mut self,
        stage: &mut Stage,
        language: Option<Box<Words>>,
        now: Millis,
    ) {
        if !self.alive || self.engine.is_none() {
            return;
        }
        if let Some(words) = language {
            let (phrases, format) = self.adopt(*words);
            if let Some(engine) = self.engine.as_mut() {
                engine.configure(None, Some(phrases), Some(format));
            }
        }
        stage.apply_prefs(self.view_prefs());
        if let Some(engine) = self.engine.as_mut() {
            engine.request_refresh(now);
        }
        self.pump(stage, now);
    }

    pub(super) fn stop_requested(&mut self, stage: &mut Stage, now: Millis) {
        if self.alive {
            self.host
                .log(Level::Info, "[pacha] stop requested by the stop file");
            self.stop(stage, now);
        }
    }
}
