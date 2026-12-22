use std::path::{Path, PathBuf};

pub use pacha_core::host::Wiring;
use serde_json::Value;

use crate::json;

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
        let kind = ("type", Value::from("command"));
        let unattended = ("async", Value::from(true));
        if self.windows {
            json::object([
                kind,
                ("command", Value::from(exe)),
                ("args", Value::from(vec!["hook"])),
                unattended,
            ])
        } else {
            let command = format!("{} hook", quote(&exe));
            json::object([kind, ("command", Value::from(command)), unattended])
        }
    }

    pub(super) fn hook_for(&self, event: &str) -> Value {
        if event != WAITING {
            return self.hook();
        }
        let exe = self.exe.to_string_lossy();
        let kind = ("type", Value::from("command"));
        let timeout = ("timeout", Value::from(WAIT_SECONDS));
        if self.windows {
            json::object([
                kind,
                ("command", Value::from(exe)),
                ("args", Value::from(vec!["hook", WAIT_FLAG])),
                timeout,
            ])
        } else {
            let command = format!("{} hook {WAIT_FLAG}", quote(&exe));
            json::object([kind, ("command", Value::from(command)), timeout])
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
    if hook.get("args") == Some(&Value::from(vec!["hook"]))
        || hook.get("args") == Some(&Value::from(vec!["hook", WAIT_FLAG]))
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
    let flagged = hook.get("args") == Some(&Value::from(vec!["hook", WAIT_FLAG]))
        || hook
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(|command| command.trim_end().ends_with(" hook --wait"));
    is_ours(hook)
        && flagged
        && hook.get("async").is_none_or(|flag| flag == false)
        && hook
            .get("timeout")
            .is_some_and(|timeout| *timeout == WAIT_SECONDS)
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
    if !EVENTS.iter().all(|event| has_hook(&value, event, is_ours)) {
        return Wiring::Unhooked;
    }
    if has_hook(&value, WAITING, waits) {
        Wiring::Hooked
    } else {
        Wiring::Outdated
    }
}

fn has_hook(settings: &Value, event: &str, wanted: fn(&Value) -> bool) -> bool {
    settings
        .get("hooks")
        .and_then(|hooks| hooks.get(event))
        .and_then(Value::as_array)
        .is_some_and(|groups| {
            groups.iter().any(|group| {
                group
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_some_and(|hooks| hooks.iter().any(wanted))
            })
        })
}
