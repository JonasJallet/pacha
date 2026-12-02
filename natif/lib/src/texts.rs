//! Les libellés de la fenêtre dans la langue du chat : la partie « ui » des fichiers de
//! langue (data/langues/<code>.json), embarqués (`builtin::LANGUAGES`). Une clé se cherche
//! dans la langue, puis en français (la langue source), puis se montre telle quelle :
//! jamais d'erreur, jamais de libellé vide.
use std::collections::HashMap;

use serde_json::Value;

use crate::builtin::LANGUAGES;

/// La langue source : celle dont toutes les autres reprennent les clés.
const SOURCE: &str = "fr";

pub struct Texts {
    code: &'static str,
    ui: HashMap<String, String>,
    source: HashMap<String, String>,
}

/// Les libellés « ui » d'un fichier de langue ; rien s'il est illisible.
fn labels(file: &str) -> HashMap<String, String> {
    let Ok(Value::Object(language)) = serde_json::from_str::<Value>(file) else { return HashMap::new() };
    let Some(Value::Object(ui)) = language.get("ui") else { return HashMap::new() };
    ui.iter().filter_map(|(key, value)| value.as_str().filter(|text| !text.is_empty()).map(|text| (key.clone(), text.to_string()))).collect()
}

fn shipped(code: &str) -> Option<(&'static str, &'static str)> {
    LANGUAGES.iter().find(|(known, _)| *known == code).copied()
}

impl Texts {
    /// Les libellés d'une langue livrée ; une langue inconnue vaut le français.
    pub fn new(code: &str) -> Texts {
        let (code, file) = shipped(code).or_else(|| shipped(SOURCE)).expect("le français est livré");
        Texts::from_file(code, file)
    }

    /// Les libellés tirés d'un fichier de langue donné (`code` : sa langue), le français dessous.
    pub fn from_file(code: &str, file: &str) -> Texts {
        let code = shipped(code).map_or(SOURCE, |(known, _)| known);
        let source = labels(shipped(SOURCE).map_or("", |(_, file)| file));
        Texts { code, ui: labels(file), source }
    }

    /// Le code de la langue (« fr », « en », « ja »).
    pub fn code(&self) -> &str {
        self.code
    }

    /// Vrai si la clé a un libellé, dans la langue ou en français.
    pub fn has(&self, key: &str) -> bool {
        self.ui.contains_key(key) || self.source.contains_key(key)
    }

    /// Le libellé d'une clé : dans la langue, sinon en français, sinon la clé elle-même.
    pub fn get(&self, key: &str) -> String {
        self.ui.get(key).or_else(|| self.source.get(key)).cloned().unwrap_or_else(|| key.to_string())
    }

    /// Le libellé, ses {variables} remplacées ; une variable non donnée reste telle quelle.
    pub fn fill(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.get(key);
        for (name, value) in vars {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

/// Les langues livrées, dans leur ordre (le français d'abord), chacune avec son nom écrit
/// dans la langue même (« Français », « English », « 日本語 »).
pub fn languages() -> Vec<(&'static str, String)> {
    LANGUAGES
        .iter()
        .map(|(code, file)| {
            let name = serde_json::from_str::<Value>(file).ok().and_then(|language| language["language"].as_str().map(String::from));
            (*code, name.unwrap_or_else(|| code.to_string()))
        })
        .collect()
}
