mod clock_paths;
mod commands;
mod deadlines;
mod downgrade;
mod events;
mod failures;
mod hookup;
mod language;
mod life;
mod more_paths;
mod names;
mod order;
mod paths;
mod prefs;
mod start;
mod unheard;
mod window;

use pacha_core::brain::{Action, Board, Brain, Creation, Input, Output, Probe};
use pacha_core::conductor::{Health, ViewPrefs};
use pacha_core::engine::{Bubble, SessionLine};
use pacha_core::host::{Level, Paths};
use pacha_core::memory::{Memory, T0};
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub(crate) static PATHS: LazyLock<Paths> = LazyLock::new(|| {
    Paths::new(
        "/run/pacha",
        "/config/pacha",
        "/state/pacha",
        "/home/.claude/sessions",
        "/app/data",
    )
});

pub(crate) const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub(crate) const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

pub(crate) const SETTINGS: &str = include_str!("../../../../../data/settings.json");
pub(crate) const LANGUAGE_FILES: [(&str, &str); 3] = [
    ("fr", include_str!("../../../../../data/languages/fr.json")),
    ("en", include_str!("../../../../../data/languages/en.json")),
    ("ja", include_str!("../../../../../data/languages/ja.json")),
];

pub(crate) fn world_without_registry() -> Memory {
    let mut world = Memory::new(T0);
    world.put(&format!("{}/settings.json", PATHS.data), SETTINGS);
    for (code, text) in LANGUAGE_FILES {
        world.put(&format!("{}/languages/{code}.json", PATHS.data), text);
    }
    world
}

pub(crate) fn world() -> Memory {
    let mut world = world_without_registry();
    world.mkdir(&PATHS.registry);
    world
}

pub(crate) fn boot(prepare: impl FnOnce(&mut Memory)) -> Brain<Memory> {
    boot_first(|world| {
        world.mkdir(&PATHS.runtime);
        prepare(world);
    })
}

pub(crate) fn boot_first(prepare: impl FnOnce(&mut Memory)) -> Brain<Memory> {
    let mut world = world();
    prepare(&mut world);
    let now = world.time();
    Brain::start(world, PATHS.clone(), "test", now)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Boot {
    pub(crate) first_run: bool,
    pub(crate) locale: &'static str,
    pub(crate) start_language: Option<&'static str>,
}

pub(crate) const BOOT: Boot = Boot {
    first_run: false,
    locale: "fr_FR.UTF-8",
    start_language: Some("fr"),
};

pub(crate) fn boot_with(prepare: impl FnOnce(&mut Memory), options: Boot) -> Brain<Memory> {
    let prepare = |world: &mut Memory| {
        world.set_locale(Some(options.locale.to_owned()));
        world.set_default_language(options.start_language.map(str::to_owned));
        prepare(world);
    };
    if options.first_run {
        boot_first(prepare)
    } else {
        boot(prepare)
    }
}

pub(crate) fn advance(brain: &mut Brain<Memory>, ms: i64) {
    let target = brain.host().time() + Millis(ms);
    for _ in 0..2000 {
        let Some(due) = brain.next_deadline().filter(|due| *due <= target) else {
            break;
        };
        let now = due.max(brain.host().time());
        brain.host_mut().set_time(now);
        brain.handle(Input::Timer, now);
    }
    brain.host_mut().set_time(target);
}

pub(crate) fn deliver(brain: &mut Brain<Memory>) {
    let now = brain.host().time();
    for change in brain.host_mut().take_changes() {
        brain.handle(Input::Changed(change), now);
    }
}

pub(crate) fn act(brain: &mut Brain<Memory>, action: Action) {
    let now = brain.host().time();
    brain.handle(Input::Action(action), now);
}

pub(crate) fn english(brain: &mut Brain<Memory>) {
    let english = Action::Language {
        value: "en".to_owned(),
    };
    act(brain, english);
}

pub(crate) fn outputs(brain: &mut Brain<Memory>) -> Vec<Output> {
    std::iter::from_fn(|| brain.poll_output()).collect()
}

pub(crate) fn views(outputs: &[Output]) -> usize {
    outputs
        .iter()
        .filter(|output| matches!(output, Output::View(_)))
        .count()
}

pub(crate) fn count(outputs: &[Output], wanted: &Output) -> usize {
    outputs.iter().filter(|output| *output == wanted).count()
}

pub(crate) fn logged(brain: &Brain<Memory>, level: Level, text: &str) -> bool {
    brain
        .host()
        .logs()
        .iter()
        .any(|(at, line)| *at == level && line.contains(text))
}

pub(crate) fn kinds(outputs: &[Output]) -> Vec<&'static str> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::ShowBubble(bubble) => Some(bubble.kind.name()),
            _ => None,
        })
        .collect()
}

