use std::path::{Path, PathBuf};

use crate::error::DeskError;

pub fn packaged(exe: &Path) -> bool {
    cfg!(unix) && exe.starts_with("/usr")
}

pub fn settled(exe: &Path) -> PathBuf {
    if exe.exists() {
        return exe.to_path_buf();
    }
    exe.to_str()
        .and_then(|text| text.strip_suffix(" (deleted)"))
        .map_or_else(|| exe.to_path_buf(), PathBuf::from)
}

pub fn current() -> std::io::Result<PathBuf> {
    std::env::current_exe().map(|exe| settled(&exe))
}

fn sibling(path: &Path, label: &str) -> PathBuf {
    match path.extension() {
        Some(extension) => path.with_extension(format!("{label}.{}", extension.to_string_lossy())),
        None => path.with_extension(label),
    }
}

pub fn place_program(
    current: &Path,
    target: &Path,
    windows: bool,
) -> Result<Vec<String>, DeskError> {
    if current == target {
        return Ok(vec![format!("already in place: {}", target.display())]);
    }
    let folder = target.parent().ok_or(DeskError::NoInstallFolder)?;
    std::fs::create_dir_all(folder).map_err(|error| DeskError::file(folder, error))?;
    let temporary = sibling(target, "new");
    let placed = (|| -> Result<(), DeskError> {
        std::fs::copy(current, &temporary).map_err(|source| DeskError::Copy {
            path: current.to_path_buf(),
            source,
        })?;
        let stuck = |source: std::io::Error| DeskError::Busy {
            path: target.to_path_buf(),
            source,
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

pub fn remove_program(target: &Path) -> Result<bool, DeskError> {
    let _ = std::fs::remove_file(sibling(target, "old"));
    match std::fs::remove_file(target) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(DeskError::file(target, error)),
    }
}
