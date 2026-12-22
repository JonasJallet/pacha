use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use pacha_core::host::{Change, Entry, Host as _, HostError, Kind, Level, WatchId, Wiring};
use pacha_core::js;
use pacha_core::reader::{ProcStat, ProcState};
use serde_json::{Value, json};

use crate::desk::Desk;
use crate::request;

pub trait Host {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String>;
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64() * 1000.0)
}

pub struct Bridge {
    pub desk: Desk,
    origin: Instant,
    alarms: BTreeMap<u32, f64>,
    pub views: Vec<(String, Value)>,
    pub cat: Vec<Value>,
    pub stopped: bool,
}

impl Bridge {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Bridge {
        Bridge {
            desk: Desk::new(waker),
            origin: Instant::now(),
            alarms: BTreeMap::new(),
            views: Vec::new(),
            cat: Vec::new(),
            stopped: false,
        }
    }

    pub fn clock(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
    }

    pub fn due_alarms(&mut self, now: f64) -> Vec<u32> {
        let mut due: Vec<(u32, f64)> = self
            .alarms
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(id, at)| (*id, *at))
            .collect();
        due.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (id, _) in &due {
            self.alarms.remove(id);
        }
        due.into_iter().map(|(id, _)| id).collect()
    }

    pub fn next_wake(&self) -> Option<f64> {
        let clock = self.clock();
        let settled = self
            .desk
            .settle_wait()
            .map(|wait| clock + wait.as_secs_f64() * 1000.0);
        self.alarms
            .values()
            .copied()
            .chain(settled)
            .min_by(f64::total_cmp)
    }

    pub fn changes(&mut self) -> Vec<Change> {
        self.desk.changes()
    }

    pub fn watch_count(&self) -> usize {
        self.desk.watch_count()
    }

    pub fn alarm_count(&self) -> usize {
        self.alarms.len()
    }

    fn answer(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        let desk = &mut self.desk;
        match operation {
            "processInfo" => desk
                .process_info(whole(args, 0)?)
                .map(process)
                .map_err(failed),
            "setupStatus" => desk
                .setup_status(text(args, 0)?)
                .map(wiring)
                .map_err(failed),
            "reply" => {
                request::write_reply(
                    Path::new(text(args, 0)?),
                    text(args, 1)?,
                    args.get(2).unwrap_or(&Value::Null),
                )?;
                Ok(Value::Null)
            }
            "hookup" => desk
                .hookup(text(args, 0)?, text(args, 1)?)
                .map(|hookup| json!({"ok": hookup.ok, "message": hookup.message}))
                .map_err(failed),
            "view" => {
                self.views.push((
                    text(args, 0)?.to_string(),
                    args.get(1).cloned().unwrap_or(Value::Null),
                ));
                Ok(Value::Null)
            }
            "cat" => {
                let commands = args.first().and_then(Value::as_array);
                self.cat.extend(commands.into_iter().flatten().cloned());
                Ok(Value::Null)
            }
            "stopped" => {
                self.stopped = true;
                Ok(Value::Null)
            }
            other => Err(format!("unknown operation: {other}")),
        }
    }
}

impl Host for Bridge {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        let desk = &mut self.desk;
        match operation {
            "now" => Ok(json!(now())),
            "locale" => Ok(desk.locale().map_or(Value::Null, Value::String)),
            "defaultLanguage" => Ok(desk.default_language().map_or(Value::Null, Value::String)),
            "log" => {
                desk.log(level(text(args, 0)?)?, text(args, 1)?);
                Ok(Value::Null)
            }
            "kind" => desk.kind(text(args, 0)?).map(kind).map_err(failed),
            "ensureFolder" => done(desk.ensure_folder(text(args, 0)?)),
            "readBounded" => read(desk.read_bounded(text(args, 0)?, size(args, 1)?)),
            "readTail" => read(desk.read_tail(text(args, 0)?, size(args, 1)?)),
            "writeText" => done(desk.write_text(text(args, 0)?, text(args, 1)?)),
            "remove" => done(desk.remove(text(args, 0)?)),
            "list" => desk.list(text(args, 0)?).map(entries).map_err(failed),
            "arm" => {
                let at = self.clock() + number(args, 1)?.max(0.0);
                self.alarms.insert(alarm(args)?, at);
                Ok(Value::Null)
            }
            "disarm" => {
                self.alarms.remove(&alarm(args)?);
                Ok(Value::Null)
            }
            "watch" => desk
                .watch(text(args, 0)?)
                .map(|watch| json!(watch.0))
                .map_err(failed),
            "unwatch" => {
                desk.unwatch(WatchId(whole(args, 0)?));
                Ok(Value::Null)
            }
            _ => self.answer(operation, args),
        }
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

fn alarm(args: &[Value]) -> Result<u32, String> {
    u32::try_from(whole(args, 0)?).map_err(|error| error.to_string())
}

fn level(name: &str) -> Result<Level, String> {
    match name {
        "info" => Ok(Level::Info),
        "warn" => Ok(Level::Warn),
        "error" => Ok(Level::Error),
        other => Err(format!("unknown log level: {other}")),
    }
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
