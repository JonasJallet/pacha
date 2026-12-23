use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use pacha_core::host::Entry;
use pacha_core::time::Millis;

use pacha_core::languages;

use crate::clock;
use crate::error::DeskError;
use crate::platform;

pub(crate) const EMBEDDED: &str = "embedded:";
const DATA: &[(&str, &str)] = &[("settings.json", include_str!("../../../data/settings.json"))];

pub(crate) fn read_tail(path: &str, max: u64) -> Result<Option<String>, DeskError> {
    use std::io::{Seek, SeekFrom};
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(DeskError::file(path, error)),
    };
    let length = file
        .metadata()
        .map_err(|error| DeskError::file(path, error))?
        .len();
    file.seek(SeekFrom::Start(length.saturating_sub(max)))
        .map_err(|error| DeskError::file(path, error))?;
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(DeskError::file(path, error)),
    }
}

pub fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

pub(crate) fn read_bounded(path: &str, max: u64) -> Result<Option<String>, DeskError> {
    if let Some(name) = path.strip_prefix(EMBEDDED) {
        let name = name.trim_start_matches('/');
        if let Some(code) = name
            .strip_prefix("languages/")
            .and_then(|file| file.strip_suffix(".json"))
        {
            return Ok(languages::file(code).map(String::from));
        }
        return Ok(DATA
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, content)| content.to_string()));
    }
    let file = match retrying(cfg!(windows), || std::fs::File::open(path)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(DeskError::file(path, error)),
    };
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(DeskError::file(path, error)),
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

pub fn write_text(path: &str, content: &str) -> Result<(), DeskError> {
    let temporary = format!("{path}.{}.tmp", std::process::id());
    let replace = || retrying(cfg!(windows), || std::fs::rename(&temporary, path));
    let _ = std::fs::remove_file(&temporary);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&temporary)
        .and_then(|mut file| file.write_all(content.as_bytes()))
        .and_then(|()| replace())
        .map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            DeskError::file(path, error)
        })
}

#[cfg(unix)]
pub fn trusted(folder: bool, owner: u32, user: u32) -> bool {
    folder && owner == user
}

pub(crate) fn may_fail(folder: &Path, private: bool) -> bool {
    if std::fs::symlink_metadata(folder).is_ok() {
        return !folder.is_dir();
    }
    let above = folder
        .ancestors()
        .skip(1)
        .find(|above| std::fs::symlink_metadata(above).is_ok())
        .unwrap_or(folder);
    let exposed = private
        && folder.parent() == Some(above)
        && std::fs::metadata(above).is_ok_and(|above| platform::open_to_anyone(&above));
    exposed || !above.is_dir() || !platform::takes_a_folder(above)
}

pub fn private_folder(folder: &Path) -> Result<(), DeskError> {
    let report = |error: std::io::Error| DeskError::file(folder, error);
    let refused = || DeskError::NotOurFolder {
        path: folder.to_path_buf(),
    };
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder).map_err(report)?;
    let found = std::fs::symlink_metadata(folder).map_err(report)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let parent = folder
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let above = std::fs::metadata(parent).map_err(report)?;
        if platform::open_to_anyone(&above) {
            return Err(DeskError::OpenFolder {
                path: parent.to_path_buf(),
            });
        }
        if !trusted(found.is_dir(), found.uid(), platform::user()) {
            return Err(refused());
        }
        if found.mode() & 0o077 != 0 {
            let closed = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(folder, closed).map_err(report)?;
        }
    }
    #[cfg(not(unix))]
    if !found.is_dir() {
        return Err(refused());
    }
    Ok(())
}

pub(crate) fn list(path: &str) -> Result<Vec<Entry>, DeskError> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(DeskError::file(path, error)),
    };
    let mut listed = Vec::new();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let mtime = metadata.modified().map_or(Millis(0), clock::epoch_millis);
        listed.push(Entry {
            name: entry.file_name().to_string_lossy().into_owned(),
            mtime,
        });
    }
    Ok(listed)
}
