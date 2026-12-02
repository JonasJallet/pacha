//! Le branchement sur Claude Code : le chat s'ajoute comme script d'événement dans
//! ses réglages (`~/.claude/settings.json`) et enveloppe la commande de la barre
//! d'état pour y lire quotas et contexte. La désinstallation défait exactement cela.
//!
//! Ce fichier appartient à Jonas : on le sauvegarde avant d'y toucher, on garde
//! l'ordre de ses clés, ses droits et son éventuel lien symbolique, et on n'écrit rien
//! si quoi que ce soit a une forme inattendue ou change pendant l'opération.
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

// Sous l'ancien nom aussi, les scripts d'événement et la barre d'état du chat sont
// reconnus comme les siens : remplacés ou retirés comme eux.
use crate::desk::OLD_NAME;

/// Les événements de session que le chat écoute.
pub const EVENTS: [&str; 7] =
    ["SessionStart", "UserPromptSubmit", "PermissionRequest", "Notification", "Stop", "StopFailure", "SessionEnd"];

pub struct Setup {
    /// Le programme du chat, à l'endroit où il restera.
    pub exe: PathBuf,
    /// Les réglages de Claude Code de l'utilisateur.
    pub settings: PathBuf,
    /// Le dossier de réglages du chat (la commande d'origine de la barre d'état y est gardée).
    pub config: PathBuf,
    /// Vrai sous Windows : le script est lancé sans shell, et la barre d'état n'est pas enveloppée.
    pub windows: bool,
}

impl Setup {
    /// L'entrée à placer dans les réglages pour chaque événement.
    fn hook(&self) -> Value {
        let exe = self.exe.to_string_lossy();
        if self.windows {
            // Forme sans shell : le programme et ses arguments, tels quels. Aucun guillemet
            // à choisir entre Git Bash et PowerShell, et un chemin avec espaces passe.
            json!({"type": "command", "command": exe, "args": ["hook"], "async": true})
        } else {
            json!({"type": "command", "command": format!("{} hook", quote(&exe)), "async": true})
        }
    }

    /// La commande de barre d'état qui passe par le chat, ou rien si on ne l'enveloppe pas.
    fn bar(&self) -> Option<String> {
        // Sous Windows la commande passe par Git Bash ou PowerShell selon la machine, et
        // aucune écriture ne convient aux deux : tant que ce n'est pas essayé sur place,
        // la barre d'état de Jonas reste comme elle est.
        (!self.windows).then(|| format!("{} statusline", quote(&self.exe.to_string_lossy())))
    }

    fn original_file(&self) -> PathBuf {
        self.config.join("statusline-original")
    }
}

/// Entre apostrophes pour le shell, une apostrophe du chemin comprise.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Vrai pour un script d'événement du chat : le programme natif (sous son nom ou l'ancien),
/// ou l'ancien script de l'extension GNOME (tous écrivent au même endroit, un seul suffit).
pub fn is_ours(hook: &Value) -> bool {
    let Some(command) = hook.get("command").and_then(Value::as_str) else { return false };
    if command.contains("chat-meme/hooks/event.sh") {
        return true;
    }
    let named = |path: &str| path.rsplit(['/', '\\']).next().is_some_and(|name| name.starts_with("pacha") || name.starts_with(OLD_NAME));
    if hook.get("args") == Some(&json!(["hook"])) {
        return named(command);
    }
    let trimmed = command.trim_end();
    trimmed.ends_with(" hook") && named(trimmed.trim_end_matches(" hook").trim_matches(['\'', '"']))
}

fn is_our_bar(command: &str) -> bool {
    command.contains("chat-meme/hooks/statusline.sh")
        || ((command.contains("pacha") || command.contains(OLD_NAME)) && command.trim_end().ends_with(" statusline"))
}

/// Vrai si les réglages de Claude Code appellent encore le chat sous son ancien nom (un
/// script d'événement ou la barre d'état) : il faut les rebrancher sur le programme actuel.
pub fn calls_old_name(settings: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(settings) else { return false };
    let Ok(value) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else { return false };
    let old = |command: Option<&str>| command.is_some_and(|command| command.contains(OLD_NAME));
    let hooks = value["hooks"].as_object().is_some_and(|events| {
        events.values().filter_map(Value::as_array).flatten().filter_map(|group| group["hooks"].as_array()).flatten()
            .any(|hook| is_ours(hook) && old(hook["command"].as_str()))
    });
    let bar = value["statusLine"]["command"].as_str().is_some_and(|command| is_our_bar(command) && old(Some(command)));
    hooks || bar
}

/// Lit un fichier texte en ignorant une éventuelle marque d'ordre d'octets.
fn read(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{} : {error}", path.display()))?;
    Ok(text.strip_prefix('\u{feff}').map(String::from).unwrap_or(text))
}

