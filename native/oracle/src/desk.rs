use crate::brain::utc_offset;
use pacha_core::brain::WindowSettings;
use pacha_core::host::{Entry, Host, HostError, Kind, Level, Paths, WatchId, Wiring};
use pacha_core::js;
use pacha_core::memory::Memory;
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SETTINGS: &str = include_str!("../../../data/settings.json");

pub const VERSION: &str = "test";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calls {
    pub views: Vec<Value>,
    pub cat: Vec<Value>,
    pub stopped: u64,
    pub logs: Vec<Value>,
}

pub fn paths() -> Paths {
    Paths::new(
        "/run/pacha",
        "/config/pacha",
        "/state/pacha",
        "/home/.claude/sessions",
        "/app/data",
    )
}

pub fn default_world(now: Millis) -> Memory {
    let paths = paths();
    let mut world = Memory::new(now);
    world.put(&format!("{}/settings.json", paths.data), SETTINGS);
    for (code, text) in pacha_lib::builtin::LANGUAGES {
        world.put(&format!("{}/languages/{code}.json", paths.data), text);
    }
    world.mkdir(&paths.registry);
    world.set_wiring(Ok(Wiring::Hooked));
    world.set_utc_offset(utc_offset);
    world
}

pub fn log_lines(logs: &[(Level, String)]) -> Vec<Value> {
    logs.iter()
        .map(|(level, text)| {
            let first = text.split('\n').next().unwrap_or_default();
            json!([level_name(*level), first])
        })
        .collect()
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Info => "info",
        Level::Warn => "warn",
        Level::Error => "error",
    }
}

fn level(name: &str) -> Result<Level, String> {
    match name {
        "info" => Ok(Level::Info),
        "warn" => Ok(Level::Warn),
        "error" => Ok(Level::Error),
        other => Err(format!("unknown log level: {other}")),
    }
}

fn text(args: &[Value], index: usize) -> Result<&str, String> {
    args.get(index)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("argument {index}: text expected"))
}

fn number(args: &[Value], index: usize) -> Result<f64, String> {
    args.get(index)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("argument {index}: number expected"))
}

fn whole(args: &[Value], index: usize) -> Result<u64, String> {
    args.get(index)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("argument {index}: whole number expected"))
}

fn size(args: &[Value], index: usize) -> Result<usize, String> {
    usize::try_from(whole(args, index)?).map_err(|error| error.to_string())
}

fn failed(error: HostError) -> String {
    error.0
}

fn done(result: Result<(), HostError>) -> Result<Value, String> {
    result.map(|()| Value::Null).map_err(failed)
}

fn read(result: Result<Option<String>, HostError>) -> Result<Value, String> {
    result
        .map(|text| text.map_or(Value::Null, Value::String))
        .map_err(failed)
}

fn kind(kind: Option<Kind>) -> Value {
    match kind {
        Some(Kind::File) => json!("file"),
        Some(Kind::Folder) => json!("folder"),
        None => Value::Null,
    }
}

fn entries(entries: Vec<Entry>) -> Value {
    entries
        .into_iter()
        .map(|entry| json!({"name": entry.name, "mtime": entry.mtime}))
        .collect()
}

fn process(info: Option<ProcStat>) -> Value {
    let Some(info) = info else {
        return Value::Null;
    };
    let state = match info.state {
        ProcState::Running => "running",
        ProcState::Stopped => "stopped",
        ProcState::Missing => "missing",
    };
    let start = (!info.start_time.is_empty()).then_some(info.start_time);
    json!({"state": state, "startTime": start, "ppid": info.ppid.map(js::number)})
}

fn wiring(wiring: Wiring) -> Value {
    json!(match wiring {
        Wiring::Hooked => "hooked",
        Wiring::Outdated => "outdated",
        Wiring::Unhooked => "unhooked",
        Wiring::Absent => "absent",
    })
}

#[derive(Debug)]
pub struct JsDesk {
    world: Memory,
    alarms: BTreeMap<u64, f64>,
    calls: Calls,
    logged: usize,
    board: Option<Value>,
    settings: Option<Value>,
}

impl JsDesk {
    pub fn new(world: Memory) -> JsDesk {
        JsDesk {
            world,
            alarms: BTreeMap::new(),
            calls: Calls::default(),
            logged: 0,
            board: None,
            settings: None,
        }
    }

