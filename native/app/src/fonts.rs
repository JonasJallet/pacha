use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use eframe::epaint::text::Blob;

pub(crate) fn is_font(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some(b"ttcf" | b"\0\x01\0\0" | b"OTTO" | b"true")
    )
}

pub(crate) fn face(bytes: &[u8], index: u32) -> Option<u32> {
    let index = index & 0xFFFF;
    if bytes.get(..4) == Some(b"ttcf") {
        let count = u32::from_be_bytes(bytes.get(8..12)?.try_into().ok()?);
        return (index < count).then_some(index);
    }
    (index == 0).then_some(0)
}

#[cfg(unix)]
struct Mapped {
    pointer: *const u8,
    length: usize,
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "a raw mapping is not Send by itself")]
// SAFETY: the mapping is read-only, owned by this value and unmapped only on drop,
// so any thread may read it.
unsafe impl Send for Mapped {}
#[cfg(unix)]
#[expect(unsafe_code, reason = "a raw mapping is not Sync by itself")]
// SAFETY: nothing writes through the mapping, so shared reads from several threads cannot race.
unsafe impl Sync for Mapped {}

#[cfg(unix)]
impl AsRef<[u8]> for Mapped {
    #[expect(
        unsafe_code,
        reason = "the font bytes are read straight from the mapping"
    )]
    fn as_ref(&self) -> &[u8] {
        // SAFETY: pointer and length come from a successful mmap that stays mapped until drop,
        // which cannot run while self is borrowed. The bytes stay put as long as font files are
        // replaced rather than rewritten in place, which is how packages update them.
        unsafe { std::slice::from_raw_parts(self.pointer, self.length) }
    }
}

#[cfg(unix)]
impl Drop for Mapped {
    #[expect(unsafe_code, reason = "the mapping is given back to the system")]
    fn drop(&mut self) {
        // SAFETY: pointer and length are the ones mmap returned,
        // and this is the only place that unmaps them.
        unsafe {
            libc::munmap(self.pointer as *mut libc::c_void, self.length);
        }
    }
}

#[cfg(unix)]
#[expect(
    unsafe_code,
    reason = "fonts are mapped rather than copied into memory"
)]
fn map(path: &Path) -> Option<Blob> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(path).ok()?;
    let length = usize::try_from(file.metadata().ok()?.len())
        .ok()
        .filter(|length| *length > 0)?;
    // SAFETY: a read-only private mapping of an open file, with a non-zero length and no fixed
    // address, its result checked against MAP_FAILED below.
    let pointer = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        )
    };
    if pointer == libc::MAP_FAILED {
        return None;
    }
    Some(Arc::new(Mapped {
        pointer: pointer as *const u8,
        length,
    }))
}

#[cfg(not(unix))]
fn map(path: &Path) -> Option<Blob> {
    let bytes = std::fs::read(path).ok().filter(|bytes| !bytes.is_empty())?;
    Some(Arc::new(bytes))
}

pub(crate) fn from_path(path: &Path, index: u32) -> Option<(Blob, u32)> {
    let blob = map(path)?;
    let bytes: &[u8] = (*blob).as_ref();
    if !is_font(bytes) {
        return None;
    }
    let index = face(bytes, index)?;
    Some((blob, index))
}

fn candidates() -> Vec<(PathBuf, u32)> {
    if cfg!(target_os = "windows") {
        let fonts = std::env::var_os("WINDIR")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
            .join("Fonts");
        return ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"]
            .iter()
            .map(|name| (fonts.join(name), 0))
            .collect();
    }
    if cfg!(target_os = "macos") {
        return [
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
        ]
        .iter()
        .map(|path| (PathBuf::from(path), 0))
        .collect();
    }
    let Ok(output) = std::process::Command::new("fc-match")
        .args(["-f", "%{file}|%{index}|%{lang}", ":lang=ja"])
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.splitn(3, '|');
    let (Some(file), Some(index), Some(langs)) = (parts.next(), parts.next(), parts.next()) else {
        return Vec::new();
    };
    if !langs.split('|').any(|lang| lang == "ja") {
        return Vec::new();
    }
    vec![(PathBuf::from(file), index.trim().parse().unwrap_or(0))]
}

pub(crate) fn japanese() -> Option<(PathBuf, Blob, u32)> {
    candidates()
        .into_iter()
        .find_map(|(path, index)| from_path(&path, index).map(|(blob, index)| (path, blob, index)))
}

pub(crate) fn install(ctx: &egui::Context) -> Option<PathBuf> {
    let (path, blob, index) = japanese()?;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "japanese".into(),
        Arc::new(egui::FontData::from_blob(blob, index)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("japanese".into());
    }
    ctx.set_fonts(fonts);
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::{face, from_path, is_font, japanese};
    use std::path::Path;

    #[test]
    fn a_missing_file_is_not_a_font() {
        assert!(from_path(Path::new("/nothing/at/all.ttc"), 0).is_none());
    }

    #[test]
    fn a_file_that_is_not_a_font_is_refused() {
        assert!(
            from_path(
                Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
                0
            )
            .is_none()
        );
        assert!(!is_font(b"[package]"));
        assert!(is_font(b"ttcf\0\x02\0\0"));
        assert!(is_font(b"\0\x01\0\0\0\x10"));
        assert!(is_font(b"OTTO\0\x0a"));
    }

    #[test]
    fn the_face_index_stays_in_the_file() {
        let collection = b"ttcf\0\x02\0\0\0\0\0\x02rest";
        assert_eq!(face(collection, 1), Some(1));
        assert_eq!(
            face(collection, (3 << 16) | 1),
            Some(1),
            "the instance of a variable font is ignored"
        );
        assert_eq!(face(collection, 2), None, "two faces: 0 and 1");
        assert_eq!(face(b"ttcf\0\x02", 0), None, "truncated collection");
        let single = b"\0\x01\0\0rest";
        assert_eq!(face(single, 0), Some(0));
        assert_eq!(face(single, 4 << 16), Some(0));
        assert_eq!(face(single, 1), None);
    }

    #[test]
    fn the_system_japanese_font_is_found_if_it_exists() {
        if let Some((path, blob, _index)) = japanese() {
            let bytes: &[u8] = (*blob).as_ref();
            assert!(is_font(bytes), "{}", path.display());
            assert_eq!(
                bytes.len() as u64,
                std::fs::metadata(&path).unwrap().len(),
                "the whole file, no partial copy"
            );
        }
    }
}
