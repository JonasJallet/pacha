use std::collections::HashMap;

use pacha_core::languages;
use serde_json::Value;

pub(crate) struct Texts {
    code: &'static str,
    ui: HashMap<String, String>,
    source: HashMap<String, String>,
}

fn labels(file: &str) -> HashMap<String, String> {
    let Ok(Value::Object(language)) = serde_json::from_str::<Value>(file) else {
        return HashMap::new();
    };
    let Some(Value::Object(ui)) = language.get("ui") else {
        return HashMap::new();
    };
    ui.iter()
        .filter_map(|(key, value)| {
            value
                .as_str()
                .filter(|text| !text.is_empty())
                .map(|text| (key.clone(), text.to_string()))
        })
        .collect()
}

impl Texts {
    pub(crate) fn new(code: &str) -> Texts {
        let file = languages::file(code).or_else(|| languages::file(languages::SOURCE));
        Texts::from_file(code, file.unwrap_or_default())
    }

    fn from_file(code: &str, file: &str) -> Texts {
        let code = languages::ALL
            .into_iter()
            .map(|language| language.code)
            .find(|known| *known == code)
            .unwrap_or(languages::SOURCE);
        let source = labels(languages::file(languages::SOURCE).unwrap_or_default());
        Texts {
            code,
            ui: labels(file),
            source,
        }
    }

    pub(crate) fn code(&self) -> &str {
        self.code
    }

    #[cfg(test)]
    pub(crate) fn has(&self, key: &str) -> bool {
        self.ui.contains_key(key) || self.source.contains_key(key)
    }

