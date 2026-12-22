use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::files::{EMBEDDED, failure, write_text};

pub const XDG: bool = cfg!(all(unix, not(target_os = "macos")));
const CLAUDE_MEMO: &str = "claude-dir";
pub const NAME: &str = "pacha";
pub const LOCK: &str = "pacha.lock";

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
