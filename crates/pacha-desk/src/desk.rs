use std::io::Write;
use std::path::Path;
use std::time::Duration;

use pacha_core::engine::ReplyBody;
use pacha_core::host::{Change, Entry, Hookup, Host, HostError, Kind, Level, WatchId, Wiring};
use pacha_core::ids::RequestId;
use pacha_core::reader::ProcStat;
use pacha_core::time::Millis;

use crate::error::DeskError;
use crate::files::{self, EMBEDDED, retrying, system_locale};
use crate::startup::Startup;
use crate::watch::Watcher;
use crate::{clock, process, request, setup};

pub struct Desk {
    watcher: Watcher,
    polling: bool,
    pub verbose: bool,
}

pub fn hook_up(current: &Path, installed: &Path, settings: &Path, config: &Path) -> Hookup {
    if !current.is_file() {
        let message = DeskError::ProgramGone {
            path: current.to_path_buf(),
        }
        .to_string();
        return Hookup { ok: false, message };
    }
    match setup::hookup(current, installed, settings, config) {
        Ok(message) => Hookup { ok: true, message },
        Err(error) => Hookup {
            ok: false,
            message: error.to_string(),
        },
    }
}

pub fn log_line(level: Level, text: &str) -> String {
    let name = match level {
        Level::Info => "info",
        Level::Warn => "warn",
        Level::Error => "error",
    };
    format!("[pacha] {name}: {text}")
}

fn told(error: impl std::fmt::Display) -> HostError {
    HostError(error.to_string())
}

fn of_file(path: &str) -> impl FnOnce(std::io::Error) -> HostError {
    move |error| told(DeskError::file(path, error))
}

fn bound(max: usize) -> u64 {
    u64::try_from(max).unwrap_or(u64::MAX)
}

impl Desk {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Desk {
        Desk {
            watcher: Watcher::new(waker),
            polling: false,
            verbose: true,
        }
    }

    pub fn changes(&mut self) -> Vec<Change> {
        let changes = self.watcher.changes();
        self.log_warnings();
        changes
    }

    pub fn settle_wait(&self) -> Option<Duration> {
        self.watcher.settle_wait()
    }

    pub fn watch_count(&self) -> usize {
        self.watcher.watch_count()
    }

    pub fn force_polling(&mut self) {
        self.polling = true;
    }

    fn log_warnings(&mut self) {
        for warning in self.watcher.take_warnings() {
            self.log(Level::Warn, &warning);
        }
    }
}

impl Host for Desk {
    fn locale(&mut self) -> Option<String> {
        Some(system_locale())
    }

    fn default_language(&mut self) -> Option<String> {
        std::env::var("PACHA_LANGUAGE")
            .ok()
            .filter(|value| !value.is_empty())
    }

    fn log(&mut self, level: Level, text: &str) {
        if self.verbose {
            let _ = writeln!(std::io::stderr(), "{}", log_line(level, text));
        }
    }

    fn kind(&mut self, path: &str) -> Result<Option<Kind>, HostError> {
        if path.starts_with(EMBEDDED) {
            return Ok(Some(Kind::Folder));
        }
        match std::fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => Ok(Some(Kind::Folder)),
            Ok(_) => Ok(Some(Kind::File)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(of_file(path)(error)),
        }
    }

    fn ensure_folder(&mut self, path: &str) -> Result<(), HostError> {
        std::fs::create_dir_all(path).map_err(of_file(path))
    }

    fn ensure_private_folder(&mut self, path: &str) -> Result<(), HostError> {
        files::private_folder(Path::new(path)).map_err(told)
    }

    fn read_bounded(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError> {
        files::read_bounded(path, bound(max)).map_err(told)
    }

    fn read_tail(&mut self, path: &str, max: usize) -> Result<Option<String>, HostError> {
        files::read_tail(path, bound(max)).map_err(told)
    }

    fn write_text(&mut self, path: &str, text: &str) -> Result<(), HostError> {
        files::write_text(path, text).map_err(told)
    }

    fn remove(&mut self, path: &str) -> Result<(), HostError> {
        match retrying(cfg!(windows), || std::fs::remove_file(path)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(of_file(path)(error)),
            _ => Ok(()),
        }
    }

    fn list(&mut self, path: &str) -> Result<Vec<Entry>, HostError> {
        files::list(path).map_err(told)
    }

    fn watch(&mut self, folder: &str) -> Result<WatchId, HostError> {
        let watched = self.watcher.watch(folder, self.polling);
        self.log_warnings();
        watched.map(|id| WatchId(u64::from(id))).map_err(told)
    }

    fn unwatch(&mut self, watch: WatchId) {
        if let Ok(id) = u32::try_from(watch.0) {
            self.watcher.forget(id);
        }
    }

    fn process_info(&mut self, pid: u64) -> Result<Option<ProcStat>, HostError> {
        Ok(process::process_info(pid))
    }

    fn has_setup(&self) -> bool {
        true
    }

    fn setup_status(&mut self, claude_settings: &str) -> Result<Wiring, HostError> {
        Ok(setup::wiring(Path::new(claude_settings), |program| {
            !program.is_absolute() || program.is_file()
        }))
    }

    fn hookup(&mut self, claude_settings: &str, config: &str) -> Result<Hookup, HostError> {
        let current = setup::current().map_err(told)?;
        let installed = Startup::from_env().installed_exe();
        Ok(hook_up(
            &current,
            &installed,
            Path::new(claude_settings),
            Path::new(config),
        ))
    }

    fn reply(
        &mut self,
        runtime: &str,
        request_id: &RequestId,
        body: &ReplyBody,
    ) -> Result<(), HostError> {
        let body = serde_json::to_value(body).map_err(told)?;
        request::write_reply(Path::new(runtime), request_id, &body).map_err(told)
    }

    fn utc_offset(&self, at: Millis) -> i32 {
        clock::utc_offset(at)
    }
}
