mod config;
mod deadlines;
mod events;
mod health;
mod hookup;
mod later;
mod leftovers;
mod names;
mod prefs;
mod registry;

pub use config::system_language;
pub use deadlines::{Deadlines, Serial, Spin, Timer};
pub use health::Health;
pub use prefs::{
    CLOSE_DELAYS, DEFAULT_CLOSE_MS, DEFAULT_SOUND, DEFAULT_VOLUME, Home, VIEW_LANGUAGE, ViewPrefs,
    close_delay,
};

use crate::brain::{Board, Creation, Probe, Stage, WindowSettings};
use crate::engine::{Command, Effect, Engine, EnvironmentChange, ReplyBody};
use crate::host::{Host, HostError, Kind, Level, Paths, WatchId};
use crate::ids::{RequestId, SessionId};
use crate::js;
use crate::languages;
use crate::reader::ProcState;
use crate::settings::{Phrases, Settings, merge_settings};
use crate::time::Millis;
use config::{FALLBACK_LANGUAGE, Start, Words, load_language, read_start};
use events::Chain;
use later::{
    BOOT_BACKLOG_LISTED, BOOT_END, BOOT_FATAL_AWAITED, BOOT_FATAL_SYNC, BOOT_REGISTRY_DONE,
    CHECK_PROCESS_CALL, Later, MarkerOperation, MarkerQueue, REPLY_CALL, REPLY_ERROR, RETRY_READ,
    Step, UNAWAITED_ERROR,
};
use leftovers::asker;
use names::{NAMES_TOUCH_MS, Named, kept_names, names_pruned};
use prefs::{bubble_close, valid_home};
use serde::Serialize;
use serde_json::{Map, Value};

const MARKER_MS: Millis = Millis(10_000);
const SAVE_MS: Millis = Millis(2000);
const STATUS_DELAY: Millis = Millis(1200);
pub(super) const JSON: &str = ".json";
const ERRORS_SICK: u64 = 5;
const ERRORS_STOP: u64 = 25;
const ERRORS_LOGGED: u64 = 10;
const ERROR_MAX: usize = 300;
const UNREADABLE: &str = "unreadable cat data files";
const RUNAWAY: &str = "deadlines too close together: engine slowed down";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Events,
    Registry,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Heard,
    Unheard,
    Unwritten,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag records a separate fact about the conductor"
)]
pub(crate) struct Conductor<H: Host> {
    host: H,
    paths: Paths,
    version: String,
    names: Vec<(SessionId, Named)>,
    names_touched_at: Millis,
    alive: bool,
    started: bool,
    booted: bool,
    released: bool,
    viewing: bool,
    engine: Option<Engine>,
    deadlines: Deadlines,
    spin: Spin,
    defaults: Map<String, Value>,
    settings: Option<Map<String, Value>>,
    words: Option<Words>,
    watches: Vec<(WatchId, Origin)>,
    errors: u64,
    last_error: Option<String>,
    safe: bool,
    first_run: bool,
    replaying: bool,
    manual_quiet: bool,
    health: Health,
    hooked: Option<bool>,
    hooking: bool,
    outdated: bool,
    prefs: Map<String, Value>,
    system_language: String,
    default_language: String,
    later: Later,
    marker: MarkerQueue,
    chain: Chain,
    registry_pending: Vec<String>,
}

fn json_text<T: Serialize>(value: &T) -> Option<String> {
    serde_json::to_value(value)
        .ok()
        .map(|value| js::stringify(&value))
}

fn session_ids(engine: &Engine, now: Millis) -> Vec<SessionId> {
    engine
        .view(now)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect()
}

fn exchange(paths: &Paths) -> [String; 4] {
    let runtime = &paths.runtime;
    [
        runtime.clone(),
        paths.events.clone(),
        format!("{runtime}/requests"),
        paths.status.clone(),
    ]
}

fn unreadable() -> HostError {
    HostError(UNREADABLE.to_owned())
}

impl<H: Host> Conductor<H> {
    pub(crate) fn new(host: H, paths: Paths, version: &str) -> Conductor<H> {
        Conductor {
            host,
            paths,
            version: version.to_owned(),
            names: Vec::new(),
            names_touched_at: Millis(0),
            alive: false,
            started: false,
            booted: false,
            released: true,
            viewing: false,
            engine: None,
            deadlines: Deadlines::default(),
            spin: Spin::default(),
            defaults: Map::new(),
            settings: None,
            words: None,
            watches: Vec::new(),
            errors: 0,
            last_error: None,
            safe: false,
            first_run: false,
            replaying: false,
            manual_quiet: false,
            health: Health::new(Millis(0)),
            hooked: None,
            hooking: false,
            outdated: false,
            prefs: Map::new(),
            system_language: FALLBACK_LANGUAGE.to_owned(),
            default_language: VIEW_LANGUAGE.to_owned(),
            later: Later::default(),
            marker: MarkerQueue::default(),
            chain: Chain::default(),
            registry_pending: Vec::new(),
        }
    }

