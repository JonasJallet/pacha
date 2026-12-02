//! Le passage de l'ancien nom (`chat-meme`) à Pacha (01/12/2026).
//!
//! Le paquet `pacha` remplace `chat-meme` et garde un lien `/usr/bin/chat-meme` vers le
//! nouveau programme : les réglages de Claude Code qui l'appellent encore sous l'ancien nom
//! continuent de marcher. Puis :
//! - à la première commande sous le nouveau nom (un script d'événement, la barre d'état ou
//!   le chat lui-même), ses réglages et le choix du lancement à l'ouverture de session sont
//!   repris, une fois (`carry`) ;
//! - au lancement du chat, l'ancien chat encore en marche est arrêté (`stop_old`) et Claude
//!   Code est rebranché sur le programme actuel s'il l'était sur l'ancien (`rewire`).
use std::path::Path;

use crate::desk::{NAME, OLD_LOCK, Paths};
use crate::setup;
use crate::startup::Startup;

/// Reprend, une fois, ce que l'ancien nom laisse : son dossier de réglages (`old`, copié
/// dans `new`) et le choix du lancement à l'ouverture de session (son entrée personnelle,
/// pour `target`). Une fois, c'est quand `new` n'existe pas encore : ensuite les réglages de
/// Pacha l'emportent, et un démarrage réactivé n'est pas recoupé. Rend ce qui a été fait ;
/// rien s'il n'y avait rien à reprendre (et alors rien n'est créé).
pub fn carry(old: &Path, new: &Path, startup: &Startup, target: &Path) -> Result<Vec<String>, String> {
    if new.exists() {
        return Ok(Vec::new());
    }
    let entry = startup.old_file().filter(|entry| entry.is_file());
    if !old.is_dir() && entry.is_none() {
        return Ok(Vec::new());
    }
    // Copié à côté puis renommé d'un geste : deux scripts d'événement lancés au même instant
    // ne reprennent pas deux fois, et une copie interrompue ne passe pas pour faite.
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
        // Un autre l'a fait entre-temps.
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
            // Gardée : elle masque aussi l'entrée qu'un ancien paquet aurait laissée.
            done.push(format!("démarrage : {}", startup.set(target, false)?));
        } else {
            // Elle lancerait l'ancien programme : la nouvelle la remplace.
            done.push(format!("démarrage : {}", startup.set(target, true)?));
            std::fs::remove_file(&entry).map_err(|error| format!("{} : {error}", entry.display()))?;
        }
    }
    Ok(done)
}

/// Copie un dossier et ce qu'il contient.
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

/// Arrête le chat de l'ancien nom s'il tourne encore (il tient son verrou) : il s'arrête de
/// lui-même quand le fichier « stop » apparaît dans ses réglages. Rend vrai s'il tournait.
pub fn stop_old(old: &Paths) -> bool {
    if !old.held(OLD_LOCK) {
        return false;
    }
    std::fs::create_dir_all(&old.config).and_then(|()| std::fs::write(old.config.join("stop"), "")).is_ok()
}

/// Rebranche Claude Code sur le programme actuel s'il y est branché sous l'ancien nom (ses
/// scripts d'événement ou sa barre d'état), comme le fait « Brancher » : sauvegarde d'abord,
/// rien d'autre ne change. Rend vrai s'il a fallu le faire.
pub fn rewire(current: &Path, installed: &Path, settings: &Path, config: &Path) -> Result<bool, String> {
    if !setup::calls_old_name(settings) {
        return Ok(false);
    }
    setup::hookup(current, installed, settings, config).map(|_| true)
}
