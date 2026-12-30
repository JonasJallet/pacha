use crate::basics;
use crate::engine::ReplyBody;
use crate::host::{
    Change, ChangeKind, Entry, Hookup, Host, HostError, Kind, Level, WatchId, Wiring,
};
use crate::ids::RequestId;
use crate::reader::{ProcStat, ProcState};
use crate::time::Millis;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub const T0: Millis = Millis(1_800_000_000_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Kind,
    EnsureFolder,
    ReadBounded,
    ReadTail,
    WriteText,
    Remove,
    List,
    Watch,
    ProcessInfo,
    Reply,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Operation::Kind => "kind",
            Operation::EnsureFolder => "ensureFolder",
            Operation::ReadBounded => "readBounded",
            Operation::ReadTail => "readTail",
            Operation::WriteText => "writeText",
            Operation::Remove => "remove",
            Operation::List => "list",
            Operation::Watch => "watch",
            Operation::ProcessInfo => "processInfo",
            Operation::Reply => "reply",
        }
    }
}

#[derive(Debug, Clone)]
struct Stored {
    text: String,
    mtime: Millis,
    order: u64,
}

#[derive(Debug, Clone)]
pub struct Memory {
    time: Millis,
    files: BTreeMap<String, Stored>,
    folders: BTreeMap<String, u64>,
    private: BTreeSet<String>,
    order: u64,
    rules: Vec<(Operation, String)>,
    watches: Vec<(WatchId, String)>,
    last_watch: u64,
    changes: Vec<Change>,
    processes: BTreeMap<u64, Option<ProcStat>>,
    wiring: Option<Result<Wiring, HostError>>,
    hookup_answer: Result<Hookup, HostError>,
    hookups: Vec<(String, String)>,
    setup_checks: Vec<String>,
    locale: Option<String>,
    default_language: Option<String>,
    offset: fn(Millis) -> i32,
    logs: Vec<(Level, String)>,
    reads: u64,
}

fn parent_of(path: &str) -> Cow<'_, str> {
    match path
        .rfind('/')
        .filter(|&end| end > 0)
        .and_then(|end| path.get(..end))
    {
        Some(parent) => Cow::Borrowed(parent),
        None => Cow::Owned(basics::slice_units(path, 1)),
    }
}

fn tail_units(text: &str, units: usize) -> String {
    let kept = basics::tail(text, units);
    let split = basics::utf16_len(kept) < units
        && text
            .strip_suffix(kept)
            .and_then(|rest| rest.chars().next_back())
            .is_some_and(|before| before.len_utf16() == 2);
    if split {
        format!("\u{fffd}{kept}")
    } else {
        kept.to_owned()
    }
}

fn name_in(folder: &str, path: &str) -> String {
    let skipped = basics::utf16_len(folder).saturating_add(1);
    tail_units(path, basics::utf16_len(path).saturating_sub(skipped))
}

fn in_order(mut entries: Vec<(u64, Entry)>) -> impl Iterator<Item = Entry> {
    entries.sort_by_key(|(order, _)| *order);
    entries.into_iter().map(|(_, entry)| entry)
}

fn running() -> ProcStat {
    ProcStat {
        state: ProcState::Running,
        start_time: String::new(),
        ppid: Some(1.0),
    }
}

impl Memory {
    pub fn new(now: Millis) -> Memory {
        Memory {
            time: now,
            files: BTreeMap::new(),
            folders: BTreeMap::from([(String::from("/"), 0)]),
            private: BTreeSet::new(),
            order: 0,
            rules: Vec::new(),
            watches: Vec::new(),
            last_watch: 0,
            changes: Vec::new(),
            processes: BTreeMap::new(),
            wiring: None,
            hookup_answer: Ok(Hookup {
                ok: true,
                message: String::from("hooked up"),
            }),
            hookups: Vec::new(),
            setup_checks: Vec::new(),
            locale: Some(String::from("fr_FR.UTF-8")),
            default_language: Some(String::from("fr")),
            offset: |_| 0,
            logs: Vec::new(),
            reads: 0,
        }
    }

    pub fn set_time(&mut self, now: Millis) {
        self.time = now;
    }

    pub fn time(&self) -> Millis {
        self.time
    }

    pub fn put(&mut self, path: &str, text: &str) {
        self.put_at(path, text, self.time);
    }

    pub fn put_at(&mut self, path: &str, text: &str, mtime: Millis) {
        self.mkdir(&parent_of(path));
        self.store(path, text, mtime);
    }

