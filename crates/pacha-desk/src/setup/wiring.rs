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

const SEPARATORS: [char; 10] = ['\'', '"', '`', ';', '&', '|', '<', '>', '(', ')'];

pub(super) fn is_pacha(program: &str) -> bool {
    let program = program.trim_end_matches(" (deleted)");
    let name = program.rsplit(['/', '\\']).next();
    matches!(name, Some("pacha" | "pacha.exe"))
}

fn word(text: &str) -> Option<String> {
    let inside = |mark: char| text.strip_prefix(mark)?.strip_suffix(mark);
    if let Some(quoted) = inside('\'') {
        let pieces: Vec<&str> = quoted.split("'\\''").collect();
        let whole = pieces.iter().all(|piece| !piece.contains('\''));
        return whole.then(|| pieces.join("'"));
    }
    if let Some(quoted) = inside('"') {
        return (!quoted.contains('"')).then(|| quoted.to_string());
    }
    let breaks = |c: char| c.is_whitespace() || c == '=' || SEPARATORS.contains(&c);
    (!text.contains(breaks)).then(|| text.to_string())
}

fn program_of(hook: &Value) -> Option<PathBuf> {
    let command = hook.get("command").and_then(Value::as_str)?;
    let program = if let Some(args) = hook.get("args") {
        let ours =
            *args == Value::from(vec!["hook"]) || *args == Value::from(vec!["hook", WAIT_FLAG]);
        ours.then(|| command.to_string())?
    } else {
        let command = command.trim();
        let program = command
            .strip_suffix(" hook --wait")
            .or_else(|| command.strip_suffix(" hook"))?;
        word(program.trim_end())?
    };
    is_pacha(&program).then(|| PathBuf::from(program))
}

pub fn is_ours(hook: &Value) -> bool {
    program_of(hook).is_some()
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

pub fn is_our_bar(command: &str) -> bool {
    command
        .trim()
        .strip_suffix(" statusline")
        .and_then(|program| word(program.trim_end()))
        .is_some_and(|program| is_pacha(&program))
}

fn runs(command: &str, verb: &str) -> bool {
    let command = command.replace(" (deleted)", "");
    let words: Vec<&str> = command.split_whitespace().collect();
    words.windows(2).any(|pair| {
        let [program, argument] = pair else {
            return false;
        };
        let program = program
            .trim_end_matches(SEPARATORS)
            .rsplit(SEPARATORS)
            .next();
        argument.split(SEPARATORS).next() == Some(verb) && program.is_some_and(is_pacha)
    })
}

pub(super) fn calls_our_bar(command: &str) -> bool {
    runs(command, "statusline")
}

pub(super) fn calls_our_hook(hook: &Value) -> bool {
    let command = hook.get("command").and_then(Value::as_str);
    let args = hook.get("args").and_then(Value::as_array);
    let line: Vec<&str> = command
        .into_iter()
        .chain(args.into_iter().flatten().filter_map(Value::as_str))
        .collect();
    runs(&line.join(" "), "hook")
}

pub fn wiring(settings: &Path, present: impl Fn(&Path) -> bool) -> Wiring {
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
    let alive = |hook: &Value| program_of(hook).is_some_and(|program| present(&program));
    if EVENTS.iter().all(|event| has_hook(&value, event, alive))
        && has_hook(&value, WAITING, |hook| waits(hook) && alive(hook))
    {
        Wiring::Hooked
    } else {
        Wiring::Outdated
    }
}

fn has_hook(settings: &Value, event: &str, wanted: impl Fn(&Value) -> bool) -> bool {
    settings
        .get("hooks")
        .and_then(|hooks| hooks.get(event))
        .and_then(Value::as_array)
        .is_some_and(|groups| {
            groups.iter().any(|group| {
                group
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_some_and(|hooks| hooks.iter().any(&wanted))
            })
        })
}
