use super::later::{
    BOOT_BACKLOG_LISTED, BOOT_REGISTRY_SCAN, BOOT_SCAN_AFTER_BACKLOG, CONSUME_NEXT_READ,
    CONSUME_PLAY, CONSUME_READ, CONSUME_READ_ERROR, CONSUME_REMOVE_ERROR, RETRY_PLAY, RETRY_READ,
    Step,
};
use super::{Conductor, JSON, Origin, Timer};
use crate::brain::{self, Stage};
use crate::engine::{Action, Command};
use crate::host::{Change, ChangeKind, Entry, Host, HostError};
use crate::ids::SessionId;
use crate::js;
use crate::reader::{HOOK_CAP, Hook, PachaCommand, parse_hook};
use crate::time::Millis;
use serde_json::Value;
use std::collections::VecDeque;

const EVENT_MAX: usize = 1_048_576;
const BACKLOG_MAX: usize = 400;
const COMMAND_MAX_AGE: Millis = Millis(15_000);
const RETRY_MS: Millis = Millis(150);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Event {
    path: String,
    mtime: Option<Millis>,
}

#[derive(Debug, Default)]
pub(super) struct Chain {
    busy: bool,
    queue: VecDeque<Event>,
    waiting: Option<(Event, String)>,
    backlog: Option<bool>,
}

fn unfinished(hook: Option<&Hook>) -> bool {
    match hook {
        None => true,
        Some(Hook::Event(event)) => event.partial,
        Some(Hook::Command(_)) => false,
    }
}

impl<H: Host> Conductor<H> {
    pub(crate) fn changed(&mut self, stage: &mut Stage, change: Change, now: Millis) {
        if !self.alive {
            return;
        }
        let Some(origin) = self
            .watches
            .iter()
            .find(|(watch, _)| *watch == change.watch)
            .map(|(_, origin)| *origin)
        else {
            return;
        };
        if change.kind == ChangeKind::Gone {
            self.watches.retain(|(watch, _)| *watch != change.watch);
            return;
        }
        match origin {
            Origin::Events => {
                if change.kind == ChangeKind::Written {
                    let path = format!("{}/{}", self.paths.events, change.name);
                    self.enqueue(path, None);
                }
            }
            Origin::Registry => self.on_registry_change(stage, change.name, now),
            Origin::Config => self.on_config_change(stage, &change.name, now),
        }
    }

    fn enqueue(&mut self, path: String, mtime: Option<Millis>) {
        if !path.ends_with(JSON) {
            return;
        }
        let event = Event { path, mtime };
        if self.chain.busy {
            self.chain.queue.push_back(event);
        } else {
            self.chain.busy = true;
            self.later.push(CONSUME_READ, Step::Consume(event));
        }
    }

    pub(super) fn backlog_listed(&mut self, pruned: bool, entries: Vec<Entry>) {
        let mut entries: Vec<Entry> = entries
            .into_iter()
            .filter(|entry| entry.name.ends_with(JSON))
            .collect();
        entries.sort_by_key(|entry| entry.mtime);
        if !self.alive {
            return;
        }
        let excess = entries.len().saturating_sub(BACKLOG_MAX);
        for (index, entry) in entries.into_iter().enumerate() {
            let path = format!("{}/{}", self.paths.events, entry.name);
            if index < excess {
                self.host.remove(&path).ok();
            } else {
                self.enqueue(path, Some(entry.mtime));
            }
        }
        if self.chain.busy {
            self.chain.backlog = Some(pruned);
        } else {
            let hops = BOOT_REGISTRY_SCAN - BOOT_BACKLOG_LISTED;
            self.later.push(hops, Step::RegistryScan { pruned });
        }
    }

    pub(super) fn consume(&mut self, event: Event) {
        if !self.alive {
            self.chain = Chain::default();
            return;
        }
        let hops = CONSUME_PLAY - CONSUME_READ;
        match self.host.read_bounded(&event.path, EVENT_MAX) {
            Ok(text) => self.later.push(hops, Step::Consumed { event, text }),
            Err(error) => self.later.push(hops, Step::ConsumeFailed(error)),
        }
    }

    pub(super) fn consumed(
        &mut self,
        stage: &mut Stage,
        event: Event,
        text: Option<String>,
        now: Millis,
    ) {
        let Some(text) = text.filter(|_| self.alive && self.engine.is_some()) else {
            self.chain_next();
            return;
        };
        let hook = parse_hook(&text);
        if unfinished(hook.as_ref()) && event.mtime.is_none() && js::utf16_len(&text) < HOOK_CAP {
            self.deadlines
                .set(Timer::Retry, now + RETRY_MS, now, &mut stage.serial);
            self.chain.waiting = Some((event, text));
            return;
        }
        self.play(stage, &event, hook, now);
    }