    pub fn mkdir(&mut self, path: &str) {
        let mut folder = path.to_owned();
        while !self.folders.contains_key(&folder) {
            let parent = parent_of(&folder).into_owned();
            let order = self.next_order();
            self.folders.insert(folder, order);
            folder = parent;
        }
    }

    pub fn rmdir(&mut self, path: &str) {
        self.folders.remove(path);
        let below = format!("{path}/");
        self.files.retain(|file, _| !file.starts_with(&below));
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(|file| file.text.as_str())
    }

    pub fn json(&self, path: &str) -> Option<Value> {
        self.text(path).and_then(basics::parse)
    }

    pub fn has(&self, path: &str) -> bool {
        self.files.contains_key(path) || self.folders.contains_key(path)
    }

    pub fn is_private(&self, path: &str) -> bool {
        self.private.contains(path)
    }

    pub fn files(&self) -> Vec<(String, String)> {
        self.files
            .iter()
            .map(|(path, file)| (path.clone(), file.text.clone()))
            .collect()
    }

    pub fn drop_file(&mut self, folder: &str, name: &str, text: &str) {
        self.put(&format!("{folder}/{name}"), text);
        self.emit(folder, name, ChangeKind::Written);
    }

    pub fn emit(&mut self, folder: &str, name: &str, kind: ChangeKind) {
        let reached: Vec<WatchId> = self
            .watches
            .iter()
            .filter(|(_, watched)| watched == folder)
            .map(|(watch, _)| *watch)
            .collect();
        if kind == ChangeKind::Gone {
            self.watches.retain(|(_, watched)| watched != folder);
        }
        self.changes.extend(reached.into_iter().map(|watch| Change {
            watch,
            name: name.to_owned(),
            kind,
        }));
    }

    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    pub fn fail(&mut self, operation: Operation, prefix: &str) {
        self.rules.push((operation, prefix.to_owned()));
    }

    pub fn heal(&mut self) {
        self.rules.clear();
    }

    pub fn set_process(&mut self, pid: u64, info: Option<ProcStat>) {
        self.processes.insert(pid, info);
    }

    pub fn set_wiring(&mut self, wiring: Result<Wiring, HostError>) {
        self.wiring = Some(wiring);
    }

    pub fn set_hookup(&mut self, hookup: Result<Hookup, HostError>) {
        self.hookup_answer = hookup;
    }

    pub fn hookups(&self) -> &[(String, String)] {
        &self.hookups
    }

    pub fn setup_checks(&self) -> &[String] {
        &self.setup_checks
    }

    pub fn set_locale(&mut self, locale: Option<String>) {
        self.locale = locale;
    }

    pub fn set_default_language(&mut self, language: Option<String>) {
        self.default_language = language;
    }

    pub fn set_utc_offset(&mut self, offset: fn(Millis) -> i32) {
        self.offset = offset;
    }

    pub fn write_reply(
        &mut self,
        runtime: &str,
        id: &RequestId,
        body: &Value,
    ) -> Result<(), HostError> {
        let folder = format!("{runtime}/requests");
        let path = format!("{folder}/{id}.json");
        self.access(Operation::Reply, &path)?;
        self.mkdir(&folder);
        self.store(&path, &basics::stringify(body), self.time);
        Ok(())
    }

    pub fn logs(&self) -> &[(Level, String)] {
        &self.logs
    }

    pub fn failures(&self) -> Vec<&str> {
        self.logs
            .iter()
            .filter(|(level, _)| *level == Level::Error)
            .map(|(_, text)| text.as_str())
            .collect()
    }

    pub fn reads(&self) -> u64 {
        self.reads
    }

    pub fn watched(&self) -> Vec<&str> {
        self.watches
            .iter()
            .map(|(_, folder)| folder.as_str())
            .collect()
    }

    fn next_order(&mut self) -> u64 {
        self.order = self.order.saturating_add(1);
        self.order
    }

    fn store(&mut self, path: &str, text: &str, mtime: Millis) {
        if let Some(file) = self.files.get_mut(path) {
            text.clone_into(&mut file.text);
            file.mtime = mtime;
        } else {
            let order = self.next_order();
            self.files.insert(
                path.to_owned(),
                Stored {
                    text: text.to_owned(),
                    mtime,
                    order,
                },
            );
        }
    }

    fn access(&self, operation: Operation, path: &str) -> Result<(), HostError> {
        let hit = self
            .rules
            .iter()
            .any(|(rule, prefix)| *rule == operation && path.starts_with(prefix.as_str()));
        if hit {
            let name = operation.name();
            return Err(HostError(format!("simulated failure: {name} {path}")));
        }
        Ok(())
    }
}

