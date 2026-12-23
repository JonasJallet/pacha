use crate::engine::ReplyBody;
use crate::ids::RequestId;
use crate::reader::ProcStat;
use crate::time::Millis;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub mtime: Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WatchId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Written,
    Changed,
    Deleted,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub watch: WatchId,
    pub name: String,
    pub kind: ChangeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Wiring {
    Hooked,
    Outdated,
    Unhooked,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hookup {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub trait Host {
    fn locale(&mut self) -> Option<String>;
    fn default_language(&mut self) -> Option<String>;
    fn log(&mut self, level: Level, text: &str);
    fn kind(&mut self, path: &str) -> Result<Option<Kind>, HostError>;
    fn ensure_folder(&mut self, path: &str) -> Result<(), HostError>;
    fn ensure_private_folder(&mut self, path: &str) -> Result<(), HostError>;
    fn read_bounded(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError>;
    fn read_tail(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError>;
    fn write_text(&mut self, path: &str, text: &str) -> Result<(), HostError>;
    fn remove(&mut self, path: &str) -> Result<(), HostError>;
    fn list(&mut self, path: &str) -> Result<Vec<Entry>, HostError>;
    fn watch(&mut self, folder: &str) -> Result<WatchId, HostError>;
    fn unwatch(&mut self, watch: WatchId);
    fn process_info(&mut self, pid: u64) -> Result<Option<ProcStat>, HostError>;
    fn has_setup(&self) -> bool;
    fn setup_status(&mut self, claude_settings: &str) -> Result<Wiring, HostError>;
    fn hookup(&mut self, claude_settings: &str, config: &str) -> Result<Hookup, HostError>;
    fn reply(
        &mut self,
        runtime: &str,
        request_id: &RequestId,
        body: &ReplyBody,
    ) -> Result<(), HostError>;
    fn utc_offset(&self, at: Millis) -> i32;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paths {
    pub runtime: String,
    pub config: String,
    pub state: String,
    pub events: String,
    pub status: String,
    pub snapshot: String,
    pub health: String,
    pub overflow: String,
    pub marker: String,
    pub stop: String,
    pub prefs: String,
    pub names: String,
    pub user_settings: String,
    pub registry: String,
    pub data: String,
}

impl Paths {
    pub fn new(runtime: &str, config: &str, state: &str, registry: &str, data: &str) -> Paths {
        let under = |folder: &str, name: &str| format!("{folder}/{name}");
        Paths {
            runtime: runtime.to_owned(),
            config: config.to_owned(),
            state: state.to_owned(),
            events: under(runtime, "events"),
            status: under(runtime, "status"),
            snapshot: under(runtime, "state.json"),
            health: under(runtime, "health.json"),
            overflow: under(runtime, "overflow"),
            marker: under(state, "starting"),
            stop: under(config, "stop"),
            prefs: under(config, "prefs.json"),
            names: under(state, "names.json"),
            user_settings: under(config, "settings.json"),
            registry: registry.to_owned(),
            data: data.to_owned(),
        }
    }
}