    pub(super) fn retried(&mut self) {
        let Some((event, text)) = self.chain.waiting.take() else {
            return;
        };
        if !self.alive || self.engine.is_none() {
            self.chain_next();
            return;
        }
        let hops = RETRY_PLAY - RETRY_READ;
        match self.host.read_bounded(&event.path, EVENT_MAX) {
            Ok(again) => self.later.push(hops, Step::Reread { event, text, again }),
            Err(error) => self.later.push(hops, Step::ConsumeFailed(error)),
        }
    }

    pub(super) fn reread(
        &mut self,
        stage: &mut Stage,
        event: &Event,
        text: &str,
        again: Option<&str>,
        now: Millis,
    ) {
        if !self.alive || self.engine.is_none() {
            self.chain_next();
            return;
        }
        let hook = parse_hook(again.unwrap_or(text));
        self.play(stage, event, hook, now);
    }

    pub(super) fn consume_failed(&mut self, error: HostError) {
        self.later
            .push(CONSUME_READ_ERROR - CONSUME_PLAY, Step::Failed(error));
        self.chain_next();
    }

    fn play(&mut self, stage: &mut Stage, event: &Event, hook: Option<Hook>, now: Millis) {
        if let Err(error) = self.host.remove(&event.path) {
            self.later
                .push(CONSUME_REMOVE_ERROR - CONSUME_PLAY, Step::Failed(error));
        }
        self.health.last_event_at = Some(now);
        self.health.events = self.health.events.saturating_add(1);
        match hook {
            None => self.health.unreadable = self.health.unreadable.saturating_add(1),
            Some(Hook::Command(command)) if !command.command.is_empty() => {
                if event
                    .mtime
                    .is_none_or(|mtime| now - mtime <= COMMAND_MAX_AGE)
                {
                    self.command(stage, &command, now);
                }
            }
            Some(Hook::Command(_)) => self.pump(stage, now),
            Some(Hook::Event(mut hook)) => {
                let at = event.mtime.map_or(now, |mtime| mtime.min(now));
                if hook.event == "PermissionRequest" {
                    hook.request_id.take_if(|id| self.unattended(id));
                    self.end_if_unattended(&hook.session_id, at);
                }
                self.end_unattended_agents(&hook.session_id, at);
                if let Some(engine) = self.engine.as_mut() {
                    engine.hook_event(&hook, at);
                }
                self.pump(stage, now);
            }
        }
        self.chain_next();
    }

    fn end_if_unattended(&mut self, session_id: &SessionId, at: Millis) {
        let engine = self.engine.as_ref();
        let held = engine.and_then(|engine| engine.held(session_id)).cloned();
        if let Some(held) = held
            && self.unattended(&held)
            && let Some(engine) = self.engine.as_mut()
        {
            engine.end_unattended(session_id, &held, at);
        }
    }

    fn end_unattended_agents(&mut self, session_id: &SessionId, at: Millis) {
        let engine = self.engine.as_ref();
        let held = engine.map_or_else(Vec::new, |engine| engine.held_for_agents(session_id));
        for request_id in held {
            if self.unattended(&request_id)
                && let Some(engine) = self.engine.as_mut()
            {
                engine.end_unattended(session_id, &request_id, at);
            }
        }
    }

    fn chain_next(&mut self) {
        if let Some(next) = self.chain.queue.pop_front() {
            self.later
                .push(CONSUME_NEXT_READ - CONSUME_PLAY, Step::Consume(next));
            return;
        }
        self.chain.busy = false;
        if let Some(pruned) = self.chain.backlog.take() {
            self.later
                .push(BOOT_SCAN_AFTER_BACKLOG, Step::RegistryScan { pruned });
        }
    }

    fn command(&mut self, stage: &mut Stage, command: &PachaCommand, now: Millis) {
        match command.command.as_str() {
            "test" => self.engine_command(Command::Test, now),
            "hello" => self.engine_command(Command::Hello, now),
            "dump" => {
                if let Some(text) = self.health_report(true, now) {
                    Self::write_counted(&mut self.host, &mut self.later, &self.paths.health, &text);
                }
            }
            "seen" => {
                if let Some(engine) = self.engine.as_mut() {
                    engine.action(&Action::SeenAll, now);
                }
            }
            "pet" => {
                stage.pet(now);
                self.action(stage, brain::Action::Pet, now);
            }
            "play" => stage.start_play(),
            "yarn" => self.start_yarn(stage),
            "home" => self.reset_home(stage, now),
            "quiet" | "discreet" => {
                let on = command.argument.as_deref() != Some("off");
                self.set_preference(&command.command, Value::Bool(on), now);
            }
            _ => {}
        }
        self.pump(stage, now);
    }

    fn engine_command(&mut self, command: Command, now: Millis) {
        if let Some(engine) = self.engine.as_mut() {
            engine.command(command, &[], now);
        }
    }
}