    pub fn world(&self) -> &Memory {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut Memory {
        &mut self.world
    }

    pub fn board(&self) -> Option<&Value> {
        self.board.as_ref()
    }

    pub fn next_alarm(&self) -> Option<f64> {
        self.alarms.values().copied().min_by(f64::total_cmp)
    }

    pub fn take_due(&mut self, now: f64) -> Option<u64> {
        let (id, _) = self
            .alarms
            .iter()
            .filter(|(_, at)| **at <= now)
            .min_by(|(a, at_a), (b, at_b)| at_a.total_cmp(at_b).then(a.cmp(b)))?;
        let id = *id;
        self.alarms.remove(&id);
        Some(id)
    }

    pub fn take_settings(&mut self) -> Option<Value> {
        self.settings.take()
    }

    fn keep_settings(&mut self, settings: Option<&mut Value>) {
        let Some(settings) = settings else {
            return;
        };
        self.settings = Some(match settings.as_object().map(WindowSettings::read) {
            Some(window) => std::mem::replace(settings, json!(window)),
            None => settings.clone(),
        });
    }

    pub fn take_calls(&mut self) -> Calls {
        let mut calls = std::mem::take(&mut self.calls);
        let logs = self.world.logs();
        calls.logs = log_lines(logs.get(self.logged..).unwrap_or_default());
        self.logged = logs.len();
        calls
    }

    pub fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        let world = &mut self.world;
        match operation {
            "now" => Ok(js::number(world.time().to_f64())),
            "locale" => Ok(world.locale().map_or(Value::Null, Value::String)),
            "defaultLanguage" => Ok(world.default_language().map_or(Value::Null, Value::String)),
            "log" => {
                world.log(level(text(args, 0)?)?, text(args, 1)?);
                Ok(Value::Null)
            }
            "kind" => world.kind(text(args, 0)?).map(kind).map_err(failed),
            "ensureFolder" => done(world.ensure_folder(text(args, 0)?)),
            "readBounded" => read(world.read_bounded(text(args, 0)?, size(args, 1)?)),
            "readTail" => read(world.read_tail(text(args, 0)?, size(args, 1)?)),
            "writeText" => done(world.write_text(text(args, 0)?, text(args, 1)?)),
            "remove" => done(world.remove(text(args, 0)?)),
            "list" => world.list(text(args, 0)?).map(entries).map_err(failed),
            "arm" => {
                let at = world.time().to_f64() + number(args, 1)?.max(0.0);
                self.alarms.insert(whole(args, 0)?, at);
                Ok(Value::Null)
            }
            "disarm" => {
                self.alarms.remove(&whole(args, 0)?);
                Ok(Value::Null)
            }
            "watch" => world
                .watch(text(args, 0)?)
                .map(|watch| json!(watch.0))
                .map_err(failed),
            "unwatch" => {
                world.unwatch(WatchId(whole(args, 0)?));
                Ok(Value::Null)
            }
            _ => self.answer(operation, args),
        }
    }

    fn answer(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        let world = &mut self.world;
        match operation {
            "processInfo" => world
                .process_info(whole(args, 0)?)
                .map(process)
                .map_err(failed),
            "setupStatus" => world
                .setup_status(text(args, 0)?)
                .map(wiring)
                .map_err(failed),
            "reply" => {
                let body = args.get(2).unwrap_or(&Value::Null);
                done(world.write_reply(text(args, 0)?, text(args, 1)?, body))
            }
            "hookup" => world
                .hookup(text(args, 0)?, text(args, 1)?)
                .map(|hookup| json!({"ok": hookup.ok, "message": hookup.message}))
                .map_err(failed),
            "view" => {
                let mut args = args.to_vec();
                if let Some((Value::String(method), rest)) = args.split_first_mut() {
                    let data = rest.first_mut();
                    match method.as_str() {
                        "update" => self.board = data.cloned(),
                        "create" => {
                            self.keep_settings(data.and_then(|data| data.get_mut("settings")));
                        }
                        "applySettings" => self.keep_settings(data),
                        _ => {}
                    }
                }
                self.calls.views.push(Value::Array(args));
                Ok(Value::Null)
            }
            "cat" => {
                let commands = args.first().and_then(Value::as_array);
                self.calls
                    .cat
                    .extend(commands.into_iter().flatten().cloned());
                Ok(Value::Null)
            }
            "stopped" => {
                self.calls.stopped = self.calls.stopped.saturating_add(1);
                Ok(Value::Null)
            }
            other => Err(format!("unknown operation: {other}")),
        }
    }
}
