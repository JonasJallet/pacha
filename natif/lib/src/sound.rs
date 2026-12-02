//! Les sons du chat (`data/sons`, fabriqués par `tools/sons.py`) : la lecture est
//! confiée au système, pour ne garder ni carte son ouverte ni fil au repos. Ici, ce qui
//! se décide sans rien jouer : quel lecteur, avec quels arguments, à quel volume.
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::builtin;

/// Un lecteur du système. `Custom` : celui d'un essai (variable `PACHA_SOUND_PLAYER`),
/// appelé avec le fichier et le volume (0 à 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reader {
    PwPlay,
    Paplay,
    Afplay,
    Custom(PathBuf),
}

impl Reader {
    pub fn name(&self) -> String {
        match self {
            Reader::PwPlay => "pw-play".into(),
            Reader::Paplay => "paplay".into(),
            Reader::Afplay => "afplay".into(),
            Reader::Custom(path) => path.display().to_string(),
        }
    }
}

/// Le lecteur à utiliser. `has` dit si un programme de ce nom est disponible. Sous
/// Windows, aucun : le programme y joue lui-même (`PlaySound`).
pub fn pick(custom: Option<PathBuf>, has: impl Fn(&str) -> bool) -> Option<Reader> {
    if let Some(custom) = custom {
        return Some(Reader::Custom(custom));
    }
    if cfg!(windows) {
        None
    } else if cfg!(target_os = "macos") {
        Some(Reader::Afplay)
    } else if has("pw-play") {
        Some(Reader::PwPlay)
    } else if has("paplay") {
        Some(Reader::Paplay)
    } else {
        None
    }
}

/// Vrai si un exécutable de ce nom est dans l'un des dossiers de `PATH`.
pub fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|folder| folder.join(name).is_file()))
}

/// Le programme et ses arguments pour jouer `file` à `volume` (0 à 100).
pub fn command(reader: &Reader, file: &Path, volume: u8) -> (OsString, Vec<OsString>) {
    let volume = volume.min(100);
    let fraction = format!("{:.2}", f64::from(volume) / 100.0);
    let file = file.as_os_str().to_os_string();
    match reader {
        Reader::PwPlay => ("pw-play".into(), vec![format!("--volume={fraction}").into(), file]),
        Reader::Paplay => ("paplay".into(), vec![format!("--volume={}", u32::from(volume) * 65536 / 100).into(), file]),
        Reader::Afplay => ("afplay".into(), vec!["-v".into(), fraction.into(), file]),
        Reader::Custom(path) => (path.clone().into_os_string(), vec![file, fraction.into()]),
    }
}

/// Les morceaux d'un WAV : (nom, début, fin) de chacun, dans les limites du fichier.
fn chunks(wav: &[u8]) -> Vec<(&[u8], usize, usize)> {
    let mut found = Vec::new();
    if wav.len() < 12 || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return found;
    }
    let mut at = 12;
    while at + 8 <= wav.len() {
        let size = u32::from_le_bytes([wav[at + 4], wav[at + 5], wav[at + 6], wav[at + 7]]) as usize;
        let start = at + 8;
        found.push((&wav[at..at + 4], start, start.saturating_add(size).min(wav.len())));
        at = start.saturating_add(size).saturating_add(size & 1);
    }
    found
}

/// La durée d'un WAV, d'après son en-tête ; rien si ce n'en est pas un.
pub fn duration(wav: &[u8]) -> Option<Duration> {
    let parts = chunks(wav);
    let (_, format, format_end) = parts.iter().find(|(name, _, _)| *name == b"fmt ")?;
    if format_end - format < 12 {
        return None;
    }
    let rate = u32::from_le_bytes(wav[format + 8..format + 12].try_into().ok()?);
    let (_, start, end) = parts.iter().find(|(name, _, _)| *name == b"data")?;
    (rate > 0).then(|| Duration::from_secs_f64((end - start) as f64 / f64::from(rate)))
}

/// Le même WAV (PCM 16 bits), échantillons ramenés à `volume` (0 à 100). Ce qui n'est pas
/// un WAV lisible est rendu tel quel.
pub fn scaled(wav: &[u8], volume: u8) -> Vec<u8> {
    let mut out = wav.to_vec();
    let volume = i32::from(volume.min(100));
    if volume == 100 {
        return out;
    }
    if let Some((_, start, end)) = chunks(wav).into_iter().find(|(name, _, _)| *name == b"data") {
        for pair in out[start..end].chunks_exact_mut(2) {
            let sample = i32::from(i16::from_le_bytes([pair[0], pair[1]]));
            pair.copy_from_slice(&((sample * volume / 100) as i16).to_le_bytes());
        }
    }
    out
}

/// Le fichier du son `name` dans `folder`, écrit s'il manque ou diffère du son embarqué
/// (un son refait garde souvent la même taille : on compare le contenu).
pub fn ensure(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let (_, bytes) = builtin::SOUNDS
        .iter()
        .find(|(known, _)| *known == name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("son inconnu : {name}")))?;
    let file = folder.join(format!("{name}.wav"));
    if std::fs::read(&file).is_ok_and(|copy| copy == *bytes) {
        return Ok(file);
    }
    std::fs::create_dir_all(folder)?;
    // Écrit à côté puis renommé : un lecteur ne lit jamais un fichier à moitié écrit.
    let partial = folder.join(format!(".{name}.wav.{}", std::process::id()));
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, &file)?;
    Ok(file)
}
