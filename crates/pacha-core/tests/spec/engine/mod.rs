mod agents;
mod answers;
mod bubbles;
mod card_text;
mod cards;
mod clock;
mod contents;
mod decisions;
mod folders;
mod fuzz;
mod held;
mod hooks;
mod journal;
mod names;
mod notices;
mod own_notices;
mod panel;
mod pointer;
mod queue;
mod quota;
mod registry;
mod request_paths;
mod reset_times;
mod saved;
mod shapes;
mod snapshot;
mod states;
mod turns;
mod usage;
mod view;
mod written_names;

use crate::reader::label;
use crate::settings::{defaults, phrases};
use pacha_core::basics;
use pacha_core::engine::{
    Bubble, BubbleClose, BubbleKind, Effect, Engine, EnvironmentChange, SessionLine,
};
use pacha_core::reader::{
    HookEvent, Line, Question, RegistryEntry, Request, RequestKind, Status, Tone,
};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};

pub(super) const T0: Millis = Millis(1_800_000_000_000);
pub(super) const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(super) const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
pub(super) const C: &str = "cccccccc-0000-4000-8000-000000000003";
pub(super) const R1: Millis = Millis(T0.0 + 3 * 3_600_000);
pub(super) const WEEK: Millis = Millis(T0.0 + 3 * 24 * 3_600_000);

#[expect(
    clippy::unwrap_used,
    reason = "shipped settings that do not read are a mistake in the test"
)]
pub(crate) fn settings(overrides: Value) -> Settings {
    let mut table = defaults();
    if let Value::Object(overrides) = overrides {
        table.extend(overrides);
    }
    Settings::read(&table).unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "a shipped language file that does not read is a mistake in the test"
)]
pub(crate) fn french() -> (Phrases, Format) {
    let language = basics::parse(include_str!("../../../../../data/languages/fr.json")).unwrap();
    (
        Phrases::read(&phrases()),
        Format::read(language.get("format").unwrap()),
    )
}

pub(crate) fn reminders() -> Value {
    reminding(&[120_000, 600_000], &[300_000, 1_200_000], &[600_000])
}

pub(super) fn reminding(permission: &[u32], question: &[u32], failed: &[u32]) -> Value {
    json!({"remind": {"permission": permission, "question": question, "failed": failed}})
}

pub(crate) fn new_engine(overrides: Value) -> Engine {
    let (phrases, format) = french();
    Engine::new(settings(overrides), phrases, format)
}

pub(super) fn speaking(change: impl FnOnce(&mut Map<String, Value>), overrides: Value) -> Engine {
    let mut table = phrases();
    change(&mut table);
    let (_, format) = french();
    Engine::new(settings(overrides), Phrases::read(&table), format)
}

pub(crate) fn hook(session_id: &str, event: &str) -> HookEvent {
    HookEvent {
        event: event.to_owned(),
        session_id: session_id.into(),
        cwd: Some("/home/x/Dev/test".to_owned()),
        title: None,
        source: None,
        reason: None,
        notification_type: None,
        message: None,
        tool: None,
        tool_detail: String::new(),
        last_message: None,
        background_tasks: 0,
        background_agents: 0,
        error: None,
        error_details: None,
        partial: false,
        request_id: None,
        request: None,
        relative_path: false,
        from_agent: false,
    }
}

pub(crate) fn bash(session_id: &str, command: &str) -> HookEvent {
    HookEvent {
        tool: Some("Bash".to_owned()),
        tool_detail: command.to_owned(),
        ..hook(session_id, "PermissionRequest")
    }
}

pub(crate) fn permission(session_id: &str) -> HookEvent {
    bash(session_id, "npm run build")
}

pub(crate) fn stop(session_id: &str, last_message: &str) -> HookEvent {
    HookEvent {
        last_message: Some(last_message.to_owned()),
        ..hook(session_id, "Stop")
    }
}

pub(crate) fn failure(session_id: &str, error: Option<&str>) -> HookEvent {
    HookEvent {
        error: error.map(str::to_owned),
        ..hook(session_id, "StopFailure")
    }
}

pub(crate) fn quiet(on: bool) -> EnvironmentChange {
    EnvironmentChange {
        quiet: Some(on),
        ..EnvironmentChange::default()
    }
}

pub(crate) fn discreet(on: bool) -> EnvironmentChange {
    EnvironmentChange {
        discreet: Some(on),
        ..EnvironmentChange::default()
    }
}

