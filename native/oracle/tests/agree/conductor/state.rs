use super::moves::{Class, Edit, Move};
use super::texts::Request;
use pacha_core::brain::Action;
use pacha_core::reader::ProcState;
use pacha_core::time::Millis;
use pacha_oracle::desk::paths;
use serde_json::Value;
use std::collections::BTreeMap;

const LANDING_MS: i64 = 250;
const HELD: usize = 6;

#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the state of a case is a set of independent facts read from its observations"
)]
pub(super) struct State {
    pub(super) now: Millis,
    pub(super) alive: bool,
    pub(super) viewing: bool,
    pub(super) events: bool,
    pub(super) registry: bool,
    pub(super) config: bool,
    pub(super) sessions: Vec<String>,
    pub(super) pids: BTreeMap<String, u64>,
    pub(super) bubble: Option<u64>,
    pub(super) shown: Option<String>,
    pub(super) doomed: bool,
    pub(super) language: String,
    pub(super) requests: Vec<Request>,
    pub(super) truncated: Vec<(String, String)>,
    pub(super) serial: u64,
    pub(super) carried: bool,
    pub(super) game: bool,
    pub(super) landing: Millis,
    pub(super) fault: bool,
    pub(super) durable: bool,
    pub(super) fast: bool,
}

pub(super) fn listed<'a>(observation: &'a Value, key: &str) -> &'a [Value] {
    observation
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn count(items: usize) -> u64 {
    u64::try_from(items).unwrap_or(u64::MAX)
}

impl State {
    pub(super) fn new(now: Millis) -> State {
        State {
            now,
            ..State::default()
        }
    }

    pub(super) fn follow(&mut self, mv: &Move, after: &Value) {
        self.now = mv.time_after(self.now);
        match mv {
            Move::Drop(files) => {
                self.serial = self.serial.saturating_add(count(files.len()));
                for file in files {
                    if let Some(request) = &file.request {
                        self.requests.push(request.clone());
                    }
                    if let Some(full) = file
                        .full
                        .as_ref()
                        .filter(|_| file.class == Class::Truncated)
                    {
                        self.truncated.push((file.name.clone(), full.clone()));
                    }
                }
                let excess = self.requests.len().saturating_sub(HELD);
                self.requests.drain(..excess);
            }
            Move::Complete(name, _) => self.truncated.retain(|(other, _)| other != name),
            Move::Fault(rule) => self.fault = rule.is_some(),
            Move::Carry(on) if self.viewing && *on != self.carried => {
                self.carried = *on;
                if !on {
                    self.landing = self.now + Millis(LANDING_MS);
                }
            }
            Move::Start(edits) => {
                self.serial = self.serial.saturating_add(10);
                self.carried = false;
                self.game = false;
                self.landing = Millis(0);
                self.bubble = None;
                for edit in edits {
                    match edit {
                        Edit::Heal => self.fault = false,
                        Edit::Fail(..) => self.fault = true,
                        Edit::Put(..) | Edit::Delete(_) => {}
                    }
                }
            }
            Move::Action(Action::BubbleClosed { .. }) => self.bubble = None,
            Move::Action(Action::MenuOpened) => self.doomed = false,
            Move::Process(pid, Some(info)) => {
                self.doomed = info.state == ProcState::Missing && self.shown_pid() == Some(*pid);
            }
            _ => {}
        }
        self.observe(after);
        if self.bubble.is_none() {
            self.doomed = false;
        }
    }

    pub(super) fn observe(&mut self, after: &Value) {
        let p = paths();
        self.alive = after.pointer("/probe/alive") == Some(&Value::Bool(true));
        for call in listed(after, "views") {
            let argument = call.get(1).unwrap_or(&Value::Null);
            match call.get(0).and_then(Value::as_str) {
                Some("create") => {
                    self.viewing = true;
                    self.prefs(argument.get("prefs").unwrap_or(&Value::Null));
                }
                Some("destroy") => {
                    self.viewing = false;
                    self.carried = false;
                    self.game = false;
                    self.bubble = None;
                }
                Some("applyPrefs") => self.prefs(argument),
                Some("showBubble") => {
                    self.bubble = argument.get("id").and_then(Value::as_u64);
                    self.shown = argument
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                }
                Some("hideBubble") if argument.as_u64() == self.bubble => self.bubble = None,
                _ => {}
            }
        }
        for command in listed(after, "cat") {
            match command.get("type").and_then(Value::as_str) {
                Some("playing") => self.game = true,
                Some("played") => self.game = false,
                _ => {}
            }
        }
        let watched = listed(after, "watched");
        let watching = |folder: &str| watched.iter().any(|other| other == folder);
        self.events = watching(&p.events);
        self.registry = watching(&p.registry);
        self.config = watching(&p.config);
        if let Some(lines) = after.pointer("/board/sessions").and_then(Value::as_array) {
            self.sessions = lines
                .iter()
                .filter_map(|line| line.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect();
            self.pids = lines
                .iter()
                .filter_map(|line| {
                    let id = line.get("id").and_then(Value::as_str)?;
                    Some((id.to_owned(), line.get("pid").and_then(Value::as_u64)?))
                })
                .collect();
        }
        let files = after.get("files").unwrap_or(&Value::Null);
        self.truncated
            .retain(|(name, _)| files.get(format!("{}/{name}", p.events)).is_some());
        let settle = files
            .get(&p.user_settings)
            .and_then(Value::as_str)
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .and_then(|settings| settings.get("settleMs").and_then(Value::as_f64));
        self.fast = settle.is_some_and(|settle| (1.0..20.0).contains(&settle));
    }

    fn prefs(&mut self, prefs: &Value) {
        if let Some(language) = prefs.get("languageShown").and_then(Value::as_str) {
            language.clone_into(&mut self.language);
        }
    }

    pub(super) fn shown_pid(&self) -> Option<u64> {
        self.bubble?;
        self.pids.get(self.shown.as_ref()?).copied()
    }

    pub(super) fn landing(&self) -> bool {
        self.now <= self.landing + Millis(1)
    }
}
