mod config;
mod deadlines;
mod health;
mod later;
mod names;
mod prefs;

pub use config::{FALLBACK_HEALTH, FALLBACK_LANGUAGE, LANGUAGES, SOURCE_LANGUAGE, system_language};
pub use deadlines::{Deadlines, Serial, Timer};
pub use health::Health;
pub use prefs::{Home, ViewPrefs};

use crate::brain::{Board, Creation, Probe, Stage};
use crate::engine::{BubbleClose, Command, Effect, Engine, EnvironmentChange};
use crate::host::{Host, HostError, Kind, Level, Paths, WatchId};
use crate::js;
use crate::settings::{Phrases, Settings, merge_settings};
use crate::time::Millis;
use config::{Start, Words, load_language, read_start};
use later::{
    BOOT_BACKLOG_LISTED, BOOT_END, BOOT_FATAL_AWAITED, BOOT_FATAL_SYNC, BOOT_REGISTRY_DONE,
    BOOT_REGISTRY_LISTED, BOOT_REGISTRY_SCAN, Later, MarkerOperation, MarkerQueue, Step,
    UNAWAITED_ERROR,
};
use names::{NAMES_TOUCH_MS, Nickname, kept_names, names_pruned};
use prefs::{VIEW_LANGUAGE, valid_home, valid_language};
use serde::Serialize;
use serde_json::{Map, Value};

const MARKER_MS: Millis = Millis(10_000);
const SAVE_MS: Millis = Millis(2000);
const ERRORS_SICK: u64 = 5;
const ERRORS_STOP: u64 = 25;
const ERRORS_LOGGED: u64 = 10;
const ERROR_MAX: usize = 300;
const UNREADABLE: &str = "unreadable cat data files";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Events,
    Registry,
    Config,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one of the state fields of conductor.js"
)]
pub(crate) struct Conductor<H: Host> {
    host: H,
    paths: Paths,
    version: String,
    names: Vec<(String, Nickname)>,
    names_touched_at: Millis,
    alive: bool,
    started: bool,
    booted: bool,
    released: bool,
    viewing: bool,
    engine: Option<Engine>,
    deadlines: Deadlines,
    settings: Map<String, Value>,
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
    outdated: bool,
    prefs: Map<String, Value>,
    system_language: String,
    default_language: String,
    later: Later,
    marker: MarkerQueue,
}

fn json_text<T: Serialize>(value: &T) -> Option<String> {
    serde_json::to_value(value)
        .ok()
        .map(|value| js::stringify(&value))
}

