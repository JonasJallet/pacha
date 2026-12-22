use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use notify::event::{AccessKind, AccessMode, ModifyKind, RenameMode};
use notify::{
    Config, EventKind, EventKindMask, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher,
};
use serde_json::{Value, json};

use crate::bridge::Host;
use crate::request;
use crate::setup::{self, Wiring};
use crate::startup::Startup;

const EMBEDDED: &str = "embedded:";
const LANGUAGES: [(&str, &str); 3] = [
    ("fr", include_str!("../../../data/languages/fr.json")),
    ("en", include_str!("../../../data/languages/en.json")),
    ("ja", include_str!("../../../data/languages/ja.json")),
];

const DATA: &[(&str, &str)] = &[("settings.json", include_str!("../../../data/settings.json"))];
const SETTLE_MS: f64 = 40.0;
const POLL: Duration = Duration::from_secs(2);
pub const XDG: bool = cfg!(all(unix, not(target_os = "macos")));
const CLAUDE_MEMO: &str = "claude-dir";
pub const NAME: &str = "pacha";
pub const LOCK: &str = "pacha.lock";

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64() * 1000.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub runtime: PathBuf,
    pub config: PathBuf,
    pub state: PathBuf,
    pub registry: PathBuf,
    pub volatile: bool,
}

impl Paths {
    pub fn from_env(home: &Path, variable: impl Fn(&str) -> Option<String>) -> Paths {
        let declared = variable("CLAUDE_CONFIG_DIR").is_some_and(|value| !value.is_empty());
        let mut paths = Paths::locate(home, &variable, XDG);
        if !declared && let Some(folder) = paths.remembered_claude() {
            paths.registry = folder.join("sessions");
        }
        paths
    }

    pub fn locate(home: &Path, variable: impl Fn(&str) -> Option<String>, xdg: bool) -> Paths {
        Paths::locate_named(home, variable, xdg, NAME)
    }

    pub fn locate_named(
        home: &Path,
        variable: impl Fn(&str) -> Option<String>,
        xdg: bool,
        name: &str,
    ) -> Paths {
        let set = |name: &str| {
            variable(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let system = |name: &str| if xdg { set(name) } else { None };
        let config = system("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join(name);
        let state = system("XDG_STATE_HOME")
            .unwrap_or_else(|| home.join(".local").join("state"))
            .join(name);
        let (runtime, volatile) = match system("XDG_RUNTIME_DIR") {
            Some(folder) => (folder.join(name), true),
            None => (home.join(".cache").join(name), false),
        };
        let registry = set("CLAUDE_CONFIG_DIR")
            .unwrap_or_else(|| home.join(".claude"))
            .join("sessions");
        Paths {
            runtime,
            config,
            state,
            registry,
            volatile,
        }
    }

    pub fn claude(&self) -> PathBuf {
        self.registry
            .parent()
            .map_or_else(|| self.registry.clone(), Path::to_path_buf)
    }

    fn remembered_claude(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.config.join(CLAUDE_MEMO)).ok()?;
        let folder = text.trim();
        (!folder.is_empty()).then(|| PathBuf::from(folder))
    }

    pub fn remember_claude(&self, folder: Option<&Path>) -> Result<(), String> {
        let memo = self.config.join(CLAUDE_MEMO);
        match folder {
            Some(folder) => {
                std::fs::create_dir_all(&self.config)
                    .map_err(|error| failure(&self.config.to_string_lossy(), &error))?;
                write_text(&memo.to_string_lossy(), &format!("{}\n", folder.display()))
            }
            None => match std::fs::remove_file(&memo) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(failure(&memo.to_string_lossy(), &error))
                }
                _ => Ok(()),
            },
        }
    }

    pub fn running(&self) -> bool {
        self.held(LOCK)
    }

    pub fn held(&self, lock: &str) -> bool {
        match std::fs::File::open(self.state.join(lock)) {
            Ok(lock) => matches!(
                lock.try_lock_shared(),
                Err(std::fs::TryLockError::WouldBlock)
            ),
            Err(_) => false,
        }
    }

