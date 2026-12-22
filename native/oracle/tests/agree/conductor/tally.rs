use super::Rings;
use super::boot::{Boot, Pending};
use super::moves::{Class, Move};
use super::state::{State, listed};
use crate::place::Counts;
use pacha_core::brain::Action;
use pacha_core::director::Gesture;
use pacha_core::js;
use pacha_core::reader::ProcState;
use pacha_oracle::desk::paths;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const TURNS: [&str; 3] = ["headTilt", "earTwitch", "earTwitchL"];

const KNOWN: [&str; 10] = [
    "test", "hello", "dump", "seen", "pet", "play", "yarn", "home", "quiet", "discreet",
];

pub(super) const PATHS: [&str; 103] = [
    "start: booted",
    "start: first run with hello",
    "start: no hello",
    "start: safe mode",
    "start: safe mode unhooked",
    "start: stop file present",
    "start: unreadable data",
    "start: host fault",
    "start: overflow",
    "start: registry absent",
    "start: pending event",
    "start: pending command played",
    "start: pending command stale",
    "start: pending unreadable",
    "start: title read",
    "start: state restored",
    "start: names pruned",
    "start: names newer version",
    "start: fractional seenAt reread",
    "start: wiring outdated",
    "start: hookup asked",
    "running: event read",
    "running: reread complete",
    "running: still partial",
    "running: unreadable",
    "running: ignored change",
    "running: record read",
    "running: record removed",
    "running: status read",
    "running: status with engine",
    "running: session forgotten",
    "running: process checked",
    "running: process gone",
    "running: process gone during a bubble",
    "running: reply written",
    "running: settings reloaded",
    "running: personal language reloaded",
    "running: other config file ignored",
    "running: stop file dropped",
    "running: watched folder gone",
    "running: five errors",
    "running: twenty-five errors",
    "running: runaway",
    "running: state saved",
    "running: names touched after an hour",
    "running: marker removed",
    "running: alarms paired",
    "running: title unreadable",
    "action: quiet",
    "action: discreet",
    "action: sound",
    "action: language accepted",
    "action: language refused",
    "action: coat accepted",
    "action: coat refused",
    "action: pattern accepted",
    "action: pattern refused",
    "action: volume accepted",
    "action: volume refused",
    "action: close accepted",
    "action: close refused",
    "action: home kept",
    "action: home refused",
    "action: reset home",
    "action: nickname kept",
    "action: nickname removed",
    "action: nickname refused",
    "action: seen",
    "action: seen all",
    "action: decide allow",
    "action: decide deny",
    "action: decide unknown",
    "action: answer",
    "action: bubble closed",
    "action: bubble closed with an id",
    "action: bubble hover",
    "action: pet",
    "action: play",
    "action: yarn started",
    "action: yarn refused",
    "action: menu opened",
    "action: hookup done",
    "action: hookup failed",
    "action: hookup later",
    "command: test",
    "command: hello",
    "command: dump",
    "command: seen",
    "command: pet",
    "command: play",
    "command: yarn",
    "command: home",
    "command: quiet",
    "command: discreet",
    "command: empty",
    "command: unknown",
    "director: cat commands",
    "director: pointer",
    "director: laser",
    "director: yarn game",
    "director: carry",
    "director: hover",
    "director: pet",
];

const CONTEXT: [&str; 18] = [
    "case: starts",
    "case: restarts",
    "case: durable fault",
    "case: stopped by itself",
    "move: drop",
    "move: burst",
    "move: complete",
    "move: record",
    "move: status",
    "move: config",
    "move: process",
    "move: fault",
    "move: wiring or hookup",
    "move: action",
    "move: director",
    "move: time",
    "move: gone",
    "move: ignored",
];

fn fresh_logs<'a>(before: &Value, after: &'a Value) -> Vec<&'a str> {
    let seen = listed(before, "logs").len();
    listed(after, "logs")
        .iter()
        .skip(seen)
        .filter_map(|line| line.get(1).and_then(Value::as_str))
        .collect()
}