pub(super) fn sick(on: bool) -> EnvironmentChange {
    EnvironmentChange {
        sick: Some(on),
        ..EnvironmentChange::default()
    }
}

pub(crate) fn close(close: BubbleClose) -> EnvironmentChange {
    EnvironmentChange {
        close: Some(close),
        ..EnvironmentChange::default()
    }
}

pub(crate) fn shown_at() -> Millis {
    T0 + settings(json!({})).settle_ms
}

pub(crate) fn command() -> Request {
    Request {
        kind: RequestKind::Command,
        lines: vec![Line {
            text: "git push".to_owned(),
            tone: Tone::Plain,
        }],
        questions: Vec::new(),
        truncated: false,
        text_at: None,
    }
}

pub(crate) fn question() -> Request {
    Request {
        kind: RequestKind::Question,
        lines: Vec::new(),
        questions: vec![Question {
            question: "Je crée salut.txt ?".to_owned(),
            labels: vec![label("Oui"), label("Non")],
            multi_select: false,
        }],
        truncated: false,
        text_at: None,
    }
}

pub(crate) fn plan() -> Request {
    Request {
        kind: RequestKind::Plan,
        lines: Vec::new(),
        questions: Vec::new(),
        truncated: false,
        text_at: None,
    }
}

pub(crate) fn record(session_id: &str, pid: u64) -> RegistryEntry {
    RegistryEntry {
        pid,
        session_id: session_id.into(),
        cwd: Some("/home/x/Dev/test".to_owned()),
        name: Some(format!("test-{}", basics::tail(&pid.to_string(), 2))),
        name_source: Some("derived".to_owned()),
        status: Some("idle".to_owned()),
        waiting_for: None,
        status_updated_at: Some(stamp(T0 - Millis(60_000))),
        proc_start: Some("1000".to_owned()),
        kind: Some("interactive".to_owned()),
    }
}

pub(crate) fn idle_since(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some("idle".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(session_id, pid)
    }
}

pub(crate) fn stamp(at: Millis) -> f64 {
    at.to_f64()
}

pub(crate) fn utc(_at: Millis) -> i32 {
    0
}

pub(crate) fn status(session_id: &str) -> Status {
    Status {
        session_id: session_id.into(),
        session_name: None,
        context_pct: None,
        five_hour: None,
        seven_day: None,
        cost: None,
    }
}

pub(crate) fn same(path: &str, found: &Value, expected: &Value) {
    if let (Some(found), Some(expected)) = (found.as_object(), expected.as_object()) {
        let keys = |fields: &Map<String, Value>| fields.keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys(found), keys(expected), "{path}");
        for ((key, found), expected) in found.iter().zip(expected.values()) {
            same(&format!("{path}/{key}"), found, expected);
        }
    } else if let (Some(found), Some(expected)) = (found.as_array(), expected.as_array()) {
        assert_eq!(found.len(), expected.len(), "{path}");
        for (index, (found, expected)) in found.iter().zip(expected).enumerate() {
            same(&format!("{path}/{index}"), found, expected);
        }
    } else {
        assert_eq!(found.to_string(), expected.to_string(), "{path}");
    }
}

pub(crate) fn session(engine: &Engine, session_id: &str, at: Millis) -> Option<SessionLine> {
    engine
        .view(at)
        .sessions
        .into_iter()
        .find(|line| line.id == session_id)
}

pub(crate) fn bubbles(effects: &[Effect]) -> Vec<Bubble> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Bubble(bubble) => Some(bubble.clone()),
            _ => None,
        })
        .collect()
}

pub(crate) fn kinds(shown: &[Bubble]) -> Vec<BubbleKind> {
    shown.iter().map(|bubble| bubble.kind).collect()
}

pub(crate) fn replies(effects: &[Effect]) -> Vec<Effect> {
    effects
        .iter()
        .filter(|effect| matches!(effect, Effect::Reply { .. }))
        .cloned()
        .collect()
}

pub(crate) fn hidden(effects: &[Effect]) -> Vec<u64> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::HideBubble { id } => Some(*id),
            _ => None,
        })
        .collect()
}

pub(crate) fn advance(engine: &mut Engine, until: Millis) -> Vec<Effect> {
    let mut effects = engine.drain_effects();
    for _ in 0..1000 {
        match engine.next_deadline() {
            Some(next) if next <= until => {
                engine.tick(next);
                effects.extend(engine.drain_effects());
            }
            _ => break,
        }
    }
    engine.tick(until);
    effects.extend(engine.drain_effects());
    effects
}
