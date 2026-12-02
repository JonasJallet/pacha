//! `pacha hook` : le script d'événement de Claude Code.
//!
//! Claude Code le lance à chaque événement de session et lui donne l'événement (du
//! JSON) sur l'entrée standard. Il le dépose tel quel dans le dossier des événements,
//! d'un seul geste, puis rend la main : rien n'est analysé ici, rien n'est affiché, et
//! il ne fait jamais échouer Claude Code.
use std::io::Read;

use pacha_lib::desk::{Paths, write_text};

/// Au-delà, le message est coupé (le chat le signale comme tronqué).
const MAX_CHARS: usize = 250_000;
/// Si le chat ne lit plus, on cesse d'empiler au-delà de ce nombre d'événements.
const MAX_PENDING: usize = 300;

pub fn run(paths: &Paths) {
    let events = paths.runtime.join("events");
    // Le dossier n'existe que si le chat a déjà tourné dans cette session du bureau.
    if !events.is_dir() {
        return;
    }
    // Là où ce dossier survit à la session (macOS, Windows), il survit aussi au chat :
    // on n'y dépose rien si aucun chat ne tourne pour le lire.
    if !paths.volatile && !paths.running() {
        return;
    }
    let pending = std::fs::read_dir(&events)
        .map(|entries| entries.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".json")).count())
        .unwrap_or(0);
    if pending >= MAX_PENDING {
        let _ = std::fs::File::create(paths.runtime.join("overflow"));
        return;
    }
    let mut bytes = Vec::new();
    if std::io::stdin().take(4 * MAX_CHARS as u64).read_to_end(&mut bytes).is_err() || bytes.is_empty() {
        return;
    }
    let text = String::from_utf8_lossy(&bytes);
    let payload: String = text.chars().take(MAX_CHARS).collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let name = events.join(format!("{}-{stamp}.json", std::process::id()));
    let _ = write_text(&name.to_string_lossy(), &payload);
}