    pub(crate) fn get(&self, key: &str) -> String {
        self.ui
            .get(key)
            .or_else(|| self.source.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub(crate) fn fill(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.get(key);
        for (name, value) in vars {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

pub(crate) fn languages() -> Vec<(&'static str, String)> {
    languages::ALL
        .iter()
        .map(|language| {
            let name = serde_json::from_str::<Value>(language.file)
                .ok()
                .and_then(|file| file.get("language")?.as_str().map(String::from));
            (
                language.code,
                name.unwrap_or_else(|| language.code.to_string()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use pacha_puppet::flags;
    use pacha_puppet::tiny_skia::Pixmap;

    use super::{Texts, languages};

    #[test]
    fn one_label_in_each_language() {
        assert_eq!(Texts::new("fr").get("table.quit"), "Quitter");
        assert_eq!(Texts::new("en").get("table.quit"), "Quit");
        assert_eq!(Texts::new("ja").get("table.quit"), "終了");
    }

    #[test]
    fn an_unknown_language_falls_back_to_french() {
        let texts = Texts::new("xx");
        assert_eq!(texts.code(), "fr");
        assert_eq!(texts.get("table.quit"), "Quitter");
    }

    #[test]
    fn a_key_missing_from_a_language_is_said_in_french() {
        let texts = Texts::from_file(
            "ja",
            r#"{"language": "日本語", "ui": {"table.play": "遊ぶ"}}"#,
        );
        assert_eq!(texts.get("table.play"), "遊ぶ");
        assert_eq!(texts.get("table.quit"), "Quitter");
        let broken = Texts::from_file("ja", "{ not json");
        assert_eq!(broken.get("table.quit"), "Quitter");
    }

    #[test]
    fn an_unknown_key_shows_as_is() {
        assert_eq!(Texts::new("en").get("nothing.at.all"), "nothing.at.all");
        assert!(!Texts::new("en").has("nothing.at.all"));
    }

    #[test]
    fn variables_are_filled() {
        assert_eq!(
            Texts::new("fr").fill("table.more", &[("n", "3")]),
            "… et 3 autres"
        );
        assert_eq!(
            Texts::new("ja").fill("table.more", &[("n", "3")]),
            "…ほか3件"
        );
        assert_eq!(
            Texts::new("ja").fill("settings.seconds", &[("n", "5")]),
            "5秒"
        );
        assert_eq!(Texts::new("fr").fill("table.more", &[]), "… et {n} autres");
    }

    #[test]
    fn languages_in_their_order_with_their_own_name() {
        assert_eq!(
            languages(),
            vec![
                ("fr", "Français".to_string()),
                ("en", "English".to_string()),
                ("ja", "日本語".to_string())
            ]
        );
    }

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    sources(&path, found);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    fn argument(rest: &str) -> &str {
        let mut depth = 0u32;
        let end = rest.find(|c| {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth > 0 => depth -= 1,
                ')' | ',' => return depth == 0,
                _ => {}
            }
            false
        });
        rest[..end.unwrap()].trim()
    }

    fn literals(code: &str) -> impl Iterator<Item = &str> {
        code.split('"').skip(1).step_by(2)
    }

    fn lone_literal(code: &str) -> Option<&str> {
        let key = code.trim().strip_prefix('"')?.strip_suffix('"')?;
        (!key.contains('"')).then_some(key)
    }

    fn branches(condition: &str) -> Option<Vec<&str>> {
        condition
            .split(['{', '}'])
            .skip(1)
            .step_by(2)
            .map(lone_literal)
            .collect()
    }

    fn asked_in(source: &str) -> (Vec<&str>, Vec<&str>) {
        let (mut keys, mut unread) = (Vec::new(), Vec::new());
        for (index, name) in source.match_indices("texts") {
            let call = source[index + name.len()..].trim_start();
            let Some(rest) = call
                .strip_prefix(".get(")
                .or_else(|| call.strip_prefix(".fill("))
            else {
                continue;
            };
            let given = argument(rest.trim_start());
            if given.starts_with('"') {
                keys.extend(literals(given));
            } else if let Some(found) = branches(given).filter(|_| given.starts_with("if ")) {
                keys.extend(found);
            } else {
                unread.push(given);
            }
        }
        for (index, name) in source.match_indices("part(") {
            let before = source[..index].chars().next_back();
            if before.is_some_and(|c| c == '.' || c == '_' || c.is_alphanumeric()) {
                continue;
            }
            let given = argument(source[index + name.len()..].trim_start());
            match lone_literal(given) {
                Some(key) => keys.push(key),
                None => unread.push(given),
            }
        }
        (keys, unread)
    }

    #[test]
    fn every_key_the_window_asks_for_exists() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let french = Texts::new("fr");
        let mut files = Vec::new();
        sources(&folder, &mut files);
        let (mut asked, mut unread) = (Vec::new(), Vec::new());
        for path in files {
            let source = std::fs::read_to_string(&path).unwrap();
            let file = path.strip_prefix(&folder).unwrap().display().to_string();
            let code = source
                .split_once("\nmod tests {")
                .map_or(source.as_str(), |(code, _)| code);
            let (keys, forms) = asked_in(code);
            asked.extend(keys.into_iter().map(|key| (file.clone(), key.to_string())));
            unread.extend(forms.into_iter().map(String::from));
        }
        assert!(asked.len() >= 40, "only {} keys found", asked.len());
        let missing: Vec<_> = asked.iter().filter(|(_, key)| !french.has(key)).collect();
        assert!(missing.is_empty(), "keys missing from fr.json: {missing:?}");
        unread.sort();
        assert_eq!(
            unread,
            [
                r#"&format!("coat.{id}")"#,
                r#"&format!("pattern.{}", pattern.id())"#,
                r#"&format!("theme.{}", theme.id())"#,
                "label",
                "label",
            ],
            "a key this test cannot read"
        );
        for label in ["quota.5h", "quota.7d"] {
            assert!(
                asked.iter().any(|(_, key)| key == label),
                "{label} is no longer read"
            );
        }
    }

    fn at(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
        let pixel = pixmap.pixel(x, y).unwrap().demultiply();
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha())
    }

    #[test]
    fn every_language_has_its_round_flag() {
        for (code, _) in languages() {
            let pixmap = flags::flag(code, 60).unwrap_or_else(|| panic!("no flag for {code}"));
            assert_eq!((pixmap.width(), pixmap.height()), (60, 60));
            assert_eq!(
                at(&pixmap, 1, 1).3,
                0,
                "{code}: round, the corner stays empty"
            );
            assert_eq!(at(&pixmap, 30, 30).3, 255, "{code}: solid in the center");
        }
        assert!(flags::flag("xx", 60).is_none());
    }

    #[test]
    fn every_language_file_is_in_the_list() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/languages");
        let mut files: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        files.sort();
        let mut listed: Vec<&str> = pacha_core::languages::ALL
            .iter()
            .map(|language| language.code)
            .collect();
        listed.sort_unstable();
        assert_eq!(files, listed);
    }
}