/// Les réglages lus : un fichier vide vaut des réglages vides, tout ce qui n'est pas un
/// objet est refusé.
fn parse(raw: &str) -> Result<Map<String, Value>, String> {
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err("réglages inattendus (pas un objet JSON) : rien n'est modifié.".into()),
        Err(error) => Err(format!("réglages illisibles ({error}) : rien n'est modifié.")),
    }
}

/// Réécrit les réglages : le lien symbolique est suivi, les droits gardés, le fichier
/// remplacé d'un seul geste ; et rien n'est écrit si Claude Code les a changés depuis
/// qu'on les a lus (`raw_before`).
pub fn write_back(path: &Path, raw_before: &str, settings: &Value) -> Result<(), String> {
    let real = std::fs::canonicalize(path).map_err(|error| format!("{} : {error}", path.display()))?;
    if read(&real)? != raw_before {
        return Err("les réglages ont changé pendant l'opération : rien n'est écrit, relancez la commande.".into());
    }
    let text = serde_json::to_string_pretty(settings).map_err(|error| error.to_string())? + "\n";
    let temporary = PathBuf::from(format!("{}.pacha-tmp", real.display()));
    let finish = || -> std::io::Result<()> {
        use std::io::Write;
        let permissions = std::fs::metadata(&real)?.permissions();
        // Un reste d'un essai interrompu garderait ses propres droits : on repart de rien.
        match std::fs::remove_file(&temporary) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        // Le provisoire naît avec les droits des réglages : jamais plus lisible qu'eux, même un instant.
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
        // Sous Windows, Claude Code qui relit ses réglages au même instant les rend
        // intouchables une fraction de seconde : on insiste un peu.
        crate::desk::retrying(cfg!(windows), || std::fs::rename(&temporary, &real))
    };
    finish().map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("{} : {error}", real.display())
    })
}

/// Date et heure (temps universel) pour nommer une sauvegarde : AAAAMMJJ-HHMMSS.
fn stamp() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or(0) as i64;
    let (days, rest) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    // Jours depuis 1970 → année, mois, jour (calendrier grégorien).
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Nom d'une nouvelle sauvegarde ; une sauvegarde existante n'est jamais écrasée.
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

/// La commande de barre d'état d'avant le chat, lue dans la sauvegarde la plus récente
/// qui en porte une : si Jonas a changé de barre d'état entre deux installations, c'est
/// la dernière qu'on lui rend.
fn original_from_backups(path: &Path) -> Option<String> {
    let folder = path.parent()?;
    let file = path.file_name()?.to_string_lossy();
    // Celles d'avant le changement de nom comptent aussi ; la plus récente d'après sa date.
    let prefixes = [format!("{file}.avant-pacha-"), format!("{file}.avant-{OLD_NAME}-")];
    let mut backups: Vec<(String, PathBuf)> = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter_map(|candidate| {
            let name = candidate.file_name()?.to_string_lossy().into_owned();
            let stamp = prefixes.iter().find_map(|prefix| name.strip_prefix(prefix.as_str()))?.to_string();
            Some((stamp, candidate))
        })
        .collect();
    backups.sort();
    backups.iter().map(|(_, backup)| backup).rev().find_map(|backup| {
        let settings = parse(&read(backup).ok()?).ok()?;
        let command = settings.get("statusLine")?.get("command")?.as_str()?;
        (!is_our_bar(command)).then(|| command.to_string())
    })
}

