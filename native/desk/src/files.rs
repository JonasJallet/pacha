use std::io::Read;
use std::time::{Duration, UNIX_EPOCH};

use pacha_core::host::Entry;
use pacha_core::time::Millis;

pub(crate) const EMBEDDED: &str = "embedded:";
const LANGUAGES: [(&str, &str); 3] = [
    ("fr", include_str!("../../../data/languages/fr.json")),
    ("en", include_str!("../../../data/languages/en.json")),
    ("ja", include_str!("../../../data/languages/ja.json")),
];

const DATA: &[(&str, &str)] = &[("settings.json", include_str!("../../../data/settings.json"))];

pub(crate) fn failure(path: &str, error: &std::io::Error) -> String {
    format!("{path}: {error}")
}

pub(crate) fn read_tail(path: &str, max: u64) -> Result<Option<String>, String> {
    use std::io::{Seek, SeekFrom};
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, &error)),
    };
    let length = file
        .metadata()
        .map_err(|error| failure(path, &error))?
        .len();
    file.seek(SeekFrom::Start(length.saturating_sub(max)))
        .map_err(|error| failure(path, &error))?;
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, &error)),
    }
}

pub fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

pub(crate) fn read_bounded(path: &str, max: u64) -> Result<Option<String>, String> {
    if let Some(name) = path.strip_prefix(EMBEDDED) {
        let name = name.trim_start_matches('/');
        if let Some(code) = name
            .strip_prefix("languages/")
            .and_then(|file| file.strip_suffix(".json"))
        {
            return Ok(LANGUAGES
                .iter()
                .find(|(known, _)| *known == code)
                .map(|(_, content)| content.to_string()));
        }
        return Ok(DATA
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, content)| content.to_string()));
    }
    let file = match retrying(cfg!(windows), || std::fs::File::open(path)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, &error)),
    };
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, &error)),
    }
}

pub fn retrying<T>(
    patient: bool,
    mut act: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let busy = |error: &std::io::Error| {
        error.kind() == std::io::ErrorKind::PermissionDenied
            || matches!(error.raw_os_error(), Some(32 | 33))
    };
    let mut tries = 0u64;
    loop {
        match act() {
            Err(error) if patient && tries < 5 && busy(&error) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(15 * tries));
            }
            other => return other,
        }
    }
}

pub fn write_text(path: &str, content: &str) -> Result<(), String> {
    let temporary = format!("{path}.{}.tmp", std::process::id());
    let replace = || retrying(cfg!(windows), || std::fs::rename(&temporary, path));
    std::fs::write(&temporary, content)
        .and_then(|()| replace())
        .map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            failure(path, &error)
        })
}

pub(crate) fn list(path: &str) -> Result<Vec<Entry>, String> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failure(path, &error)),
    };
    let mut listed = Vec::new();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(Millis(0), |elapsed| {
                Millis(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
            });
        listed.push(Entry {
            name: entry.file_name().to_string_lossy().into_owned(),
            mtime,
        });
    }
    Ok(listed)
}