fn session_ids(engine: &Engine, now: Millis) -> Vec<String> {
    engine
        .view(now)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect()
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
            settings: Map::new(),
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
            outdated: false,
            prefs: Map::new(),
            system_language: FALLBACK_LANGUAGE.to_owned(),
            default_language: VIEW_LANGUAGE.to_owned(),
            later: Later::default(),
            marker: MarkerQueue::default(),
        }
    }

    pub(crate) fn host(&self) -> &H {
        &self.host
    }

    pub(crate) fn host_mut(&mut self) -> &mut H {
        &mut self.host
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
        self.replaying = false;
        self.errors = 0;
        self.last_error = None;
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
        let folders = [
            &self.paths.events,
            &self.paths.status,
            &self.paths.config,
            &self.paths.state,
        ];
        let made: Vec<Result<(), HostError>> = folders
            .into_iter()
            .map(|folder| self.host.ensure_folder(folder))
            .collect();
        made.into_iter().collect::<Result<(), HostError>>()?;
        let start = read_start(&mut self.host, &self.paths)?;
        system_language(start.locale.as_deref()).clone_into(&mut self.system_language);
        self.default_language = start
            .language
            .clone()
            .filter(|language| valid_language(language))
            .unwrap_or_else(|| VIEW_LANGUAGE.to_owned());
        self.prefs = start.prefs.as_object().cloned().unwrap_or_default();
        let code = self.language();
        let language = load_language(&mut self.host, &self.paths, &code)?;
        let (Some(defaults), Some(words)) = (start.defaults.as_object(), language) else {
            return Err(unreadable());
        };
        let settings = merge_settings(defaults, &start.user_settings);
        let typed = Settings::read(&settings).ok_or_else(unreadable)?;
        self.settings = settings;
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
            settings: self.settings.clone(),
            safe: self.safe,
            home: valid_home(self.prefs.get("home")),
            prefs: self.view_prefs(),
        };
        stage.create(creation, now);
        self.viewing = true;
        self.watch_all(pruned);
        Ok(())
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
        for (id, nickname) in &self.names {
            engine.set_nickname(id, &nickname.name);
        }
        engine.begin_replay();
        self.replaying = true;
        self.manual_quiet = self.prefs.get("quiet") == Some(&Value::Bool(true));
        let close = self
            .view_prefs()
            .close_ms
            .map_or(BubbleClose::Never, |close| {
                BubbleClose::After(Millis::from_f64(close))
            });
        let change = EnvironmentChange {
            quiet: Some(self.manual_quiet),
            discreet: Some(self.prefs.get("discreet") == Some(&Value::Bool(true))),
            sick: None,
            close: Some(close),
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
                    self.later.push(BOOT_FATAL_SYNC, Step::Fatal(error.0));
                    return;
                }
            }
        }
        match self.host.list(&self.paths.events) {
            Ok(_) => self
                .later
                .push(BOOT_BACKLOG_LISTED, Step::BacklogListed { pruned }),
            Err(error) => self.later.push(BOOT_FATAL_AWAITED, Step::Fatal(error.0)),
        }
    }

    fn scan_registry(&mut self, pruned: bool) {
        if !self.alive {
            return;
        }
        if !self.health.registry_found {
            let hops = BOOT_REGISTRY_DONE - BOOT_REGISTRY_LISTED;
            self.later.push(hops, Step::RegistryDone { pruned });
            return;
        }
        match self.host.list(&self.paths.registry) {
            Ok(_) => {
                let hops = BOOT_REGISTRY_LISTED - BOOT_REGISTRY_SCAN;
                self.later.push(hops, Step::RegistryListed { pruned });
            }
            Err(error) => self.later.push(BOOT_FATAL_AWAITED, Step::Fatal(error.0)),
        }
    }

    fn registry_listed(&mut self, pruned: bool, now: Millis) {
        if !self.alive {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        engine.registry_sync(&[], now);
        self.health.last_registry_at = Some(now);
        let hops = BOOT_REGISTRY_DONE - BOOT_REGISTRY_LISTED;
        self.later.push(hops, Step::RegistryDone { pruned });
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
    }

    pub(crate) fn stop(&mut self, stage: &mut Stage, now: Millis) {
        let was_booted = self.alive && self.booted;
        self.alive = false;
        for (watch, _) in std::mem::take(&mut self.watches) {
            self.host.unwatch(watch);
        }
        self.deadlines.clear_all();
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
        let last = js::head(message, ERROR_MAX).to_owned();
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
        self.last_error = Some(js::head(message, ERROR_MAX).to_owned());
        self.stop(stage, now);
    }

    pub(crate) fn pump(&mut self, stage: &mut Stage, now: Millis) {
        if !self.alive || self.replaying {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        for effect in engine.drain_effects() {
            self.apply(stage, effect, now);
        }
        let Some(engine) = self.engine.as_ref() else {
            return;
        };
        match engine.next_deadline() {
            None => self.deadlines.clear(&Timer::Engine, now, &mut stage.serial),
            Some(next) => self
                .deadlines
                .set(Timer::Engine, next, now, &mut stage.serial),
        }
        if self.viewing {
            let view = engine.view(now);
            let health = self.describe_health(now);
            stage.update(Board { view, health }, now);
        }
        if !self.deadlines.has(&Timer::Save) {
            self.deadlines
                .set(Timer::Save, now + SAVE_MS, now, &mut stage.serial);
        }
    }

    #[expect(
        clippy::unused_self,
        reason = "the effects that touch the conductor are routed here by a later task"
    )]
    fn apply(&mut self, stage: &mut Stage, effect: Effect, now: Millis) {
        match effect {
            Effect::Bubble(bubble) => stage.show_bubble(bubble, now),
            Effect::HideBubble { id } => stage.hide_bubble(id, now),
            Effect::CheckProcess { .. }
            | Effect::Reply { .. }
            | Effect::ReadStatus { .. }
            | Effect::Forget { .. } => {}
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
                if let Some(engine) = self.engine.as_mut() {
                    engine.tick(now);
                    self.pump(stage, now);
                }
            }
            Timer::Save => self.save(now),
            Timer::Marker => self.marker.queue(MarkerOperation::Remove, &mut self.later),
            Timer::Registry | Timer::Config | Timer::Retry | Timer::Status(_) => {}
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
            later.push(UNAWAITED_ERROR, Step::Failed(error.0));
        }
    }

    pub(crate) fn drain(&mut self, stage: &mut Stage, now: Millis) {
        while let Some(step) = self.later.pop() {
            self.run(stage, step, now);
        }
    }

    fn run(&mut self, stage: &mut Stage, step: Step, now: Millis) {
        match step {
            Step::Failed(message) => self.on_error(stage, &message, now),
            Step::Queued(operation) => {
                match operation {
                    MarkerOperation::Write(text) => self.host.write_text(&self.paths.marker, &text),
                    MarkerOperation::Remove => self.host.remove(&self.paths.marker),
                }
                .ok();
                MarkerQueue::ran(&mut self.later);
            }
            Step::QueueFree => self.marker.free(&mut self.later),
            Step::Fatal(message) => self.fatal(stage, &message, now),
            Step::BacklogListed { pruned } => {
                if self.alive {
                    let hops = BOOT_REGISTRY_SCAN - BOOT_BACKLOG_LISTED;
                    self.later.push(hops, Step::RegistryScan { pruned });
                }
            }
            Step::RegistryScan { pruned } => self.scan_registry(pruned),
            Step::RegistryListed { pruned } => self.registry_listed(pruned, now),
            Step::RegistryDone { pruned } => {
                if self.alive {
                    let hops = BOOT_END - BOOT_REGISTRY_DONE;
                    self.later.push(hops, Step::BootEnd { pruned });
                }
            }
            Step::BootEnd { pruned } => self.end_boot(stage, pruned, now),
        }
    }
}
