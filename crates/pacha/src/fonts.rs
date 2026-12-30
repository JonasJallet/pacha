use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use eframe::epaint::text::{Blob, FontTweak, VariationCoords};

pub(crate) const MEDIUM: &str = "medium";
pub(crate) const BOLD: &str = "bold";
const WEIGHTS: [(&str, f32); 2] = [(MEDIUM, 500.0), (BOLD, 700.0)];
const FIRST_EMOJI_FONT: &str = "NotoEmoji-Regular";

fn is_font(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some(b"ttcf" | b"\0\x01\0\0" | b"OTTO" | b"true")
    )
}

fn face(bytes: &[u8], index: u32) -> Option<u32> {
    let index = index & 0xFFFF;
    if bytes.get(..4) == Some(b"ttcf") {
        let count = u32::from_be_bytes(bytes.get(8..12)?.try_into().ok()?);
        return (index < count).then_some(index);
    }
    (index == 0).then_some(0)
}

fn map(path: &Path) -> Option<Blob> {
    #[cfg(unix)]
    if let Some(mapped) = crate::platform::map_file(path) {
        return Some(Arc::new(mapped));
    }
    let bytes = std::fs::read(path).ok().filter(|bytes| !bytes.is_empty())?;
    Some(Arc::new(bytes))
}

fn from_path(path: &Path, index: u32) -> Option<(Blob, u32)> {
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
    matched(":lang=ja")
        .filter(|(_, langs)| langs.split('|').any(|lang| lang == "ja"))
        .map(|(found, _)| found)
        .into_iter()
        .collect()
}

fn matched(wanted: &str) -> Option<((PathBuf, u32), String)> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}|%{index}|%{lang}", wanted])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.splitn(3, '|');
    let (file, index, langs) = (parts.next()?, parts.next()?, parts.next()?);
    let found = (PathBuf::from(file), index.trim().parse().unwrap_or(0));
    Some((found, langs.to_owned()))
}

fn heavy_candidate() -> Option<(PathBuf, u32)> {
    if cfg!(target_os = "windows") {
        let fonts = std::env::var_os("WINDIR")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
            .join("Fonts");
        return Some((fonts.join("segoeuib.ttf"), 0));
    }
    if cfg!(target_os = "macos") {
        return Some((PathBuf::from("/System/Library/Fonts/SFNS.ttf"), 0));
    }
    matched("Ubuntu:bold").map(|(found, _)| found)
}

fn heavy() -> Option<(Blob, u32)> {
    let (path, index) = heavy_candidate()?;
    from_path(&path, index)
}

pub(crate) fn japanese() -> Option<(PathBuf, Blob, u32)> {
    candidates()
        .into_iter()
        .find_map(|(path, index)| from_path(&path, index).map(|(blob, index)| (path, blob, index)))
}

fn with_weights(
    mut fonts: egui::FontDefinitions,
    blob: &Blob,
    index: u32,
) -> egui::FontDefinitions {
    let others = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (name, weight) in WEIGHTS {
        let mut face = egui::FontData::from_blob(blob.clone(), index);
        let varies = face
            .variation_axes()
            .iter()
            .any(|axis| axis.tag.to_be_bytes() == *b"wght");
        if varies {
            face = face.tweak(FontTweak {
                coords: VariationCoords::new([(b"wght", weight)]),
                ..FontTweak::default()
            });
        } else if name != BOLD {
            continue;
        }
        fonts.font_data.insert(name.into(), Arc::new(face));
        let faces = std::iter::once(name.to_owned()).chain(others.iter().cloned());
        fonts
            .families
            .insert(egui::FontFamily::Name(name.into()), faces.collect());
    }
    fonts
}

fn with_japanese(blob: Blob, index: u32) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "japanese".into(),
        Arc::new(egui::FontData::from_blob(blob, index)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let faces = fonts.families.entry(family).or_default();
        let place = faces
            .iter()
            .position(|name| name == FIRST_EMOJI_FONT)
            .unwrap_or(faces.len());
        faces.insert(place, "japanese".into());
    }
    fonts
}

pub(crate) fn install(ctx: &egui::Context) -> Option<PathBuf> {
    let (path, fonts) = match japanese() {
        Some((path, blob, index)) => (Some(path), with_japanese(blob, index)),
        None => (None, egui::FontDefinitions::default()),
    };
    let fonts = match heavy() {
        Some((blob, index)) => with_weights(fonts, &blob, index),
        None => fonts,
    };
    ctx.set_fonts(fonts);
    path
}

#[cfg(test)]
mod tests {
    use super::{face, from_path, is_font, japanese, with_japanese};
    use eframe::egui::{FontDefinitions, FontFamily, FontId};
    use eframe::epaint::text::{Fonts, TextOptions};
    use std::path::Path;
    use std::sync::Arc;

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

    #[cfg(unix)]
    #[test]
    fn a_font_that_others_than_root_can_change_is_copied() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let folder = std::env::temp_dir().join(format!("pacha-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("mine.ttf");
        let font = b"\0\x01\0\0 and the rest of the face";
        std::fs::write(&path, font).unwrap();
        let run_by_root = std::fs::metadata(&path).unwrap().uid() == 0;
        for (mode, mapped) in [(0o644, run_by_root), (0o666, false)] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(
                crate::platform::map_file(&path).is_some(),
                mapped,
                "{mode:o}: its bytes could change under the program"
            );
            let (blob, index) = from_path(&path, 0).expect("the copy of the font");
            assert_eq!(((*blob).as_ref(), index), (font.as_slice(), 0), "{mode:o}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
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

    #[test]
    fn an_emoji_has_a_drawing_on_the_card_and_on_its_buttons() {
        let found = japanese().map(|(_, blob, index)| with_japanese(blob, index));
        for definitions in [Some(FontDefinitions::default()), found]
            .into_iter()
            .flatten()
        {
            let mut fonts = Fonts::new(TextOptions::default(), definitions);
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                let font = FontId::new(13.5, family);
                for emoji in ['✅', '❤', '👍', '👨', '💻'] {
                    assert!(fonts.has_glyph(&font, emoji), "{emoji} in {font:?}");
                }
            }
        }
    }

    #[test]
    fn the_emoji_fonts_draw_only_what_no_other_font_draws() {
        let fonts = with_japanese(Arc::new(*b"\0\x01\0\0"), 0);
        let shared = [
            "Ubuntu-Light",
            "egui-icons",
            "japanese",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ];
        assert_eq!(fonts.families[&FontFamily::Proportional], shared);
        let (first, others) = fonts.families[&FontFamily::Monospace]
            .split_first()
            .unwrap();
        assert_eq!(
            (first.as_str(), others),
            ("Hack", &shared.map(String::from)[..])
        );
    }
}