    pub fn to_json(&self) -> Value {
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        json!({
            "runtime": text(self.runtime.clone()),
            "config": text(self.config.clone()),
            "state": text(self.state.clone()),
            "events": text(self.runtime.join("events")),
            "status": text(self.runtime.join("status")),
            "snapshot": text(self.runtime.join("state.json")),
            "health": text(self.runtime.join("health.json")),
            "overflow": text(self.runtime.join("overflow")),
            "marker": text(self.state.join("starting")),
            "stop": text(self.config.join("stop")),
            "prefs": text(self.config.join("prefs.json")),
            "names": text(self.state.join("names.json")),
            "userSettings": text(self.config.join("settings.json")),
            "registry": text(self.registry.clone()),
            "data": EMBEDDED,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub watch: u32,
    pub name: String,
    pub kind: &'static str,
}

struct Watch {
    folder: PathBuf,
    settles: bool,
    polled: bool,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct Desk {
    origin: Instant,
    alarms: BTreeMap<u32, f64>,
    watches: HashMap<u32, Watch>,
    next_watch: u32,
    native: Option<RecommendedWatcher>,
    poller: Option<PollWatcher>,
    sender: Sender<notify::Result<notify::Event>>,
    receiver: Receiver<notify::Result<notify::Event>>,
    settling: HashMap<(u32, String), f64>,
    waker: Waker,
    pub force_polling: bool,
    pub views: Vec<(String, Value)>,
    pub cat: Vec<Value>,
    pub stopped: bool,
    pub verbose: bool,
}

impl Desk {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Desk {
        let (sender, receiver) = channel();
        Desk {
            origin: Instant::now(),
            alarms: BTreeMap::new(),
            watches: HashMap::new(),
            next_watch: 0,
            native: None,
            poller: None,
            sender,
            receiver,
            settling: HashMap::new(),
            waker: Arc::new(waker),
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
            .chain(self.settling.values())
            .copied()
            .min_by(f64::total_cmp)
    }

    pub fn changes(&mut self, now: f64) -> Vec<Change> {
        let mut changes = Vec::new();
        while let Ok(result) = self.receiver.try_recv() {
            let event = match result {
                Ok(event) => event,
                Err(error) => {
                    self.log("warn", &format!("watcher: {error}"));
                    continue;
                }
            };
            for path in &event.paths {
                let gone: Vec<u32> = self
                    .watches
                    .iter()
                    .filter(|(_, watch)| watch.folder == *path)
                    .map(|(id, _)| *id)
                    .collect();
                for id in gone {
                    if matches!(event.kind, EventKind::Remove(_)) || !path.exists() {
                        self.forget(id);
                        changes.push(Change {
                            watch: id,
                            name: String::new(),
                            kind: "gone",
                        });
                    }
                }
                let Some(name) = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                else {
                    continue;
                };
                let inside: Vec<(u32, bool)> = self
                    .watches
                    .iter()
                    .filter(|(_, watch)| path.parent() == Some(watch.folder.as_path()))
                    .map(|(id, watch)| (*id, watch.settles))
                    .collect();
                for (id, settles) in inside {
                    match classify(event.kind) {
                        Seen::Written => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(Change {
                                watch: id,
                                name: name.clone(),
                                kind: "written",
                            });
                        }
                        Seen::Touched => {
                            changes.push(Change {
                                watch: id,
                                name: name.clone(),
                                kind: "changed",
                            });
                            if settles {
                                self.settling.insert((id, name.clone()), now + SETTLE_MS);
                            }
                        }
                        Seen::Deleted => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(Change {
                                watch: id,
                                name: name.clone(),
                                kind: "deleted",
                            });
                        }
                        Seen::Nothing => {}
                    }
                }
            }
        }
        let settled: Vec<(u32, String)> = self
            .settling
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(key, _)| key.clone())
            .collect();
        for key in settled {
            self.settling.remove(&key);
            changes.push(Change {
                watch: key.0,
                name: key.1,
                kind: "written",
            });
        }
        changes
    }

    fn log(&self, level: &str, text: &str) {
        if self.verbose {
            let _ = writeln!(std::io::stderr(), "[pacha] {level}: {text}");
        }
    }

    fn watch(&mut self, folder: &str) -> Result<u32, String> {
        let path = PathBuf::from(folder);
        let mut reason = String::new();
        let mut polled = self.force_polling;
        if !polled {
            match self.native_watch(&path) {
                Ok(()) => {}
                Err(error) => {
                    reason = error;
                    polled = true;
                }
            }
        }
        if polled {
            if let Err(error) = self.poll_watch(&path) {
                let first = if reason.is_empty() {
                    String::new()
                } else {
                    format!("{reason}, ")
                };
                return Err(format!("cannot watch {folder}: {first}{error}"));
            }
            if !reason.is_empty() {
                self.log(
                    "warn",
                    &format!(
                        "system watcher refused for {folder} ({reason}): polling every {} s",
                        POLL.as_secs()
                    ),
                );
            }
        }
        self.next_watch += 1;
        self.watches.insert(
            self.next_watch,
            Watch {
                folder: path,
                settles: polled || !cfg!(target_os = "linux"),
                polled,
            },
        );
        Ok(self.next_watch)
    }

    fn handler(&self) -> impl Fn(notify::Result<notify::Event>) + Send + 'static {
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        move |result| {
            let _ = sender.send(result);
            waker();
        }
    }

    fn native_watch(&mut self, path: &Path) -> Result<(), String> {
        if self.native.is_none() {
            let config = Config::default()
                .with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE);
            self.native = Some(
                RecommendedWatcher::new(self.handler(), config)
                    .map_err(|error| error.to_string())?,
            );
        }
        let watcher = self.native.as_mut().expect("watcher created");
        watcher
            .watch(path, RecursiveMode::NonRecursive)
            .map_err(|error| error.to_string())
    }