    pub(crate) fn host(&self) -> &H {
        &self.host
    }

    pub(crate) fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub(crate) fn settings(&self) -> Option<&Map<String, Value>> {
        self.settings.as_ref()
    }

    pub(crate) fn armed(&self) -> Option<(Millis, u64)> {
        self.deadlines.armed()
    }

    pub(crate) fn probe(&self, director_armed: bool) -> Probe {
        Probe::Running {
            alive: self.alive,
            errors: self.errors,
            last_error: self.last_error.clone(),
            safe: self.safe,
            health: self.health.clone(),
            alarms: usize::from(self.deadlines.armed().is_some()) + usize::from(director_armed),
            watches: self.watches.len(),
        }
    }

    pub(crate) fn start(&mut self, stage: &mut Stage, now: Millis) {
        if self.started {
            return;
        }
        self.started = true;
        self.alive = true;
        self.booted = false;
        self.released = false;
        self.deadlines = Deadlines::default();
        self.watches.clear();
        self.chain = Chain::default();
        self.registry_pending.clear();
        self.replaying = false;
        self.errors = 0;
        self.last_error = None;
        self.spin = Spin::default();
        self.safe = false;
        self.manual_quiet = false;
        self.health = Health::new(now);
        if let Err(error) = self.boot(stage, now) {
            self.fatal(stage, &error.0, now);
        }
    }

    fn boot(&mut self, stage: &mut Stage, now: Millis) -> Result<(), HostError> {
        if self.host.kind(&self.paths.stop)?.is_some() {
            let text = format!("[pacha] stopped: the file {} exists", self.paths.stop);
            self.host.log(Level::Info, &text);
            self.stop(stage, now);
            return Ok(());
        }
        self.first_run = self.host.kind(&self.paths.runtime)?.is_none();
        self.make_folders()?;
        self.sweep(now);
        let start = read_start(&mut self.host, &self.paths)?;
        system_language(start.locale.as_deref()).clone_into(&mut self.system_language);
        self.default_language = start
            .language
            .clone()
            .filter(|language| languages::is_choice(language))
            .unwrap_or_else(|| VIEW_LANGUAGE.to_owned());
        self.prefs = start.prefs.as_object().cloned().unwrap_or_default();
        let code = self.language();
        let language = load_language(&mut self.host, &self.paths, &code)?;
        let (Some(defaults), Some(words)) = (start.defaults.as_object(), language) else {
            return Err(unreadable());
        };
        defaults.clone_into(&mut self.defaults);
        let settings = merge_settings(defaults, &start.user_settings);
        let typed = Settings::read(&settings).ok_or_else(unreadable)?;
        self.health.registry_found = start.registry == Some(Kind::Folder);
        self.health.overflow = start.overflow.is_some();
        if start.overflow.is_some() {
            self.host.remove(&self.paths.overflow).ok();
        }
        self.safe = start.marker.is_some();
        self.booted = true;
        let stamp = js::number_to_string(now.to_f64());
        self.marker
            .queue(MarkerOperation::Write(stamp), &mut self.later);
        self.deadlines
            .set(Timer::Marker, now + MARKER_MS, now, &mut stage.serial);
        if self.safe {
            self.host.log(
                Level::Warn,
                "[pacha] safe mode: the previous start was interrupted",
            );
        }
        let pruned = self.begin_engine(typed, words, &start, now);
        let creation = Creation {
            settings: WindowSettings::read(&settings),
            safe: self.safe,
            home: valid_home(self.prefs.get("home")),
            prefs: self.view_prefs(),
        };
        stage.create(creation, &settings, now);
        self.settings = Some(settings);
        self.viewing = true;
        self.watch_all(pruned);
        Ok(())
    }

    fn make_folders(&mut self) -> Result<(), HostError> {
        for folder in exchange(&self.paths) {
            self.host.ensure_private_folder(&folder)?;
        }
        let made =
            [&self.paths.config, &self.paths.state].map(|folder| self.host.ensure_folder(folder));
        made.into_iter().collect()
    }

