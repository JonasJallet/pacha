use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::files::{EMBEDDED, failure, private_folder, write_text};
use crate::request::REQUESTS;

pub const XDG: bool = cfg!(all(unix, not(target_os = "macos")));
const CLAUDE_MEMO: &str = "claude-dir";
pub const NAME: &str = "pacha";
pub const LOCK: &str = "pacha.lock";
const LOCK_TRIES: usize = 10;
const LOCK_PAUSE: Duration = Duration::from_millis(30);
const COARSEST_TICK: Duration = Duration::from_secs(2);

pub fn told_apart(before: SystemTime, after: SystemTime) -> Option<SystemTime> {
    if before != after {
        return None;
    }
    after.checked_add(COARSEST_TICK)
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
        let system = |name: &str| set(name).filter(|folder| xdg && folder.has_root());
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
        self.cat().is_some()
    }

    pub fn cat(&self) -> Option<SystemTime> {
        let lock = File::open(self.state.join(LOCK)).ok()?;
        match lock.try_lock_shared() {
            Err(TryLockError::WouldBlock) => lock.metadata().ok()?.modified().ok(),
            _ => None,
        }
    }

    pub fn take(&self) -> Result<File, String> {
        std::fs::create_dir_all(&self.state)
            .map_err(|error| failure(&self.state.to_string_lossy(), &error))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.state.join(LOCK))
            .map_err(|error| error.to_string())?;
        let mut tries = 0;
        while lock.try_lock().is_err() {
            if tries == LOCK_TRIES {
                return Err("the cat is already running (only one at a time)".into());
            }
            tries += 1;
            std::thread::sleep(LOCK_PAUSE);
        }
        let date = || lock.metadata().and_then(|lock| lock.modified());
        let before = date();
        let _ = lock.set_modified(SystemTime::now());
        if let (Ok(before), Ok(after)) = (before, date())
            && let Some(later) = told_apart(before, after)
        {
            let _ = lock.set_modified(later);
        }
        Ok(lock)
    }

    pub fn refused(&self) -> Option<String> {
        let inside = |name: &str| self.runtime.join(name);
        [
            self.runtime.clone(),
            inside("events"),
            inside(REQUESTS),
            inside("status"),
        ]
        .iter()
        .filter(|folder| std::fs::symlink_metadata(folder).is_ok())
        .find_map(|folder| private_folder(folder).err())
    }

    pub fn for_brain(&self) -> pacha_core::host::Paths {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        pacha_core::host::Paths {
            runtime: text(&self.runtime),
            config: text(&self.config),
            state: text(&self.state),
            events: text(&self.runtime.join("events")),
            status: text(&self.runtime.join("status")),
            snapshot: text(&self.runtime.join("state.json")),
            health: text(&self.runtime.join("health.json")),
            overflow: text(&self.runtime.join("overflow")),
            marker: text(&self.state.join("starting")),
            stop: text(&self.config.join("stop")),
            prefs: text(&self.config.join("prefs.json")),
            names: text(&self.state.join("names.json")),
            user_settings: text(&self.config.join("settings.json")),
            registry: text(&self.registry),
            data: EMBEDDED.to_owned(),
        }
    }
}