fn called<'a>(after: &'a Value, name: &str) -> Option<&'a Value> {
    listed(after, "views")
        .iter()
        .rev()
        .find(|call| call.get(0).and_then(Value::as_str) == Some(name))
        .map(|call| call.get(1).unwrap_or(&Value::Null))
}

fn file<'a>(observation: &'a Value, path: &str) -> Option<&'a str> {
    observation
        .get("files")
        .and_then(|files| files.get(path))
        .and_then(Value::as_str)
}

fn lines(observation: &Value) -> BTreeMap<String, &Value> {
    observation
        .pointer("/board/sessions")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|line| Some((line.get("id")?.as_str()?.to_owned(), line)))
        .collect()
}

fn number(observation: &Value, pointer: &str) -> u64 {
    observation
        .pointer(pointer)
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

fn kind(command: &Value) -> Option<&str> {
    command.get("type").and_then(Value::as_str)
}

fn command_path(command: &str) -> String {
    if command.is_empty() {
        "command: empty".to_owned()
    } else if KNOWN.contains(&command) {
        format!("command: {command}")
    } else {
        "command: unknown".to_owned()
    }
}

#[derive(Default)]
pub(super) struct Tally {
    counts: Counts,
    events: BTreeMap<String, Class>,
    completed: BTreeSet<String>,
    records: BTreeMap<String, bool>,
    config: BTreeSet<&'static str>,
    doomed: BTreeSet<u64>,
}

impl Tally {
    pub(super) fn add(&mut self, name: &str) {
        self.counts.add(name);
    }

    pub(super) fn counts(self) -> Counts {
        self.counts
    }

    pub(super) fn started(&mut self, boot: &Boot, before: &Value, after: &Value) {
        let logs = fresh_logs(before, after);
        let logged = |text: &str| logs.iter().any(|line| line.contains(text));
        if logged("[pacha] stopped: the file") {
            self.add("start: stop file present");
        }
        if logged("cannot start: unreadable cat data files") {
            self.add("start: unreadable data");
        } else if logged("cannot start:") {
            self.add("start: host fault");
        }
        if after.pointer("/probe/alive") != Some(&Value::Bool(true)) {
            return;
        }
        self.add("start: booted");
        let safe = after.pointer("/probe/safe") == Some(&Value::Bool(true));
        let prefs = called(after, "applyPrefs");
        let flag = |key: &str| {
            prefs
                .and_then(|prefs| prefs.get(key))
                .and_then(Value::as_bool)
        };
        if safe {
            self.add("start: safe mode");
            if flag("hooked") == Some(false) {
                self.add("start: safe mode unhooked");
            }
        } else {
            if flag("outdated") == Some(true) {
                self.add("start: wiring outdated");
            }
            if flag("hooked") == Some(false) && !boot.asked {
                self.add("start: hookup asked");
            }
        }
        self.add(if boot.first && !safe {
            "start: first run with hello"
        } else {
            "start: no hello"
        });
        if after.pointer("/probe/health/overflow") == Some(&Value::Bool(true)) {
            self.add("start: overflow");
        }
        if after.pointer("/probe/health/registryFound") == Some(&Value::Bool(false)) {
            self.add("start: registry absent");
        }
        let unreadable = number(after, "/probe/health/unreadable");
        let mut read = 0;
        for (path, kind) in &boot.pending {
            if file(after, path).is_some() {
                continue;
            }
            match kind {
                Pending::Event => read += 1,
                Pending::Played(command) => {
                    self.add("start: pending command played");
                    self.add(&command_path(command));
                }
                Pending::Stale => self.add("start: pending command stale"),
                Pending::Empty => self.add("command: empty"),
            }
        }
        for _ in unreadable..read {
            self.add("start: pending event");
        }
        for _ in 0..unreadable {
            self.add("start: pending unreadable");
        }
        let board = lines(after);
        let titled = board.values().any(|line| {
            line.get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| name.starts_with("Title "))
        });
        if titled {
            self.add("start: title read");
        }
        if boot.restored.iter().any(|id| board.contains_key(id)) {
            self.add("start: state restored");
        }
        for (seen, name) in [
            (boot.names.pruned, "start: names pruned"),
            (boot.names.newer, "start: names newer version"),
            (boot.names.fractional, "start: fractional seenAt reread"),
        ] {
            if seen {
                self.add(name);
            }
        }
    }

    pub(super) fn note(
        &mut self,
        mv: &Move,
        state: &State,
        before: &Value,
        after: &Value,
        rings: Rings,
        moved: &[Value],
    ) {
        self.moved(mv, state);
        let restarted = matches!(mv, Move::Start(_) | Move::Stop);
        self.consumed(after, restarted);
        if restarted {
            self.records.clear();
            self.config.clear();
        } else {
            self.running(mv, state, before, after);
        }
        for _ in 0..rings.paired {
            self.add("running: alarms paired");
        }
        for _ in 0..rings.status_with_engine {
            self.add("running: status with engine");
        }
        let logs = fresh_logs(before, after);
        for (text, name) in [
            (
                "stop requested by the stop file",
                "running: stop file dropped",
            ),
            ("too many errors", "running: twenty-five errors"),
            ("deadlines too close together", "running: runaway"),
            ("unreadable session title", "running: title unreadable"),
        ] {
            if logs.iter().any(|line| line.contains(text)) {
                self.add(name);
            }
        }
        if !listed(after, "cat").is_empty() {
            self.add("director: cat commands");
        }
        if let Move::Action(action) = mv
            && state.alive
        {
            self.action(action, before, after, &logs);
        }
        self.director(mv, state, after, moved);
    }

    fn moved(&mut self, mv: &Move, state: &State) {
        let kind = match mv {
            Move::Drop(files) => {
                for file in files.iter().filter(|file| file.class != Class::Left) {
                    let path = format!("{}/{}", paths().events, file.name);
                    self.events.insert(path, file.class.clone());
                }
                if files.len() > 20 {
                    "move: burst"
                } else {
                    "move: drop"
                }
            }
            Move::Complete(name, _) => {
                self.completed.insert(format!("{}/{name}", paths().events));
                "move: complete"
            }
            Move::Record(name, text) => {
                if state.alive && state.registry {
                    self.records.insert(name.clone(), text.is_some());
                }
                "move: record"
            }
            Move::Config(name, _) => {
                self.config_changed(name, state);
                "move: config"
            }
            Move::Process(pid, info) => {
                let doomed = info.as_ref().is_some_and(|info| {
                    info.state == ProcState::Missing || !info.start_time.is_empty()
                });
                if doomed {
                    self.doomed.insert(*pid);
                } else {
                    self.doomed.remove(pid);
                }
                "move: process"
            }
            Move::Ignored(..) => {
                if state.alive && state.events {
                    self.add("running: ignored change");
                }
                "move: ignored"
            }
            Move::Status(..) => "move: status",
            Move::Fault(_) => "move: fault",
            Move::Wiring(_) | Move::Hookup(_) => "move: wiring or hookup",
            Move::Action(_) => "move: action",
            Move::Gesture(_)
            | Move::Pointer(_)
            | Move::Play(_)
            | Move::Yarn(_)
            | Move::Carry(_) => "move: director",
            Move::Advance(_) | Move::Sleep(_) => "move: time",
            Move::Gone(_) => "move: gone",
            Move::Stop | Move::Start(_) => return,
        };
        self.add(kind);
    }

    fn config_changed(&mut self, name: &str, state: &State) {
        if !(state.alive && state.config) {
            return;
        }
        if name == "settings.json" {
            self.config.insert("settings");
        } else if name == format!("language-{}.json", state.language) {
            self.config.insert("language");
        } else if name != "stop" && !name.starts_with("language-") {
            self.add("running: other config file ignored");
        }
    }

    fn consumed(&mut self, after: &Value, restarted: bool) {
        let gone: Vec<String> = self
            .events
            .keys()
            .filter(|path| file(after, path).is_none())
            .cloned()
            .collect();
        for path in gone {
            let Some(class) = self.events.remove(&path) else {
                continue;
            };
            let completed = self.completed.remove(&path);
            if restarted {
                continue;
            }
            let name = match class {
                Class::Hook => "running: event read".to_owned(),
                Class::Truncated if completed => "running: reread complete".to_owned(),
                Class::Truncated | Class::Partial => "running: still partial".to_owned(),
                Class::Unreadable => "running: unreadable".to_owned(),
                Class::Command(command) => command_path(&command),
                Class::Left => continue,
            };
            self.add(&name);
        }
    }

    fn running(&mut self, mv: &Move, state: &State, before: &Value, after: &Value) {
        let p = paths();
        if number(after, "/probe/health/registry") > number(before, "/probe/health/registry") {
            for present in std::mem::take(&mut self.records).into_values() {
                self.add(if present {
                    "running: record read"
                } else {
                    "running: record removed"
                });
            }
        }
        if called(after, "applySettings").is_some() {
            for kind in std::mem::take(&mut self.config) {
                self.add(if kind == "settings" {
                    "running: settings reloaded"
                } else {
                    "running: personal language reloaded"
                });
            }
        }
        let gone = self.lines(mv, state, before, after);
        if mv.timed() {
            let names = file(before, &p.names) != file(after, &p.names);
            if names && gone == 0 {
                self.add("running: names touched after an hour");
            }
        }
        if file(before, &p.snapshot) != file(after, &p.snapshot) {
            self.add("running: state saved");
        }
        if file(before, &p.marker).is_some() && file(after, &p.marker).is_none() {
            self.add("running: marker removed");
        }
        let errors = (
            number(before, "/probe/errors"),
            number(after, "/probe/errors"),
        );
        if state.alive && errors.0 < 5 && errors.1 >= 5 {
            self.add("running: five errors");
        }
        if matches!(mv, Move::Gone(_))
            && number(after, "/probe/watches") < number(before, "/probe/watches")
        {
            self.add("running: watched folder gone");
        }
        let replies = format!("{}/requests/", p.runtime);
        let written = after
            .get("files")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(path, text)| {
                path.starts_with(&replies) && file(before, path) != text.as_str()
            })
            .count();
        for _ in 0..written {
            self.add("running: reply written");
        }
    }

    fn lines(&mut self, mv: &Move, state: &State, before: &Value, after: &Value) -> usize {
        let p = paths();
        let checked = matches!(
            mv,
            Move::Action(Action::MenuOpened | Action::Language { .. })
        );
        let (old, new) = (lines(before), lines(after));
        let mut gone = 0;
        for (id, line) in &old {
            let Some(now) = new.get(id) else {
                gone += 1;
                self.add("running: session forgotten");
                let pid = line.get("pid").and_then(Value::as_u64);
                let recorded =
                    |pid: u64| file(after, &format!("{}/{pid}.json", p.registry)).is_some();
                if checked && pid.is_some_and(|pid| self.doomed.contains(&pid) && recorded(pid)) {
                    self.add("running: process gone");
                    if state.bubble.is_some() && called(after, "hideBubble").is_some() {
                        self.add("running: process gone during a bubble");
                    }
                }
                continue;
            };
            if line.get("suspended") != now.get("suspended") {
                self.add("running: process checked");
            }
            let status = format!("{}/{id}.json", p.status);
            if line.get("contextPct") != now.get("contextPct") && file(after, &status).is_some() {
                self.add("running: status read");
            }
        }
        gone
    }

    fn action(&mut self, action: &Action, before: &Value, after: &Value, logs: &[&str]) {
        let p = paths();
        let applied = called(after, "applyPrefs").is_some();
        let verdict = |kind: &str| {
            format!(
                "action: {kind} {}",
                if applied { "accepted" } else { "refused" }
            )
        };
        let name = match action {
            Action::Quiet { .. } => "action: quiet".to_owned(),
            Action::Discreet { .. } => "action: discreet".to_owned(),
            Action::Sound { .. } => "action: sound".to_owned(),
            Action::Language { .. } => verdict("language"),
            Action::Coat { .. } => verdict("coat"),
            Action::Pattern { .. } => verdict("pattern"),
            Action::Volume { .. } => verdict("volume"),
            Action::CloseMs { .. } => verdict("close"),
            Action::Home { .. } => {
                let kept = file(before, &p.prefs) != file(after, &p.prefs);
                (if kept {
                    "action: home kept"
                } else {
                    "action: home refused"
                })
                .to_owned()
            }
            Action::ResetHome if called(after, "resetHome").is_some() => {
                "action: reset home".to_owned()
            }
            Action::Rename { name, .. } => {
                let changed = file(before, &p.names) != file(after, &p.names);
                (match (changed, js::trim(name).is_empty()) {
                    (false, _) => "action: nickname refused",
                    (true, true) => "action: nickname removed",
                    (true, false) => "action: nickname kept",
                })
                .to_owned()
            }
            Action::Seen { .. } => "action: seen".to_owned(),
            Action::SeenAll => "action: seen all".to_owned(),
            Action::Decide { value, .. } => match value.as_str() {
                "allow" => "action: decide allow".to_owned(),
                "deny" => "action: decide deny".to_owned(),
                _ => "action: decide unknown".to_owned(),
            },
            Action::Answer { .. } => "action: answer".to_owned(),
            Action::BubbleClosed { id } => {
                if id.is_some() {
                    self.add("action: bubble closed with an id");
                }
                "action: bubble closed".to_owned()
            }
            Action::BubbleHover { .. } => "action: bubble hover".to_owned(),
            Action::Pet => "action: pet".to_owned(),
            Action::Play if called(after, "startPlay").is_some() => "action: play".to_owned(),
            Action::Yarn if called(after, "startYarn").is_some() => {
                "action: yarn started".to_owned()
            }
            Action::Yarn if logs.iter().any(|line| line.contains("yarn refused")) => {
                "action: yarn refused".to_owned()
            }
            Action::MenuOpened => "action: menu opened".to_owned(),
            Action::Hookup if listed(after, "hookups").len() > listed(before, "hookups").len() => {
                (if applied {
                    "action: hookup done"
                } else {
                    "action: hookup failed"
                })
                .to_owned()
            }
            Action::HookupLater => "action: hookup later".to_owned(),
            _ => return,
        };
        self.add(&name);
    }

    fn director(&mut self, mv: &Move, state: &State, after: &Value, moved: &[Value]) {
        let cat = listed(after, "cat");
        let played = |command: &Value| {
            kind(command) == Some("play")
                && command
                    .get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|name| TURNS.contains(&name))
        };
        for (game, name) in [
            ("playing", "director: laser"),
            ("yarnPlaying", "director: yarn game"),
        ] {
            if cat.iter().any(|command| kind(command) == Some(game)) {
                self.add(name);
            }
        }
        let acted = !moved.is_empty();
        let name = match mv {
            Move::Pointer(_) if state.game && acted => "director: pointer",
            Move::Carry(true) if state.viewing && !state.carried => "director: carry",
            Move::Gesture(Gesture::Hover) if moved.iter().any(played) => "director: hover",
            Move::Gesture(Gesture::Pet) if acted => "director: pet",
            _ => return,
        };
        self.add(name);
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the counts of the run are read in its output"
)]
pub(super) fn report(name: &str, counts: &Counts) {
    for path in PATHS.iter().chain(&CONTEXT) {
        eprintln!("{name}: {path}: {}", counts.count(path));
    }
}
