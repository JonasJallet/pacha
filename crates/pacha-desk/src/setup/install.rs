use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pacha_core::reader::{ProcStat, ProcState};
use serde_json::{Map, Value};

use super::program::{packaged, place_program};
use super::wiring::{
    EVENTS, Setup, Wiring, calls_our_bar, calls_our_hook, is_our_bar, is_ours, is_pacha, wiring,
};
use crate::error::DeskError;
use crate::files::write_text;
use crate::json;
use crate::process::process_info;

const TEMPORARY: &str = ".pacha-tmp";
const LINKS: usize = 40;

fn read(path: &Path) -> Result<String, DeskError> {
    let text = std::fs::read_to_string(path).map_err(|error| DeskError::file(path, error))?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(String::from)
        .unwrap_or(text))
}

fn parse(raw: &str) -> Result<Map<String, Value>, DeskError> {
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err(DeskError::NotAnObject),
        Err(error) => Err(DeskError::Unreadable(error)),
    }
}

fn dead(look: Option<ProcStat>) -> bool {
    look.is_some_and(|found| found.state == ProcState::Missing)
}

fn left_by_a_dead_writer(name: &str, settings: &str) -> bool {
    let Some(writer) = name
        .strip_prefix(settings)
        .and_then(|rest| rest.strip_suffix(TEMPORARY))
    else {
        return false;
    };
    writer.is_empty()
        || writer
            .strip_prefix('.')
            .and_then(|number| {
                let pid: u64 = number.parse().ok()?;
                (pid.to_string() == number).then_some(pid)
            })
            .is_some_and(|pid| dead(process_info(pid)))
}

fn sweep(real: &Path) {
    let file = real.file_name().and_then(|file| file.to_str());
    let Some((folder, settings)) = real.parent().zip(file) else {
        return;
    };
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if name
            .to_str()
            .is_some_and(|name| left_by_a_dead_writer(name, settings))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn write_back(path: &Path, raw_before: &str, settings: &Value) -> Result<(), DeskError> {
    let real = std::fs::canonicalize(path).map_err(|error| DeskError::file(path, error))?;
    if read(&real)? != raw_before {
        return Err(DeskError::Moved);
    }
    sweep(&real);
    let text = serde_json::to_string_pretty(settings)? + "\n";
    let temporary = PathBuf::from(format!(
        "{}.{}{TEMPORARY}",
        real.display(),
        std::process::id()
    ));
    let finish = || -> std::io::Result<()> {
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
        DeskError::file(&real, error)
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
            (!calls_our_bar(command)).then(|| command.to_string())
        })
}

fn without_ours(groups: Vec<Value>) -> (Vec<Value>, bool) {
    let mut kept = Vec::new();
    let mut removed = false;
    for mut group in groups {
        let Some(list) = group.get("hooks").and_then(Value::as_array) else {
            kept.push(group);
            continue;
        };
        let others: Vec<Value> = list.iter().filter(|hook| !is_ours(hook)).cloned().collect();
        removed |= others.len() != list.len();
        if !others.is_empty() {
            if let Some(slot) = group.get_mut("hooks") {
                *slot = Value::Array(others);
            }
            kept.push(group);
        }
    }
    (kept, removed)
}

fn set_bar(settings: &mut Map<String, Value>, command: String) {
    if let Some(slot) = settings
        .get_mut("statusLine")
        .and_then(|bar| bar.get_mut("command"))
    {
        *slot = Value::String(command);
    }
}

fn wire_events(setup: &Setup, settings: &mut Map<String, Value>) -> Result<(), DeskError> {
    let mut hooks = match settings.get("hooks") {
        Some(Value::Object(hooks)) => hooks.clone(),
        None | Some(Value::Null) => Map::new(),
        Some(_) => return Err(DeskError::Shape("\"hooks\"".into())),
    };
    for event in EVENTS {
        let groups = match hooks.get(event) {
            Some(Value::Array(groups)) => groups.clone(),
            None | Some(Value::Null) => Vec::new(),
            Some(_) => return Err(DeskError::Shape(format!("\"hooks.{event}\""))),
        };
        let (mut kept, _) = without_ours(groups);
        let list = Value::Array(vec![setup.hook_for(event)]);
        kept.push(json::object([("hooks", list)]));
        hooks.insert(event.to_string(), Value::Array(kept));
    }
    settings.insert("hooks".into(), Value::Object(hooks));
    Ok(())
}

fn wrap_bar(
    setup: &Setup,
    settings: &mut Map<String, Value>,
    report: &mut Vec<String>,
) -> Option<String> {
    let current = settings
        .get("statusLine")
        .filter(|bar| bar.get("type").is_some_and(|kind| kind == "command"))
        .and_then(|bar| bar.get("command"))
        .and_then(Value::as_str)
        .map(String::from);
    let mut original = None;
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
                original = original_from_backups(&setup.settings);
                report.push(match original {
                    Some(_) => {
                        "status line: original command recovered from a settings backup".into()
                    }
                    None => "status line: wrapped, but the original command cannot be found, \
                             the line will stay empty"
                        .to_string(),
                });
            }
            set_bar(settings, ours);
        }
        (Some(command), Some(_)) if calls_our_bar(&command) => report.push(
            "status line: left as is, it already runs the cat's inside another command".into(),
        ),
        (Some(command), Some(ours)) => {
            original = Some(command);
            set_bar(settings, ours);
            report.push(
                "status line: wrapped, the original command is kept in statusline-original".into(),
            );
        }
    }
    original
}

fn back_up(path: &Path, label: &str) -> Result<PathBuf, DeskError> {
    let backup = backup_name(path, label);
    std::fs::copy(path, &backup).map_err(|error| DeskError::file(&backup, error))?;
    Ok(backup)
}

