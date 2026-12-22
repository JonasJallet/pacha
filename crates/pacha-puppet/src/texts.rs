#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "the labels move to the window, reshaped there"
)]

use std::collections::HashMap;

use serde_json::Value;

use crate::builtin::LANGUAGES;

const SOURCE: &str = "fr";

pub struct Texts {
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

fn shipped(code: &str) -> Option<(&'static str, &'static str)> {
    LANGUAGES.iter().find(|(known, _)| *known == code).copied()
}

impl Texts {
    pub fn new(code: &str) -> Texts {
        let (code, file) = shipped(code)
            .or_else(|| shipped(SOURCE))
            .expect("French is shipped");
        Texts::from_file(code, file)
    }

    pub fn from_file(code: &str, file: &str) -> Texts {
        let code = shipped(code).map_or(SOURCE, |(known, _)| known);
        let source = labels(shipped(SOURCE).map_or("", |(_, file)| file));
        Texts {
            code,
            ui: labels(file),
            source,
        }
    }

    pub fn code(&self) -> &str {
        self.code
    }

    pub fn has(&self, key: &str) -> bool {
        self.ui.contains_key(key) || self.source.contains_key(key)
    }

    pub fn get(&self, key: &str) -> String {
        self.ui
            .get(key)
            .or_else(|| self.source.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn fill(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.get(key);
        for (name, value) in vars {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

pub fn languages() -> Vec<(&'static str, String)> {
    LANGUAGES
        .iter()
        .map(|(code, file)| {
            let name = serde_json::from_str::<Value>(file)
                .ok()
                .and_then(|language| language["language"].as_str().map(String::from));
            (*code, name.unwrap_or_else(|| code.to_string()))
        })
        .collect()
}
