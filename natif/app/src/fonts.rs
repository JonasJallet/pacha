//! La police japonaise du système, en secours de celle d'egui (qui n'a ni kanji ni kana) :
//! sans elle, le japonais — l'interface en japonais, ou un titre de session japonais en
//! français — s'affiche en carrés vides.
//!
//! Une telle police pèse 15 à 20 Mo : sous Unix, le fichier est projeté en mémoire
//! (`mmap`), pas lu ; seules les pages des caractères dessinés sont chargées, et elles sont
//! partagées avec les autres programmes qui l'utilisent.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use eframe::epaint::text::Blob;

/// Vrai si ces octets commencent comme une police : collection (`ttcf`), TrueType ou OpenType.
pub fn is_font(bytes: &[u8]) -> bool {
    matches!(bytes.get(..4), Some(b"ttcf" | b"\0\x01\0\0" | b"OTTO" | b"true"))
}

/// La face à lire dans le fichier : fontconfig met l'instance d'une police variable dans les
/// bits hauts de son numéro (on les ôte) ; une collection (`ttcf`) dit combien elle en a, une
/// police seule n'en a qu'une. Rien si le numéro n'y est pas : egui paniquerait.
pub fn face(bytes: &[u8], index: u32) -> Option<u32> {
    let index = index & 0xFFFF;
    if bytes.get(..4) == Some(b"ttcf") {
        let count = u32::from_be_bytes(bytes.get(8..12)?.try_into().ok()?);
        return (index < count).then_some(index);
    }
    (index == 0).then_some(0)
}

/// Un fichier projeté en mémoire, en lecture seule ; rendu au système quand plus rien ne le tient.
#[cfg(unix)]
struct Mapped {
    pointer: *const u8,
    length: usize,
}

// SAFETY : la projection est en lecture seule et privée ; personne ne l'écrit, elle peut être
// lue de plusieurs fils à la fois.
#[cfg(unix)]
unsafe impl Send for Mapped {}
#[cfg(unix)]
unsafe impl Sync for Mapped {}

#[cfg(unix)]
impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        // SAFETY : `pointer` vient d'un mmap réussi de `length` octets, valide jusqu'au munmap de Drop.
        unsafe { std::slice::from_raw_parts(self.pointer, self.length) }
    }
}

#[cfg(unix)]
impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY : la projection faite dans `map`, rendue une seule fois.
        unsafe {
            libc::munmap(self.pointer as *mut libc::c_void, self.length);
        }
    }
}

/// Le fichier, projeté en mémoire ; rien s'il est absent, vide ou illisible.
#[cfg(unix)]
fn map(path: &Path) -> Option<Blob> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(path).ok()?;
    let length = usize::try_from(file.metadata().ok()?.len()).ok().filter(|length| *length > 0)?;
    // SAFETY : projection en lecture seule d'un fichier ouvert, sur toute sa longueur ; le
    // descripteur peut être fermé ensuite, la projection reste. Un fichier raccourci sur place
    // pendant que le chat tourne (copié par-dessus, pas remplacé) le tuerait (SIGBUS) à la
    // lecture d'une page disparue ; les paquets, eux, remplacent les fichiers par renommage.
    let pointer = unsafe { libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0) };
    if pointer == libc::MAP_FAILED {
        return None;
    }
    Some(Arc::new(Mapped { pointer: pointer as *const u8, length }))
}

/// Ailleurs, le fichier lu en entier.
#[cfg(not(unix))]
fn map(path: &Path) -> Option<Blob> {
    let bytes = std::fs::read(path).ok().filter(|bytes| !bytes.is_empty())?;
    Some(Arc::new(bytes))
}

/// Une police lue (ou projetée) depuis `path`, et sa face `index` ; rien si ce n'en est pas
/// une, ou si la face n'y est pas.
pub fn from_path(path: &Path, index: u32) -> Option<(Blob, u32)> {
    let blob = map(path)?;
    let bytes: &[u8] = (*blob).as_ref();
    if !is_font(bytes) {
        return None;
    }
    let index = face(bytes, index)?;
    Some((blob, index))
}

