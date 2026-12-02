use std::path::Path;

use crate::desk::{NAME, OLD_LOCK, Paths};
use crate::setup;
use crate::startup::Startup;

pub fn carry(old: &Path, new: &Path, startup: &Startup, target: &Path) -> Result<Vec<String>, String> {
    if new.exists() {
        return Ok(Vec::new());
    }
    let entry = startup.old_file().filter(|entry| entry.is_file());
    if !old.is_dir() && entry.is_none() {
        return Ok(Vec::new());
    }
    let parent = new.parent().ok_or("dossier de réglages sans parent")?;
    std::fs::create_dir_all(parent).map_err(|error| format!("{} : {error}", parent.display()))?;
    let temporary = parent.join(format!(".{NAME}-reprise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temporary);
    let copied = if old.is_dir() { copy_tree(old, &temporary) } else { std::fs::create_dir(&temporary).map_err(|error| format!("{} : {error}", temporary.display())) };
    if let Err(error) = copied {
        let _ = std::fs::remove_dir_all(&temporary);
        return Err(error);
    }
    if std::fs::rename(&temporary, new).is_err() {
        let _ = std::fs::remove_dir_all(&temporary);
        return Ok(Vec::new());
    }
    let mut done = Vec::new();
    if old.is_dir() {
        done.push(format!("réglages repris de {}", old.display()));
    }
    if let Some(entry) = entry {
        let text = std::fs::read_to_string(&entry).unwrap_or_default();
        let off = text.lines().any(|line| matches!(line.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false"));
        if off {
            done.push(format!("démarrage : {}", startup.set(target, false)?));
        } else {
            done.push(format!("démarrage : {}", startup.set(target, true)?));
            std::fs::remove_file(&entry).map_err(|error| format!("{} : {error}", entry.display()))?;
        }
    }
    Ok(done)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir(to).map_err(|error| format!("{} : {error}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|error| format!("{} : {error}", from.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copy_tree(&source, &target)?;
        } else if source.is_file() {
            std::fs::copy(&source, &target).map_err(|error| format!("{} : {error}", source.display()))?;
        }
    }
    Ok(())
}

pub fn stop_old(old: &Paths) -> bool {
    if !old.held(OLD_LOCK) {
        return false;
    }
    std::fs::create_dir_all(&old.config).and_then(|()| std::fs::write(old.config.join("stop"), "")).is_ok()
}

pub fn rewire(current: &Path, installed: &Path, settings: &Path, config: &Path) -> Result<bool, String> {
    if !setup::calls_old_name(settings) {
        return Ok(false);
    }
    setup::hookup(current, installed, settings, config).map(|_| true)
}