    fn begin_engine(
        &mut self,
        settings: Settings,
        words: Words,
        start: &Start,
        now: Millis,
    ) -> bool {
        let mut engine = Engine::new(
            settings,
            Phrases::read(&words.phrases),
            words.format.clone(),
        );
        self.words = Some(words);
        engine.restore(&start.saved, now);
        self.names = kept_names(&start.names, now);
        let pruned = names_pruned(&start.names, self.names.len());
        for (id, named) in &self.names {
            engine.set_nickname(id, Some(named.name.clone()));
        }
        engine.begin_replay();
        self.replaying = true;
        self.manual_quiet = self.prefs.get("quiet") == Some(&Value::Bool(true));
        let change = EnvironmentChange {
            quiet: Some(self.manual_quiet),
            discreet: Some(self.prefs.get("discreet") == Some(&Value::Bool(true))),
            sick: None,
            close: Some(bubble_close(self.view_prefs().close_ms)),
        };
        engine.set_environment(&change, now);
        self.engine = Some(engine);
        pruned
    }

    fn watch_all(&mut self, pruned: bool) {
        let mut folders = vec![(self.paths.events.clone(), Origin::Events)];
        if self.health.registry_found {
            folders.push((self.paths.registry.clone(), Origin::Registry));
        }
        folders.push((self.paths.config.clone(), Origin::Config));
        for (folder, origin) in folders {
            match self.host.watch(&folder) {
                Ok(watch) => self.watches.push((watch, origin)),
                Err(error) => {
                    self.later.push(BOOT_FATAL_SYNC, Step::Fatal(error));
                    return;
                }
            }
        }
        match self.host.list(&self.paths.events) {
            Ok(entries) => self
                .later
                .push(BOOT_BACKLOG_LISTED, Step::BacklogListed { pruned, entries }),
            Err(error) => self.later.push(BOOT_FATAL_AWAITED, Step::Fatal(error)),
        }
    }

    fn end_boot(&mut self, stage: &mut Stage, pruned: bool, now: Millis) {
        if !self.alive {
            return;
        }
        self.replaying = false;
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        engine.end_replay(now);
        let ids = session_ids(engine, now);
        self.touch_names(&ids, pruned, now);
        if self.first_run
            && !self.safe
            && let Some(engine) = self.engine.as_mut()
        {
            engine.command(Command::Hello, &[], now);
        }
        self.pump(stage, now);
        self.ask_hookup();
    }

    pub(crate) fn stop(&mut self, stage: &mut Stage, now: Millis) {
        let was_booted = self.alive && self.booted;
        self.alive = false;
        for (watch, _) in std::mem::take(&mut self.watches) {
            self.host.unwatch(watch);
        }
        self.deadlines.clear_all();
        let replies = self.engine.as_mut().map(Engine::last_replies);
        for reply in replies.unwrap_or_default() {
            self.apply(stage, reply, now);
        }
        if was_booted {
            self.marker.queue(MarkerOperation::Remove, &mut self.later);
            if let Some(engine) = self.engine.as_ref() {
                let ids = session_ids(engine, now);
                self.touch_names(&ids, false, now);
                if let Some(text) = self
                    .engine
                    .as_ref()
                    .and_then(|engine| json_text(&engine.snapshot()))
                {
                    self.host.write_text(&self.paths.snapshot, &text).ok();
                }
                if let Some(text) = self.health_report(false, now) {
                    self.host.write_text(&self.paths.health, &text).ok();
                }
            }
        }
        if self.viewing {
            stage.destroy();
        }
        self.viewing = false;
        self.engine = None;
        if !self.released {
            self.released = true;
            stage.stopped();
        }
    }

    pub(crate) fn on_error(&mut self, stage: &mut Stage, message: &str, now: Millis) {
        self.errors = self.errors.saturating_add(1);
        let last = js::slice_units(message, ERROR_MAX);
        if self.errors <= ERRORS_LOGGED {
            let text = format!("[pacha] error {}: {last}", self.errors);
            self.host.log(Level::Warn, &text);
        }
        self.last_error = Some(last);
        if !self.alive {
            return;
        }
        if self.errors == ERRORS_SICK
            && let Some(engine) = self.engine.as_mut()
        {
            let sick = EnvironmentChange {
                sick: Some(true),
                ..EnvironmentChange::default()
            };
            engine.set_environment(&sick, now);
            engine.command(Command::Sick, &[], now);
            self.pump(stage, now);
        } else if self.errors >= ERRORS_STOP {
            self.host.log(
                Level::Warn,
                "[pacha] too many errors: the cat stops until the next start",
            );
            self.stop(stage, now);
        }
    }