pub(crate) fn bubbles(outputs: &[Output]) -> Vec<&Bubble> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::ShowBubble(bubble) => Some(bubble),
            _ => None,
        })
        .collect()
}

#[expect(
    clippy::expect_used,
    reason = "a view that was never built is a broken test"
)]
pub(crate) fn last_prefs(outputs: &[Output]) -> &ViewPrefs {
    outputs
        .iter()
        .rev()
        .find_map(|output| match output {
            Output::Prefs(prefs) => Some(prefs),
            Output::Create(creation) => Some(&creation.prefs),
            _ => None,
        })
        .expect("the view was built")
}

pub(crate) fn created(outputs: &[Output]) -> Option<&Creation> {
    outputs.iter().find_map(|output| match output {
        Output::Create(creation) => Some(creation),
        _ => None,
    })
}

pub(crate) fn last_board(outputs: &[Output]) -> Option<&Board> {
    outputs.iter().rev().find_map(|output| match output {
        Output::View(board) => Some(board),
        _ => None,
    })
}

pub(crate) fn session_of<'a>(outputs: &'a [Output], id: &str) -> Option<&'a SessionLine> {
    last_board(outputs)?
        .view
        .sessions
        .iter()
        .find(|line| line.id == id)
}

#[expect(
    clippy::panic,
    reason = "a cat gone before the test reads it is a broken test"
)]
pub(crate) fn running(brain: &Brain<Memory>) -> (bool, u64, Option<String>) {
    match brain.probe() {
        Probe::Running {
            alive,
            errors,
            last_error,
            ..
        } => (alive, errors, last_error),
        Probe::Gone => panic!("the cat is gone"),
    }
}

#[expect(
    clippy::panic,
    reason = "a cat gone before the test reads it is a broken test"
)]
pub(crate) fn health(brain: &Brain<Memory>) -> Health {
    match brain.probe() {
        Probe::Running { health, .. } => health,
        Probe::Gone => panic!("the cat is gone"),
    }
}

fn with_fields(mut base: Map<String, Value>, fields: Value) -> String {
    if let Value::Object(fields) = fields {
        base.extend(fields);
    }
    Value::Object(base).to_string()
}

pub(crate) fn hook(session_id: &str, event: &str, fields: Value) -> String {
    let mut base = Map::new();
    base.insert("session_id".to_owned(), json!(session_id));
    base.insert("cwd".to_owned(), json!("/home/x/Dev/shop"));
    base.insert("hook_event_name".to_owned(), json!(event));
    with_fields(base, fields)
}

pub(crate) fn record(session_id: &str, pid: u64, fields: Value) -> String {
    let mut base = Map::new();
    base.insert("pid".to_owned(), json!(pid));
    base.insert("sessionId".to_owned(), json!(session_id));
    base.insert("cwd".to_owned(), json!("/home/x/Dev/shop"));
    base.insert("name".to_owned(), json!(format!("shop-{pid}")));
    base.insert("nameSource".to_owned(), json!("derived"));
    base.insert("status".to_owned(), json!("idle"));
    base.insert("waitingFor".to_owned(), Value::Null);
    base.insert("statusUpdatedAt".to_owned(), json!(T0.0 - 1000));
    base.insert("procStart".to_owned(), json!("1000"));
    base.insert("kind".to_owned(), json!("interactive"));
    with_fields(base, fields)
}

pub(crate) fn process(state: ProcState) -> ProcStat {
    ProcStat {
        state,
        start_time: String::new(),
        ppid: None,
    }
}

#[expect(
    clippy::panic,
    reason = "a cat gone before the test reads it is a broken test"
)]
pub(crate) fn probe_counts(brain: &Brain<Memory>) -> (bool, usize, usize) {
    match brain.probe() {
        Probe::Running {
            safe,
            alarms,
            watches,
            ..
        } => (safe, alarms, watches),
        Probe::Gone => panic!("the cat is gone"),
    }
}
