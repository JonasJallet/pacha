#![expect(
    clippy::indexing_slicing,
    reason = "moved from pacha-puppet unchanged, reshaped with the workspace layout"
)]

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use pacha_core::host::Wiring;
use serde_json::{Map, Value, json};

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

    fn hook_for(&self, event: &str) -> Value {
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

    fn bar(&self) -> Option<String> {
        (!self.windows).then(|| format!("{} statusline", quote(&self.exe.to_string_lossy())))
    }

    fn original_file(&self) -> PathBuf {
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

fn is_our_bar(command: &str) -> bool {
    command.contains("pacha") && command.trim_end().ends_with(" statusline")
}

fn read(path: &Path) -> Result<String, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(String::from)
        .unwrap_or(text))
}

fn parse(raw: &str) -> Result<Map<String, Value>, String> {
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err("unexpected settings (not a JSON object): nothing was changed.".into()),
        Err(error) => Err(format!(
            "unreadable settings ({error}): nothing was changed."
        )),
    }
}

pub fn write_back(path: &Path, raw_before: &str, settings: &Value) -> Result<(), String> {
    let real =
        std::fs::canonicalize(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if read(&real)? != raw_before {
        return Err("the settings changed during the operation: nothing was written, run the command again.".into());
    }
    let text = serde_json::to_string_pretty(settings).map_err(|error| error.to_string())? + "\n";
    let temporary = PathBuf::from(format!("{}.pacha-tmp", real.display()));
    let finish = || -> std::io::Result<()> {
        use std::io::Write;
        let permissions = std::fs::metadata(&real)?.permissions();
        match std::fs::remove_file(&temporary) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(permissions.mode() & 0o777);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::set_permissions(&temporary, permissions)?;
        crate::files::retrying(cfg!(windows), || std::fs::rename(&temporary, &real))
    };
    finish().map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("{}: {error}", real.display())
    })
}

fn stamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        });
    let (days, rest) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn backup_name(path: &Path, label: &str) -> PathBuf {
    let base = format!("{}.{label}-{}", path.display(), stamp());
    let mut candidate = PathBuf::from(&base);
    let mut number = 1;
    while candidate.exists() {
        number += 1;
        candidate = PathBuf::from(format!("{base}-{number}"));
    }
    candidate
}

fn original_from_backups(path: &Path) -> Option<String> {
    let folder = path.parent()?;
    let file = path.file_name()?.to_string_lossy();
    let prefixes = [format!("{file}.before-pacha-")];
    let mut backups: Vec<(String, PathBuf)> = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter_map(|candidate| {
            let name = candidate.file_name()?.to_string_lossy().into_owned();
            let stamp = prefixes
                .iter()
                .find_map(|prefix| name.strip_prefix(prefix.as_str()))?
                .to_string();
            Some((stamp, candidate))
        })
        .collect();
    backups.sort();
    backups
        .iter()
        .map(|(_, backup)| backup)
        .rev()
        .find_map(|backup| {
            let settings = parse(&read(backup).ok()?).ok()?;
            let command = settings.get("statusLine")?.get("command")?.as_str()?;
            (!is_our_bar(command)).then(|| command.to_string())
        })
}