    fn poll_watch(&mut self, path: &Path) -> Result<(), String> {
        if self.poller.is_none() {
            let config = Config::default().with_poll_interval(POLL);
            self.poller =
                Some(PollWatcher::new(self.handler(), config).map_err(|error| error.to_string())?);
        }
        let watcher = self.poller.as_mut().expect("watcher created");
        watcher
            .watch(path, RecursiveMode::NonRecursive)
            .map_err(|error| error.to_string())
    }

    fn forget(&mut self, id: u32) {
        let Some(watch) = self.watches.remove(&id) else {
            return;
        };
        self.settling.retain(|(owner, _), _| *owner != id);
        if self
            .watches
            .values()
            .any(|other| other.folder == watch.folder && other.polled == watch.polled)
        {
            return;
        }
        if watch.polled {
            if let Some(watcher) = self.poller.as_mut() {
                let _ = watcher.unwatch(&watch.folder);
            }
        } else if let Some(watcher) = self.native.as_mut() {
            let _ = watcher.unwatch(&watch.folder);
        }
        if !self.watches.values().any(|other| other.polled) {
            self.poller = None;
        }
        if !self.watches.values().any(|other| !other.polled) {
            self.native = None;
        }
    }

    pub fn watch_count(&self) -> usize {
        self.watches.len()
    }

    pub fn alarm_count(&self) -> usize {
        self.alarms.len()
    }
}

enum Seen {
    Written,
    Touched,
    Deleted,
    Nothing,
}

fn classify(kind: EventKind) -> Seen {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write))
        | EventKind::Modify(ModifyKind::Name(RenameMode::To)) => Seen::Written,
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) | EventKind::Remove(_) => {
            Seen::Deleted
        }
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any => Seen::Touched,
        _ => Seen::Nothing,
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

fn failure(path: &str, error: &std::io::Error) -> String {
    format!("{path}: {error}")
}

fn read_tail(path: &str, max: u64) -> Result<Option<String>, String> {
    use std::io::{Seek, SeekFrom};
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, &error)),
    };
    let length = file
        .metadata()
        .map_err(|error| failure(path, &error))?
        .len();
    file.seek(SeekFrom::Start(length.saturating_sub(max)))
        .map_err(|error| failure(path, &error))?;
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, &error)),
    }
}

pub fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

