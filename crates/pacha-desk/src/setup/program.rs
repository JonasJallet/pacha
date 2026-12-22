use std::path::{Path, PathBuf};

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