#[expect(
    clippy::too_many_lines,
    reason = "one step after the other, split when the setup is reshaped"
)]
pub fn install(setup: &Setup, dry: bool) -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let path = &setup.settings;
    let exists = path.exists();
    if !exists && !path.parent().is_some_and(Path::is_dir) {
        report.push(format!(
            "Claude Code settings not found ({}): step skipped.",
            path.display()
        ));
        return Ok(report);
    }
    let raw = if exists { read(path)? } else { String::new() };
    let mut settings = parse(&raw)?;

    let unexpected = |what: &str| {
        format!(
            "unexpected settings ({what} does not have the shape Claude Code expects): nothing was changed."
        )
    };
    let mut hooks = match settings.get("hooks") {
        Some(Value::Object(hooks)) => hooks.clone(),
        None | Some(Value::Null) => Map::new(),
        Some(_) => return Err(unexpected("\"hooks\"")),
    };
    for event in EVENTS {
        let groups = match hooks.get(event) {
            Some(Value::Array(groups)) => groups.clone(),
            None | Some(Value::Null) => Vec::new(),
            Some(_) => return Err(unexpected(&format!("\"hooks.{event}\""))),
        };
        let mut kept = Vec::new();
        for group in groups {
            let Some(list) = group.get("hooks").and_then(Value::as_array) else {
                kept.push(group);
                continue;
            };
            let others: Vec<Value> = list.iter().filter(|hook| !is_ours(hook)).cloned().collect();
            if !others.is_empty() {
                let mut group = group.clone();
                group["hooks"] = Value::Array(others);
                kept.push(group);
            }
        }
        kept.push(json!({"hooks": [setup.hook_for(event)]}));
        hooks.insert(event.to_string(), Value::Array(kept));
    }
    settings.insert("hooks".into(), Value::Object(hooks));
    report.push(format!("event scripts: {}", EVENTS.join(", ")));

    let mut original = None;
    let current = settings
        .get("statusLine")
        .filter(|bar| bar["type"] == "command")
        .and_then(|bar| bar["command"].as_str())
        .map(String::from);
    match (current, setup.bar()) {
        (None, _) => report.push(
            "status line: no command configured, the cat will have neither quota nor context"
                .into(),
        ),
        (Some(_), None) => report.push(
            "status line: left as is on Windows, the cat will have neither quota nor context"
                .into(),
        ),
        (Some(command), Some(ours)) if is_our_bar(&command) => {
            if setup.original_file().exists() {
                report.push("status line: already wrapped".into());
            } else {
                original = original_from_backups(path);
                report.push(match original {
                    Some(_) => "status line: original command recovered from a settings backup".into(),
                    None => "status line: wrapped, but the original command cannot be found, the line will stay empty".to_string(),
                });
            }
            settings["statusLine"]["command"] = Value::String(ours);
        }
        (Some(command), Some(ours)) => {
            original = Some(command);
            settings["statusLine"]["command"] = Value::String(ours);
            report.push(
                "status line: wrapped, the original command is kept in statusline-original".into(),
            );
        }
    }

    if dry {
        report.push("dry run: nothing was written".into());
        return Ok(report);
    }
    if exists {
        let backup = backup_name(path, "before-pacha");
        std::fs::copy(path, &backup).map_err(|error| format!("{}: {error}", backup.display()))?;
        report.push(format!("backup: {}", backup.display()));
    }
    if let Some(original) = original {
        std::fs::create_dir_all(&setup.config)
            .map_err(|error| format!("{}: {error}", setup.config.display()))?;
        std::fs::write(setup.original_file(), original).map_err(|error| error.to_string())?;
    }
    if exists {
        write_back(path, &raw, &Value::Object(settings))?;
    } else {
        let text = serde_json::to_string_pretty(&Value::Object(settings))
            .map_err(|error| error.to_string())?
            + "\n";
        std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(report)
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

pub fn packaged(exe: &Path) -> bool {
    cfg!(unix) && exe.starts_with("/usr")
}

pub fn hookup(
    current: &Path,
    installed: &Path,
    settings: &Path,
    config: &Path,
) -> Result<String, String> {
    if wiring(settings) == Wiring::Absent {
        let folder = settings.parent().unwrap_or(settings);
        return Err(format!("no Claude Code folder ({})", folder.display()));
    }
    let windows = cfg!(windows);
    let exe = if packaged(current) {
        current
    } else {
        installed
    };
    let setup = Setup {
        exe: exe.to_path_buf(),
        settings: settings.to_path_buf(),
        config: config.to_path_buf(),
        windows,
    };
    install(&setup, true)?;
    if !packaged(current) {
        place_program(current, installed, windows)?;
    }
    install(&setup, false)?;
    match wiring(settings) {
        Wiring::Hooked => Ok("hooked up to Claude Code".into()),
        _ => Err("the Claude Code settings did not keep the cat's scripts".into()),
    }
}

pub fn uninstall(setup: &Setup) -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let path = &setup.settings;
    if !path.exists() {
        report.push("nothing to remove".into());
        return Ok(report);
    }
    let raw = read(path)?;
    let mut settings = parse(&raw)?;
    let mut changed = false;

    if let Some(Value::Object(hooks)) = settings.get_mut("hooks") {
        let events: Vec<String> = hooks.keys().cloned().collect();
        for event in events {
            let Some(groups) = hooks.get(&event).and_then(Value::as_array).cloned() else {
                continue;
            };
            let mut kept = Vec::new();
            for group in groups {
                let Some(list) = group.get("hooks").and_then(Value::as_array) else {
                    kept.push(group);
                    continue;
                };
                let others: Vec<Value> =
                    list.iter().filter(|hook| !is_ours(hook)).cloned().collect();
                if others.len() != list.len() {
                    changed = true;
                }
                if !others.is_empty() {
                    let mut group = group.clone();
                    group["hooks"] = Value::Array(others);
                    kept.push(group);
                }
            }
            if kept.is_empty() {
                hooks.shift_remove(&event);
            } else {
                hooks.insert(event, Value::Array(kept));
            }
        }
    }

    let wrapped = settings
        .get("statusLine")
        .and_then(|bar| bar.get("command"))
        .and_then(Value::as_str)
        .is_some_and(is_our_bar);
    if wrapped {
        let original = std::fs::read_to_string(setup.original_file())
            .ok()
            .or_else(|| original_from_backups(path));
        match original {
            Some(original) => {
                settings["statusLine"]["command"] = Value::String(original);
                report.push("status line: original command restored".into());
                changed = true;
            }
            None => report.push(
                "status line: original command not found, it stays wrapped (and empty)".into(),
            ),
        }
    }

    if !changed {
        report.push("nothing to remove".into());
        return Ok(report);
    }
    let backup = backup_name(path, "before-removal-pacha");
    std::fs::copy(path, &backup).map_err(|error| format!("{}: {error}", backup.display()))?;
    write_back(path, &raw, &Value::Object(settings))?;
    report.push(format!(
        "event scripts removed, backup: {}",
        backup.display()
    ));
    let _ = std::fs::remove_file(setup.original_file());
    Ok(report)
}