fn keep_original(setup: &Setup, original: &str) -> Result<(), DeskError> {
    std::fs::create_dir_all(&setup.config)
        .map_err(|error| DeskError::file(&setup.config, error))?;
    write_text(&setup.original_file().to_string_lossy(), original)
}

fn end_of_links(path: &Path) -> std::io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    for _ in 0..=LINKS {
        let Ok(to) = std::fs::read_link(&target) else {
            return Ok(target);
        };
        target = target
            .parent()
            .map_or_else(|| to.clone(), |folder| folder.join(&to));
    }
    Err(std::io::Error::other("too many links"))
}

fn create(path: &Path, settings: &Value) -> Result<(), DeskError> {
    let text = serde_json::to_string_pretty(settings)? + "\n";
    let target = end_of_links(path).map_err(|error| DeskError::file(path, error))?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::AlreadyExists => DeskError::Moved,
            _ => DeskError::file(path, error),
        })?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    written.map_err(|error| {
        let _ = std::fs::remove_file(&target);
        DeskError::file(path, error)
    })
}

pub fn install(setup: &Setup, dry: bool) -> Result<Vec<String>, DeskError> {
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

    wire_events(setup, &mut settings)?;
    report.push(format!("event scripts: {}", EVENTS.join(", ")));
    let original = wrap_bar(setup, &mut settings, &mut report);

    if dry {
        report.push("dry run: nothing was written".into());
        return Ok(report);
    }
    if exists {
        let backup = back_up(path, "before-pacha")?;
        report.push(format!("backup: {}", backup.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let closed = std::fs::Permissions::from_mode(0o600);
        let _ = std::fs::set_permissions(setup.original_file(), closed);
    }
    if let Some(original) = original {
        keep_original(setup, &original)?;
    }
    let settings = Value::Object(settings);
    if exists {
        write_back(path, &raw, &settings)?;
    } else {
        create(path, &settings)?;
    }
    Ok(report)
}

pub fn hookup(
    current: &Path,
    installed: &Path,
    settings: &Path,
    config: &Path,
) -> Result<String, DeskError> {
    if wiring(settings, |_| true) == Wiring::Absent {
        let folder = settings.parent().unwrap_or(settings);
        return Err(DeskError::NoClaude(folder.display().to_string()));
    }
    let windows = cfg!(windows);
    let as_is = packaged(current) && current.to_str().is_some_and(is_pacha);
    let exe = if as_is { current } else { installed };
    let setup = Setup {
        exe: exe.to_path_buf(),
        settings: settings.to_path_buf(),
        config: config.to_path_buf(),
        windows,
    };
    install(&setup, true)?;
    if !as_is {
        place_program(current, installed, windows)?;
    }
    install(&setup, false)?;
    match wiring(settings, |program| program == exe) {
        Wiring::Hooked => Ok("hooked up to Claude Code".into()),
        _ => Err(DeskError::NotKept),
    }
}

fn left_running_a_hook(settings: &Map<String, Value>) -> bool {
    let events = settings.get("hooks").and_then(Value::as_object);
    events
        .into_iter()
        .flat_map(Map::values)
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|group| group.get("hooks").and_then(Value::as_array))
        .flatten()
        .any(calls_our_hook)
}

pub fn uninstall(setup: &Setup) -> Result<Vec<String>, DeskError> {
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
            let (kept, removed) = without_ours(groups);
            changed |= removed;
            if kept.is_empty() {
                hooks.shift_remove(&event);
            } else {
                hooks.insert(event, Value::Array(kept));
            }
        }
    }

    if left_running_a_hook(&settings) {
        report.push("hooks: left as is, one still runs the cat's inside another command".into());
    }

    let bar = settings
        .get("statusLine")
        .and_then(|bar| bar.get("command"))
        .and_then(Value::as_str);
    let wrapped = bar.is_some_and(is_our_bar);
    let composed = !wrapped && bar.is_some_and(calls_our_bar);
    if composed {
        report.push(
            "status line: left as is, it still runs the cat's inside another command, \
             edit it before removing the program"
                .into(),
        );
    }
    if wrapped {
        let original = std::fs::read_to_string(setup.original_file())
            .ok()
            .or_else(|| original_from_backups(path));
        match original {
            Some(original) => {
                if calls_our_bar(&original) {
                    report.push(
                        "status line: it still runs the cat's inside another command, \
                         edit it before removing the program"
                            .into(),
                    );
                }
                set_bar(&mut settings, original);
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
    let backup = back_up(path, "before-removal-pacha")?;
    write_back(path, &raw, &Value::Object(settings))?;
    report.push(format!(
        "event scripts removed, backup: {}",
        backup.display()
    ));
    if !composed {
        let _ = std::fs::remove_file(setup.original_file());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_writer_seen_to_be_gone_counts_as_dead() {
        let seen = |state| {
            Some(ProcStat {
                state,
                start_time: String::new(),
                ppid: None,
            })
        };
        assert!(dead(seen(ProcState::Missing)));
        assert!(!dead(seen(ProcState::Running)));
        assert!(!dead(seen(ProcState::Stopped)));
        assert!(!dead(None));
    }

    #[test]
    fn settings_that_appeared_in_the_meantime_are_not_replaced() {
        let folder = std::env::temp_dir().join(format!("pacha-create-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.json");
        std::fs::write(&path, "written by another").unwrap();
        let told = create(&path, &Value::Null);
        let kept = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(matches!(told, Err(DeskError::Moved)), "{told:?}");
        assert_eq!(kept, "written by another");
    }
}
