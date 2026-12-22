use std::path::{Path, PathBuf};

pub use pacha_core::host::Wiring;
use serde_json::{Value, json};

pub const EVENTS: [&str; 7] = [
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

const WAITING: &str = "PermissionRequest";
const WAIT_SECONDS: u64 = 600;
const WAIT_FLAG: &str = "--wait";

pub struct Setup {
    pub exe: PathBuf,
    pub settings: PathBuf,
    pub config: PathBuf,
    pub windows: bool,
}

impl Setup {
    fn hook(&self) -> Value {
        let exe = self.exe.to_string_lossy();
        if self.windows {
            json!({"type": "command", "command": exe, "args": ["hook"], "async": true})
        } else {
            json!({"type": "command", "command": format!("{} hook", quote(&exe)), "async": true})
        }
    }

    pub(super) fn hook_for(&self, event: &str) -> Value {
        if event != WAITING {
            return self.hook();
        }
        let exe = self.exe.to_string_lossy();
        if self.windows {
            json!({"type": "command", "command": exe, "args": ["hook", WAIT_FLAG], "timeout": WAIT_SECONDS})
        } else {
            json!({"type": "command", "command": format!("{} hook {WAIT_FLAG}", quote(&exe)), "timeout": WAIT_SECONDS})
        }
    }

    pub(super) fn bar(&self) -> Option<String> {
        (!self.windows).then(|| format!("{} statusline", quote(&self.exe.to_string_lossy())))
    }

    pub(super) fn original_file(&self) -> PathBuf {
        self.config.join("statusline-original")
    }
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub fn is_ours(hook: &Value) -> bool {
    let Some(command) = hook.get("command").and_then(Value::as_str) else {
        return false;
    };
    let named = |path: &str| {
        path.rsplit(['/', '\\'])
            .next()
            .is_some_and(|name| name.starts_with("pacha"))
    };
    if hook.get("args") == Some(&json!(["hook"]))
        || hook.get("args") == Some(&json!(["hook", WAIT_FLAG]))
    {
        return named(command);
    }
    let trimmed = command.trim_end();
    let program = trimmed
        .strip_suffix(" hook")
        .or_else(|| trimmed.strip_suffix(" hook --wait"));
    program.is_some_and(|program| named(program.trim_matches(['\'', '"'])))
}

fn waits(hook: &Value) -> bool {
    let flagged = hook.get("args") == Some(&json!(["hook", WAIT_FLAG]))
        || hook
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(|command| command.trim_end().ends_with(" hook --wait"));
    is_ours(hook)
        && flagged
        && hook.get("async").is_none_or(|flag| flag == false)
        && hook["timeout"] == WAIT_SECONDS
}

pub(super) fn is_our_bar(command: &str) -> bool {
    command.contains("pacha") && command.trim_end().ends_with(" statusline")
}

pub fn wiring(settings: &Path) -> Wiring {
    if !settings.parent().is_some_and(Path::is_dir) {
        return Wiring::Absent;
    }
    let Ok(raw) = std::fs::read_to_string(settings) else {
        return Wiring::Unhooked;
    };
    let Ok(value) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
        return Wiring::Unhooked;
    };
    let wired = EVENTS.iter().all(|event| {
        value["hooks"][*event].as_array().is_some_and(|groups| {
            groups.iter().any(|group| {
                group["hooks"]
                    .as_array()
                    .is_some_and(|hooks| hooks.iter().any(is_ours))
            })
        })
    });
    if !wired {
        return Wiring::Unhooked;
    }
    let waits = value["hooks"][WAITING].as_array().is_some_and(|groups| {
        groups.iter().any(|group| {
            group["hooks"]
                .as_array()
                .is_some_and(|hooks| hooks.iter().any(waits))
        })
    });
    if waits {
        Wiring::Hooked
    } else {
        Wiring::Outdated
    }
}