/// Branche le chat sur Claude Code. Avec `dry`, dit ce qui serait fait sans rien écrire.
/// Rend les lignes du compte rendu.
pub fn install(setup: &Setup, dry: bool) -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let path = &setup.settings;
    let exists = path.exists();
    if !exists && !path.parent().is_some_and(Path::is_dir) {
        report.push(format!("Réglages de Claude Code introuvables ({}) : étape sautée.", path.display()));
        return Ok(report);
    }
    let raw = if exists { read(path)? } else { String::new() };
    let mut settings = parse(&raw)?;

    // Des scripts d'événement d'une forme inconnue ne sont pas à nous : plutôt renoncer
    // que les écraser.
    let unexpected = |what: &str| format!("réglages inattendus ({what} n'a pas la forme prévue par Claude Code) : rien n'est modifié.");
    let mut hooks = match settings.get("hooks") {
        Some(Value::Object(hooks)) => hooks.clone(),
        None | Some(Value::Null) => Map::new(),
        Some(_) => return Err(unexpected("« hooks »")),
    };
    for event in EVENTS {
        let groups = match hooks.get(event) {
            Some(Value::Array(groups)) => groups.clone(),
            None | Some(Value::Null) => Vec::new(),
            Some(_) => return Err(unexpected(&format!("« hooks.{event} »"))),
        };
        let mut kept = Vec::new();
        for group in groups {
            // Ce qui a une forme inattendue est gardé tel quel : ce n'est pas au chat d'y toucher.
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
        kept.push(json!({"hooks": [setup.hook()]}));
        hooks.insert(event.to_string(), Value::Array(kept));
    }
    settings.insert("hooks".into(), Value::Object(hooks));
    report.push(format!("scripts d'événement : {}", EVENTS.join(", ")));

    let mut original = None;
    let current = settings.get("statusLine").filter(|bar| bar["type"] == "command").and_then(|bar| bar["command"].as_str()).map(String::from);
    match (current, setup.bar()) {
        (None, _) => report.push("barre d'état : aucune commande configurée ; le chat n'aura ni quota ni contexte".into()),
        (Some(_), None) => report.push("barre d'état : laissée telle quelle sous Windows ; le chat n'aura ni quota ni contexte".into()),
        (Some(command), Some(ours)) if is_our_bar(&command) => {
            if setup.original_file().exists() {
                report.push("barre d'état : déjà enveloppée".into());
            } else {
                // L'enveloppe est en place mais la commande d'origine a disparu : sans elle la
                // barre reste vide. On la reprend dans une sauvegarde des réglages.
                original = original_from_backups(path);
                report.push(match original {
                    Some(_) => "barre d'état : commande d'origine retrouvée dans une sauvegarde des réglages".into(),
                    None => "barre d'état : enveloppée, mais la commande d'origine est introuvable ; la barre restera vide".to_string(),
                });
            }
            settings["statusLine"]["command"] = Value::String(ours);
        }
        (Some(command), Some(ours)) => {
            original = Some(command);
            settings["statusLine"]["command"] = Value::String(ours);
            report.push("barre d'état : enveloppée ; la commande d'origine est gardée dans statusline-original".into());
        }
    }

    if dry {
        report.push("simulation : rien n'a été écrit".into());
        return Ok(report);
    }
    if exists {
        let backup = backup_name(path, "avant-pacha");
        std::fs::copy(path, &backup).map_err(|error| format!("{} : {error}", backup.display()))?;
        report.push(format!("sauvegarde : {}", backup.display()));
    }
    if let Some(original) = original {
        std::fs::create_dir_all(&setup.config).map_err(|error| format!("{} : {error}", setup.config.display()))?;
        std::fs::write(setup.original_file(), original).map_err(|error| error.to_string())?;
    }
    if exists {
        write_back(path, &raw, &Value::Object(settings))?;
    } else {
        let text = serde_json::to_string_pretty(&Value::Object(settings)).map_err(|error| error.to_string())? + "\n";
        std::fs::write(path, text).map_err(|error| format!("{} : {error}", path.display()))?;
    }
    Ok(report)
}

/// Où en est le branchement sur Claude Code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiring {
    /// Les scripts d'événement du chat sont là, pour chaque événement.
    Hooked,
    /// Pas tous, ou des réglages illisibles : « Brancher » dira pourquoi.
    Unhooked,
    /// Pas de dossier de Claude Code : rien à brancher.
    Absent,
}

/// L'état du branchement, d'après les réglages de Claude Code.
pub fn wiring(settings: &Path) -> Wiring {
    if !settings.parent().is_some_and(Path::is_dir) {
        return Wiring::Absent;
    }
    let Ok(raw) = std::fs::read_to_string(settings) else { return Wiring::Unhooked };
    let Ok(value) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else { return Wiring::Unhooked };
    let wired = EVENTS.iter().all(|event| {
        value["hooks"][*event].as_array().is_some_and(|groups| {
            groups.iter().any(|group| group["hooks"].as_array().is_some_and(|hooks| hooks.iter().any(is_ours)))
        })
    });
    if wired { Wiring::Hooked } else { Wiring::Unhooked }
}

/// Vrai pour le programme posé par le paquet (sous /usr) : il sert tel quel, sans copie.
pub fn packaged(exe: &Path) -> bool {
    cfg!(unix) && exe.starts_with("/usr")
}