    fn fatal(&mut self, stage: &mut Stage, message: &str, now: Millis) {
        let text = format!("[pacha] cannot start: {message}");
        self.host.log(Level::Error, &text);
        self.last_error = Some(js::slice_units(message, ERROR_MAX));
        self.stop(stage, now);
    }

    pub(crate) fn pump(&mut self, stage: &mut Stage, now: Millis) {
        if !self.alive || self.replaying {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let mut fate = Fate::Heard;
        for effect in engine.drain_effects() {
            match effect {
                Effect::Reply { request_id, body } if body != ReplyBody::Gone => {
                    fate = self.send(&request_id, &body);
                }
                Effect::Bubble(bubble) if fate != Fate::Heard => {
                    let told = match self.engine.as_mut() {
                        Some(engine) => {
                            if fate == Fate::Unwritten {
                                engine.ask_again(now);
                            }
                            engine.undelivered(bubble, now)
                        }
                        None => bubble,
                    };
                    fate = Fate::Heard;
                    stage.show_bubble(told, now);
                }
                effect => self.apply(stage, effect, now),
            }
        }
        let Some(next) = self.engine.as_ref().map(Engine::next_deadline) else {
            return;
        };
        match next {
            None => {
                self.deadlines.clear(&Timer::Engine, now, &mut stage.serial);
                self.spin = Spin::default();
            }
            Some(next) => {
                if self.spin.next(next, now) {
                    self.on_error(stage, RUNAWAY, now);
                }
                let at = self.spin.deadline(next, now);
                self.deadlines
                    .set(Timer::Engine, at, now, &mut stage.serial);
            }
        }
        if self.viewing
            && let Some(engine) = self.engine.as_ref()
        {
            let view = engine.view(now);
            let health = self.describe_health(now);
            stage.update(Board { view, health }, now);
        }
        if !self.deadlines.has(&Timer::Save) {
            self.deadlines
                .set(Timer::Save, now + SAVE_MS, now, &mut stage.serial);
        }
    }

    fn apply(&mut self, stage: &mut Stage, effect: Effect, now: Millis) {
        match effect {
            Effect::Bubble(bubble) => stage.show_bubble(bubble, now),
            Effect::HideBubble { id } => stage.hide_bubble(id, now),
            Effect::CheckProcess { pid } => {
                self.later.push(CHECK_PROCESS_CALL, Step::CheckProcess(pid));
            }
            Effect::Reply { request_id, body } => {
                self.later
                    .push(REPLY_CALL, Step::Reply { request_id, body });
            }
            Effect::ReadStatus { session_id } => {
                if session_id.names_a_file() {
                    let timer = Timer::Status(session_id);
                    self.deadlines
                        .set(timer, now + STATUS_DELAY, now, &mut stage.serial);
                }
            }
            Effect::Forget { session_id } => self.forget(stage, session_id, now),
        }
    }

    fn forget(&mut self, stage: &mut Stage, session_id: SessionId, now: Millis) {
        self.touch_names(std::slice::from_ref(&session_id), false, now);
        if !session_id.names_a_file() {
            return;
        }
        let path = format!("{}/{session_id}.json", self.paths.status);
        self.deadlines
            .clear(&Timer::Status(session_id), now, &mut stage.serial);
        if let Err(error) = self.host.remove(&path) {
            self.later.push(UNAWAITED_ERROR, Step::Failed(error));
        }
    }

    fn unattended(&mut self, request_id: &RequestId) -> bool {
        let Some(pid) = asker(request_id.as_str()) else {
            return false;
        };
        let found = self.host.process_info(pid);
        matches!(found, Ok(Some(info)) if info.state == ProcState::Missing)
    }

    fn send(&mut self, request_id: &RequestId, body: &ReplyBody) -> Fate {
        if self.unattended(request_id) {
            return Fate::Unheard;
        }
        let Err(error) = self.host.reply(&self.paths.runtime, request_id, body) else {
            return Fate::Heard;
        };
        self.later.push(REPLY_ERROR, Step::Failed(error));
        Fate::Unwritten
    }

    fn reply(&mut self, request_id: &RequestId, body: &ReplyBody) {
        if let Err(error) = self.host.reply(&self.paths.runtime, request_id, body) {
            self.later
                .push(REPLY_ERROR - REPLY_CALL, Step::Failed(error));
        }
    }

    pub(crate) fn ring(&mut self, stage: &mut Stage, now: Millis) {
        for (timer, generation) in self.deadlines.ring() {
            if self.deadlines.take_if_current(&timer, generation, now) {
                self.fire(stage, &timer, now);
            }
        }
        self.deadlines.end_round(now, &mut stage.serial);
    }

    fn fire(&mut self, stage: &mut Stage, timer: &Timer, now: Millis) {
        match timer {
            Timer::Engine => {
                if !self.alive {
                    return;
                }
                self.end_unattended_agents(now);
                if let Some(engine) = self.engine.as_mut() {
                    engine.tick(now);
                    self.pump(stage, now);
                }
            }
            Timer::Save => self.save(now),
            Timer::Marker => self.marker.queue(MarkerOperation::Remove, &mut self.later),
            Timer::Registry => self.flush_registry(stage, now),
            Timer::Retry => self.later.push(RETRY_READ, Step::Retried),
            Timer::Status(session_id) => self.read_status(session_id),
            Timer::Config => self.reload_config(),
        }
    }

    fn save(&mut self, now: Millis) {
        let Some(engine) = self.engine.as_ref() else {
            return;
        };
        if let Some(text) = json_text(&engine.snapshot()) {
            Self::write_counted(&mut self.host, &mut self.later, &self.paths.snapshot, &text);
        }
        if now - self.names_touched_at >= NAMES_TOUCH_MS
            && let Some(engine) = self.engine.as_ref()
        {
            let ids = session_ids(engine, now);
            self.touch_names(&ids, false, now);
        }
    }

    fn write_counted(host: &mut H, later: &mut Later, path: &str, text: &str) {
        if let Err(error) = host.write_text(path, text) {
            later.push(UNAWAITED_ERROR, Step::Failed(error));
        }
    }

    pub(crate) fn drain(&mut self, stage: &mut Stage, now: Millis) {
        while let Some(step) = self.later.pop() {
            self.run(stage, step, now);
        }
    }

    fn run(&mut self, stage: &mut Stage, step: Step, now: Millis) {
        match step {
            Step::Failed(error) => self.on_error(stage, &error.0, now),
            Step::Queued(operation) => {
                match operation {
                    MarkerOperation::Write(text) => self.host.write_text(&self.paths.marker, &text),
                    MarkerOperation::Remove => self.host.remove(&self.paths.marker),
                }
                .ok();
                MarkerQueue::ran(&mut self.later);
            }
            Step::QueueFree => self.marker.free(&mut self.later),
            Step::Fatal(error) => self.fatal(stage, &error.0, now),
            Step::StopRequested => self.stop_requested(stage, now),
            Step::BacklogListed { pruned, entries } => self.backlog_listed(pruned, entries),
            Step::RegistryScan { pruned } => self.scan_registry(pruned),
            Step::RegistryListed { pruned, entries } => {
                self.registry_listed(stage, pruned, entries, now);
            }
            Step::RecordRead {
                records,
                name,
                text,
            } => self.record_read(stage, records, &name, text, now),
            Step::TitleRead {
                records,
                session_id,
                tail,
            } => self.title_read(records, &session_id, tail, now),
            Step::NextRecord(records) => self.next_record(stage, records, now),
            Step::RegistryDone { pruned } => {
                if self.alive {
                    let hops = BOOT_END - BOOT_REGISTRY_DONE;
                    self.later.push(hops, Step::BootEnd { pruned });
                }
            }
            Step::BootEnd { pruned } => self.end_boot(stage, pruned, now),
            Step::CheckProcess(pid) => self.check_process(pid),
            Step::ProcessInfo { pid, info } => self.process_read(stage, pid, info.as_ref(), now),
            Step::Reply { request_id, body } => self.reply(&request_id, &body),
            Step::Status(text) => self.status_read(stage, text.as_deref(), now),
            Step::Consume(event) => self.consume(event),
            Step::Consumed { event, text } => self.consumed(stage, event, text, now),
            Step::Retried => self.retried(),
            Step::Reread { event, text, again } => {
                self.reread(stage, &event, &text, again.as_deref(), now);
            }
            Step::ConsumeFailed(error) => self.consume_failed(error),
            Step::ReloadRead => self.reload_read(),
            Step::ReloadApply {
                user_settings,
                language,
            } => self.reload_apply(stage, &user_settings, language, now),
            Step::LanguageSwitched(language) => self.language_switched(stage, language, now),
            Step::Wiring(wiring) => self.wiring_read(stage, wiring, now),
            Step::Hookup(result) => self.hookup_answered(stage, &result, now),
        }
    }
}
