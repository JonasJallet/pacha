use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::bridge::Host;
use crate::files::{EMBEDDED, failure, list, read_bounded, read_tail};
use crate::process::process_info;
use crate::request;
use crate::setup::{self, Wiring};
use crate::startup::Startup;
use crate::watch::Watcher;

pub use crate::files::{retrying, system_locale, write_text};
pub use crate::paths::{LOCK, NAME, Paths, XDG};
#[cfg(unix)]
pub use crate::process::process_info_by_ps;
pub use crate::watch::Change;

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64() * 1000.0)
}

pub struct Desk {
    origin: Instant,
    alarms: BTreeMap<u32, f64>,
    watcher: Watcher,
    pub force_polling: bool,
    pub views: Vec<(String, Value)>,
    pub cat: Vec<Value>,
    pub stopped: bool,
    pub verbose: bool,
}

impl Desk {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Desk {
        Desk {
            origin: Instant::now(),
            alarms: BTreeMap::new(),
            watcher: Watcher::new(waker),
            force_polling: false,
            views: Vec::new(),
            cat: Vec::new(),
            stopped: false,
            verbose: true,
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
        self.alarms
            .values()
            .chain(self.watcher.settling())
            .copied()
            .min_by(f64::total_cmp)
    }

    pub fn changes(&mut self, now: f64) -> Vec<Change> {
        let changes = self.watcher.changes(now);
        self.log_warnings();
        changes
    }

    fn log(&self, level: &str, text: &str) {
        if self.verbose {
            let _ = writeln!(std::io::stderr(), "[pacha] {level}: {text}");
        }
    }

    fn watch(&mut self, folder: &str) -> Result<u32, String> {
        let id = self.watcher.watch(folder, self.force_polling)?;
        self.log_warnings();
        Ok(id)
    }

    fn log_warnings(&mut self) {
        for warning in self.watcher.take_warnings() {
            self.log("warn", &warning);
        }
    }

    pub fn watch_count(&self) -> usize {
        self.watcher.watch_count()
    }

    pub fn alarm_count(&self) -> usize {
        self.alarms.len()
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

impl Host for Desk {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per operation of the JavaScript host"
    )]
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        Ok(match operation {
            "now" => json!(now()),
            "locale" => json!(system_locale()),
            "defaultLanguage" => std::env::var("PACHA_LANGUAGE")
                .ok()
                .filter(|value| !value.is_empty())
                .map_or(Value::Null, Value::String),
            "log" => {
                self.log(text(args, 0)?, text(args, 1)?);
                Value::Null
            }
            "kind" => {
                let path = text(args, 0)?;
                if path.starts_with(EMBEDDED) {
                    return Ok(json!("folder"));
                }
                match std::fs::metadata(path) {
                    Ok(metadata) if metadata.is_dir() => json!("folder"),
                    Ok(_) => json!("file"),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Value::Null,
                    Err(error) => return Err(failure(path, &error)),
                }
            }
            "ensureFolder" => {
                let path = text(args, 0)?;
                std::fs::create_dir_all(path).map_err(|error| failure(path, &error))?;
                Value::Null
            }
            "readBounded" => {
                match read_bounded(text(args, 0)?, number(args, 1)?.max(0.0) as u64)? {
                    Some(content) => json!(content),
                    None => Value::Null,
                }
            }
            "readTail" => match read_tail(text(args, 0)?, number(args, 1)?.max(0.0) as u64)? {
                Some(content) => json!(content),
                None => Value::Null,
            },
            "writeText" => {
                write_text(text(args, 0)?, text(args, 1)?)?;
                Value::Null
            }
            "remove" => {
                let path = text(args, 0)?;
                match retrying(cfg!(windows), || std::fs::remove_file(path)) {
                    Ok(()) => Value::Null,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Value::Null,
                    Err(error) => return Err(failure(path, &error)),
                }
            }
            "list" => list(text(args, 0)?)?,
            "arm" => {
                self.alarms.insert(
                    number(args, 0)? as u32,
                    self.clock() + number(args, 1)?.max(0.0),
                );
                Value::Null
            }
            "disarm" => {
                self.alarms.remove(&(number(args, 0)? as u32));
                Value::Null
            }
            "watch" => json!(self.watch(text(args, 0)?)?),
            "unwatch" => {
                self.watcher.forget(number(args, 0)? as u32);
                Value::Null
            }
            "processInfo" => process_info(number(args, 0)? as u64),
            "setupStatus" => json!(match setup::wiring(Path::new(text(args, 0)?)) {
                Wiring::Hooked => "hooked",
                Wiring::Outdated => "outdated",
                Wiring::Unhooked => "unhooked",
                Wiring::Absent => "absent",
            }),
            "reply" => {
                request::write_reply(
                    Path::new(text(args, 0)?),
                    text(args, 1)?,
                    args.get(2).unwrap_or(&Value::Null),
                )?;
                Value::Null
            }
            "hookup" => {
                let current = std::env::current_exe().map_err(|error| error.to_string())?;
                let installed = Startup::from_env().installed_exe();
                match setup::hookup(
                    &current,
                    &installed,
                    Path::new(text(args, 0)?),
                    Path::new(text(args, 1)?),
                ) {
                    Ok(message) => json!({"ok": true, "message": message}),
                    Err(message) => json!({"ok": false, "message": message}),
                }
            }
            "view" => {
                self.views.push((
                    text(args, 0)?.to_string(),
                    args.get(1).cloned().unwrap_or(Value::Null),
                ));
                Value::Null
            }
            "cat" => {
                self.cat.extend(
                    args.first()
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default(),
                );
                Value::Null
            }
            "stopped" => {
                self.stopped = true;
                Value::Null
            }
            other => return Err(format!("unknown operation: {other}")),
        })
    }
}