impl Host for Memory {
    fn locale(&mut self) -> Option<String> {
        self.locale.clone()
    }

    fn default_language(&mut self) -> Option<String> {
        self.default_language.clone()
    }

    fn log(&mut self, level: Level, text: &str) {
        self.logs.push((level, text.to_owned()));
    }

    fn kind(&mut self, path: &str) -> Result<Option<Kind>, HostError> {
        self.access(Operation::Kind, path)?;
        if self.folders.contains_key(path) {
            return Ok(Some(Kind::Folder));
        }
        Ok(self.files.contains_key(path).then_some(Kind::File))
    }

    fn ensure_folder(&mut self, path: &str) -> Result<(), HostError> {
        self.access(Operation::EnsureFolder, path)?;
        self.mkdir(path);
        Ok(())
    }

    fn ensure_private_folder(&mut self, path: &str) -> Result<(), HostError> {
        self.access(Operation::EnsureFolder, path)?;
        self.mkdir(path);
        self.private.insert(path.to_owned());
        Ok(())
    }

    fn read_bounded(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError> {
        self.access(Operation::ReadBounded, path)?;
        self.reads = self.reads.saturating_add(1);
        Ok(self
            .files
            .get(path)
            .map(|file| basics::slice_units(&file.text, max)))
    }

    fn read_tail(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError> {
        self.access(Operation::ReadTail, path)?;
        Ok(self.files.get(path).map(|file| {
            if max == 0 {
                file.text.clone()
            } else {
                tail_units(&file.text, max)
            }
        }))
    }

    fn write_text(&mut self, path: &str, text: &str) -> Result<(), HostError> {
        self.access(Operation::WriteText, path)?;
        if !self.folders.contains_key(parent_of(path).as_ref()) {
            return Err(HostError(format!("missing folder for {path}")));
        }
        self.store(path, text, self.time);
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<(), HostError> {
        self.access(Operation::Remove, path)?;
        self.files.remove(path);
        Ok(())
    }

    fn list(&mut self, path: &str) -> Result<Vec<Entry>, HostError> {
        self.access(Operation::List, path)?;
        let files = self
            .files
            .iter()
            .filter(|(file, _)| parent_of(file) == path)
            .map(|(file, stored)| {
                let name = name_in(path, file);
                (
                    stored.order,
                    Entry {
                        name,
                        mtime: stored.mtime,
                    },
                )
            })
            .collect();
        let folders = self
            .folders
            .iter()
            .filter(|(folder, _)| folder.as_str() != path && parent_of(folder) == path)
            .map(|(folder, order)| {
                let name = name_in(path, folder);
                (*order, Entry { name, mtime: T0 })
            })
            .collect();
        Ok(in_order(files).chain(in_order(folders)).collect())
    }

    fn watch(&mut self, folder: &str) -> Result<WatchId, HostError> {
        self.access(Operation::Watch, folder)?;
        self.last_watch = self.last_watch.saturating_add(1);
        let watch = WatchId(self.last_watch);
        self.watches.push((watch, folder.to_owned()));
        Ok(watch)
    }

    fn unwatch(&mut self, watch: WatchId) {
        self.watches.retain(|(other, _)| *other != watch);
    }

    fn process_info(&mut self, pid: u64) -> Result<Option<ProcStat>, HostError> {
        self.access(Operation::ProcessInfo, &pid.to_string())?;
        Ok(self
            .processes
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| Some(running())))
    }

    fn has_setup(&self) -> bool {
        self.wiring.is_some()
    }

    fn setup_status(&mut self, claude_settings: &str) -> Result<Wiring, HostError> {
        self.setup_checks.push(claude_settings.to_owned());
        self.wiring.clone().unwrap_or(Ok(Wiring::Absent))
    }

    fn hookup(&mut self, claude_settings: &str, config: &str) -> Result<Hookup, HostError> {
        self.hookups
            .push((claude_settings.to_owned(), config.to_owned()));
        self.hookup_answer.clone()
    }

    fn reply(
        &mut self,
        runtime: &str,
        request_id: &RequestId,
        body: &ReplyBody,
    ) -> Result<(), HostError> {
        let body = serde_json::to_value(body).map_err(|error| HostError(error.to_string()))?;
        self.write_reply(runtime, request_id, &body)
    }

    fn utc_offset(&self, at: Millis) -> i32 {
        (self.offset)(at)
    }
}