fn read_bounded(path: &str, max: u64) -> Result<Option<String>, String> {
    if let Some(name) = path.strip_prefix(EMBEDDED) {
        let name = name.trim_start_matches('/');
        if let Some(code) = name
            .strip_prefix("languages/")
            .and_then(|file| file.strip_suffix(".json"))
        {
            return Ok(LANGUAGES
                .iter()
                .find(|(known, _)| *known == code)
                .map(|(_, content)| content.to_string()));
        }
        return Ok(DATA
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, content)| content.to_string()));
    }
    let file = match retrying(cfg!(windows), || std::fs::File::open(path)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, &error)),
    };
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, &error)),
    }
}

pub fn retrying<T>(
    patient: bool,
    mut act: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let busy = |error: &std::io::Error| {
        error.kind() == std::io::ErrorKind::PermissionDenied
            || matches!(error.raw_os_error(), Some(32 | 33))
    };
    let mut tries = 0u64;
    loop {
        match act() {
            Err(error) if patient && tries < 5 && busy(&error) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(15 * tries));
            }
            other => return other,
        }
    }
}

pub fn write_text(path: &str, content: &str) -> Result<(), String> {
    let temporary = format!("{path}.{}.tmp", std::process::id());
    let replace = || retrying(cfg!(windows), || std::fs::rename(&temporary, path));
    std::fs::write(&temporary, content)
        .and_then(|()| replace())
        .map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            failure(path, &error)
        })
}

fn list(path: &str) -> Result<Value, String> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(json!([])),
        Err(error) => return Err(failure(path, &error)),
    };
    let mut listed = Vec::new();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0.0, |elapsed| (elapsed.as_secs_f64() * 1000.0).floor());
        listed.push(json!({"name": entry.file_name().to_string_lossy(), "mtime": mtime, "size": metadata.len()}));
    }
    Ok(Value::Array(listed))
}

fn process_info(pid: u64) -> Value {
    #[cfg(target_os = "linux")]
    return process_info_by_proc(pid);
    #[cfg(all(unix, not(target_os = "linux")))]
    return process_info_by_ps(pid);
    #[cfg(windows)]
    return process_info_by_handle(pid);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        Value::Null
    }
}

fn gone() -> Value {
    json!({"state": "missing", "startTime": null, "ppid": null})
}

#[cfg(unix)]
pub fn process_info_by_ps(pid: u64) -> Value {
    let output = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(output) = output else {
        return Value::Null;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.split_whitespace();
    let Some(state) = fields.next() else {
        return gone();
    };
    let state = match state.chars().next() {
        Some('T' | 't') => "stopped",
        Some('Z' | 'X' | 'x') => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": null, "ppid": fields.next().and_then(|parent| parent.parse::<u64>().ok())})
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the process is asked through the Win32 C interface"
)]
fn process_info_by_handle(pid: u64) -> Value {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Ok(pid) = u32::try_from(pid) else {
        return gone();
    };
    // SAFETY: the handle is checked for null before use and closed exactly once,
    // and code is a live local the call writes into.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return if GetLastError() == ERROR_INVALID_PARAMETER {
                gone()
            } else {
                Value::Null
            };
        }
        let mut code = 0u32;
        let known = GetExitCodeProcess(handle, &raw mut code) != 0;
        CloseHandle(handle);
        if !known {
            return Value::Null;
        }
        if code == STILL_ACTIVE as u32 {
            json!({"state": "running", "startTime": null, "ppid": null})
        } else {
            gone()
        }
    }
}

#[cfg(target_os = "linux")]
fn process_info_by_proc(pid: u64) -> Value {
    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return gone(),
        Err(_) => return Value::Null,
    };
    let Some(end) = stat.rfind(')') else {
        return Value::Null;
    };
    let fields: Vec<&str> = stat[end + 1..].split_whitespace().collect();
    if fields.len() < 20 {
        return Value::Null;
    }
    let state = match fields[0] {
        "T" | "t" => "stopped",
        "Z" | "X" | "x" => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": fields[19], "ppid": fields[1].parse::<u64>().ok()})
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
                self.forget(number(args, 0)? as u32);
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