/// La bulle « Brancher » : ce que fait « pacha install », sans le lancement à
/// l'ouverture de session et sans copier le programme du paquet. `current` est le
/// programme en marche, `installed` l'endroit où le ranger s'il ne vient pas du paquet.
/// Les réglages sont d'abord lus à blanc : s'ils clochent, rien n'est copié ni écrit.
pub fn hookup(current: &Path, installed: &Path, settings: &Path, config: &Path) -> Result<String, String> {
    if wiring(settings) == Wiring::Absent {
        let folder = settings.parent().unwrap_or(settings);
        return Err(format!("pas de dossier de Claude Code ({})", folder.display()));
    }
    let windows = cfg!(windows);
    let exe = if packaged(current) { current } else { installed };
    let setup = Setup { exe: exe.to_path_buf(), settings: settings.to_path_buf(), config: config.to_path_buf(), windows };
    install(&setup, true)?;
    if !packaged(current) {
        place_program(current, installed, windows)?;
    }
    install(&setup, false)?;
    match wiring(settings) {
        Wiring::Hooked => Ok("branché sur Claude Code".into()),
        _ => Err("les réglages de Claude Code n'ont pas gardé les scripts du chat".into()),
    }
}

/// Retire le chat des réglages de Claude Code et remet la barre d'état d'origine.
pub fn uninstall(setup: &Setup) -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let path = &setup.settings;
    if !path.exists() {
        report.push("rien à retirer".into());
        return Ok(report);
    }
    let raw = read(path)?;
    let mut settings = parse(&raw)?;
    let mut changed = false;

    if let Some(Value::Object(hooks)) = settings.get_mut("hooks") {
        let events: Vec<String> = hooks.keys().cloned().collect();
        for event in events {
            let Some(groups) = hooks.get(&event).and_then(Value::as_array).cloned() else { continue };
            let mut kept = Vec::new();
            for group in groups {
                let Some(list) = group.get("hooks").and_then(Value::as_array) else {
                    kept.push(group);
                    continue;
                };
                let others: Vec<Value> = list.iter().filter(|hook| !is_ours(hook)).cloned().collect();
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

    let wrapped = settings.get("statusLine").and_then(|bar| bar.get("command")).and_then(Value::as_str).is_some_and(is_our_bar);
    if wrapped {
        let original = std::fs::read_to_string(setup.original_file()).ok().or_else(|| original_from_backups(path));
        match original {
            Some(original) => {
                settings["statusLine"]["command"] = Value::String(original);
                report.push("barre d'état : commande d'origine remise".into());
                changed = true;
            }
            None => report.push("barre d'état : commande d'origine introuvable ; elle reste enveloppée (et vide)".into()),
        }
    }

    if !changed {
        report.push("rien à retirer".into());
        return Ok(report);
    }
    let backup = backup_name(path, "avant-retrait-pacha");
    std::fs::copy(path, &backup).map_err(|error| format!("{} : {error}", backup.display()))?;
    write_back(path, &raw, &Value::Object(settings))?;
    report.push(format!("scripts d'événement retirés ; sauvegarde : {}", backup.display()));
    let _ = std::fs::remove_file(setup.original_file());
    Ok(report)
}

// ───────────────────────────── le programme lui-même ─────────────────────────────

/// Le voisin d'un fichier : « pacha.exe » → « pacha.ancien.exe ».
fn sibling(path: &Path, label: &str) -> PathBuf {
    match path.extension() {
        Some(extension) => path.with_extension(format!("{label}.{}", extension.to_string_lossy())),
        None => path.with_extension(label),
    }
}

/// Range le programme `current` à l'endroit où les réglages de Claude Code renverront.
/// `windows` : un programme en marche ne s'y remplace pas, il faut d'abord l'écarter.
pub fn place_program(current: &Path, target: &Path, windows: bool) -> Result<Vec<String>, String> {
    if current == target {
        return Ok(vec![format!("déjà en place : {}", target.display())]);
    }
    let folder = target.parent().ok_or("dossier d'installation introuvable")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("{} : {error}", folder.display()))?;
    // Copie à côté puis renommage : un chat en marche garde l'ancien programme jusqu'à son arrêt.
    let temporary = sibling(target, "nouveau");
    let placed = (|| -> Result<(), String> {
        std::fs::copy(current, &temporary).map_err(|error| format!("copie de {} : {error}", current.display()))?;
        let stuck = |error: std::io::Error| format!("{} : {error} (arrêtez le chat avec « pacha stop », puis recommencez)", target.display());
        if windows && target.exists() {
            // Un programme en marche ne peut être ni remplacé ni effacé, mais il se laisse
            // renommer : on l'écarte, il sera retiré à la prochaine mise à jour.
            let old = sibling(target, "ancien");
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

/// Retire le programme installé et celui qu'une mise à jour a écarté. Rend faux s'il n'y
/// avait rien à retirer ; une erreur si le programme est là mais ne se laisse pas retirer.
pub fn remove_program(target: &Path) -> Result<bool, String> {
    let _ = std::fs::remove_file(sibling(target, "ancien"));
    match std::fs::remove_file(target) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("{} : {error}", target.display())),
    }
}