fn sibling(path: &Path, label: &str) -> PathBuf {
    match path.extension() {
        Some(extension) => path.with_extension(format!("{label}.{}", extension.to_string_lossy())),
        None => path.with_extension(label),
    }
}

pub fn place_program(current: &Path, target: &Path, windows: bool) -> Result<Vec<String>, String> {
    if current == target {
        return Ok(vec![format!("already in place: {}", target.display())]);
    }
    let folder = target.parent().ok_or("installation folder not found")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let temporary = sibling(target, "new");
    let placed = (|| -> Result<(), String> {
        std::fs::copy(current, &temporary)
            .map_err(|error| format!("copying {}: {error}", current.display()))?;
        let stuck = |error: std::io::Error| {
            format!(
                "{}: {error} (stop the cat with \"pacha stop\", then try again)",
                target.display()
            )
        };
        if windows && target.exists() {
            let old = sibling(target, "old");
            let _ = std::fs::remove_file(&old);
            std::fs::rename(target, &old).map_err(stuck)?;
        }
        std::fs::rename(&temporary, target).map_err(stuck)
    })();
    if placed.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    placed?;
    Ok(vec![target.display().to_string()])
}

pub fn remove_program(target: &Path) -> Result<bool, String> {
    let _ = std::fs::remove_file(sibling(target, "old"));
    match std::fs::remove_file(target) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("{}: {error}", target.display())),
    }
}
