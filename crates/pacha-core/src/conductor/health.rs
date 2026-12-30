use super::Conductor;
use super::config::FALLBACK_HEALTH;
use crate::basics;
use crate::engine::{Entry, Stats, View};
use crate::host::Host;
use crate::text::{Format, fill};
use crate::time::{Millis, format_duration};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub started_at: Millis,
    pub last_event_at: Option<Millis>,
    pub last_registry_at: Option<Millis>,
    pub events: u64,
    pub registry: u64,
    pub unreadable: u64,
    pub overflow: bool,
    pub registry_found: bool,
}

impl Health {
    pub(super) fn new(now: Millis) -> Health {
        Health {
            started_at: now,
            last_event_at: None,
            last_registry_at: None,
            events: 0,
            registry: 0,
            unreadable: 0,
            overflow: false,
            registry_found: true,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    version: &'a str,
    at: Millis,
    alive: bool,
    safe: bool,
    errors: u64,
    last_error: Option<&'a str>,
    #[serde(flatten)]
    health: &'a Health,
    timer_wakeups: u64,
    animation_spent_ms: u64,
    engine: Option<Stats>,
    bubble: bool,
    view: Option<View>,
    journal: &'a [Entry],
}

fn without_details(mut view: View) -> View {
    for line in &mut view.sessions {
        line.detail.clear();
    }
    view
}

fn joined(word: &Value) -> String {
    match word {
        Value::Null => String::new(),
        other => basics::to_text(other),
    }
}

impl<H: Host> Conductor<H> {
    fn health_word(&self, key: &str) -> Value {
        let own = self
            .words
            .as_ref()
            .and_then(|words| words.phrases.get("health"))
            .and_then(Value::as_object)
            .and_then(|health| health.get(key));
        match own {
            Some(word) => word.clone(),
            None => FALLBACK_HEALTH
                .iter()
                .find(|(name, _)| *name == key)
                .map_or(Value::Null, |(_, word)| Value::from(*word)),
        }
    }

    pub(super) fn describe_health(&self, now: Millis) -> String {
        let fallback = Format::default();
        let format = self.words.as_ref().map_or(&fallback, |words| &words.format);
        let mut parts = Vec::new();
        if self.safe {
            parts.push(joined(&self.health_word("safe")));
        }
        parts.push(match self.health.last_event_at {
            None => joined(&self.health_word("none")),
            Some(last) => {
                let duration = format_duration(now - last, format);
                let template = basics::to_text(&self.health_word("last"));
                fill(&template, &[("duration", &duration)])
            }
        });
        if !self.health.registry_found {
            parts.push(joined(&self.health_word("noRegistry")));
        }
        if self.health.overflow {
            parts.push(joined(&self.health_word("lost")));
        }
        parts.push(if self.errors == 0 {
            joined(&self.health_word("noErrors"))
        } else {
            let template = basics::to_text(&self.health_word("errors"));
            fill(&template, &[("n", &self.errors.to_string())])
        });
        parts.join(" · ")
    }

    pub(super) fn health_report(&self, full: bool, now: Millis) -> Option<String> {
        let engine = self.engine.as_ref();
        let report = Report {
            version: &self.version,
            at: now,
            alive: self.alive,
            safe: self.safe,
            errors: self.errors,
            last_error: self.last_error.as_deref(),
            health: &self.health,
            timer_wakeups: self.deadlines.wakeups(),
            animation_spent_ms: 0,
            engine: engine.map(crate::engine::Engine::stats),
            bubble: engine.is_some_and(crate::engine::Engine::bubble_shown),
            view: engine
                .filter(|_| full)
                .map(|engine| without_details(engine.view(now))),
            journal: engine
                .filter(|_| full)
                .map_or(&[], |engine| engine.journal()),
        };
        serde_json::to_value(&report)
            .ok()
            .map(|value| basics::stringify(&value))
    }
}