/// Où chercher une police japonaise : sous Linux, celle que fontconfig donne pour le
/// japonais, si elle le couvre vraiment ; sous Windows et macOS, celles du système.
fn candidates() -> Vec<(PathBuf, u32)> {
    if cfg!(target_os = "windows") {
        let fonts = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("Fonts");
        return ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"].iter().map(|name| (fonts.join(name), 0)).collect();
    }
    if cfg!(target_os = "macos") {
        return ["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc"]
            .iter()
            .map(|path| (PathBuf::from(path), 0))
            .collect();
    }
    // « fichier|face|langues » ; fontconfig rend toujours une police, même sans japonais.
    let Ok(output) = std::process::Command::new("fc-match").args(["-f", "%{file}|%{index}|%{lang}", ":lang=ja"]).output() else { return Vec::new() };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.splitn(3, '|');
    let (Some(file), Some(index), Some(langs)) = (parts.next(), parts.next(), parts.next()) else { return Vec::new() };
    if !langs.split('|').any(|lang| lang == "ja") {
        return Vec::new();
    }
    vec![(PathBuf::from(file), index.trim().parse().unwrap_or(0))]
}

/// La police japonaise du système : son chemin, ses octets et sa face ; rien si aucune.
pub fn japanese() -> Option<(PathBuf, Blob, u32)> {
    candidates().into_iter().find_map(|(path, index)| from_path(&path, index).map(|(blob, index)| (path, blob, index)))
}

/// Ajoute la police japonaise du système en dernier secours des polices d'egui (les siennes
/// d'abord : le latin ne change pas). Rend son chemin, ou rien s'il n'y en a pas.
pub fn install(ctx: &egui::Context) -> Option<PathBuf> {
    let (path, blob, index) = japanese()?;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("japonais".into(), Arc::new(egui::FontData::from_blob(blob, index)));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push("japonais".into());
    }
    ctx.set_fonts(fonts);
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::{face, from_path, is_font, japanese};
    use std::path::Path;

    #[test]
    fn un_fichier_absent_n_est_pas_une_police() {
        assert!(from_path(Path::new("/rien/du/tout.ttc"), 0).is_none());
    }

    #[test]
    fn un_fichier_qui_n_est_pas_une_police_est_refuse() {
        assert!(from_path(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")), 0).is_none());
        assert!(!is_font(b"[package]"));
        assert!(is_font(b"ttcf\0\x02\0\0"));
        assert!(is_font(b"\0\x01\0\0\0\x10"));
        assert!(is_font(b"OTTO\0\x0a"));
    }

    /// fontconfig met l'instance d'une police variable dans les bits hauts du numéro de
    /// face ; un numéro hors du fichier ferait paniquer egui à la première image.
    #[test]
    fn le_numero_de_face_reste_dans_le_fichier() {
        let collection = b"ttcf\0\x02\0\0\0\0\0\x02rest";
        assert_eq!(face(collection, 1), Some(1));
        assert_eq!(face(collection, (3 << 16) | 1), Some(1), "l'instance d'une police variable est ignorée");
        assert_eq!(face(collection, 2), None, "deux faces : 0 et 1");
        assert_eq!(face(b"ttcf\0\x02", 0), None, "collection tronquée");
        let single = b"\0\x01\0\0rest";
        assert_eq!(face(single, 0), Some(0));
        assert_eq!(face(single, 4 << 16), Some(0));
        assert_eq!(face(single, 1), None);
    }

    /// Sur une machine qui a une police japonaise (celle de Jonas : Noto Sans CJK), elle est
    /// trouvée et lisible ; sans, rien, sans erreur.
    #[test]
    fn la_police_japonaise_du_systeme_se_trouve_si_elle_existe() {
        if let Some((path, blob, _index)) = japanese() {
            let bytes: &[u8] = (*blob).as_ref();
            assert!(is_font(bytes), "{}", path.display());
            assert_eq!(bytes.len() as u64, std::fs::metadata(&path).unwrap().len(), "tout le fichier, sans copie partielle");
        }
    }
}
