#[derive(Debug, Clone, Copy)]
pub struct Language {
    pub code: &'static str,
    pub file: &'static str,
}

pub const ALL: [Language; 3] = [
    Language {
        code: "fr",
        file: include_str!("../../../data/languages/fr.json"),
    },
    Language {
        code: "en",
        file: include_str!("../../../data/languages/en.json"),
    },
    Language {
        code: "ja",
        file: include_str!("../../../data/languages/ja.json"),
    },
];

pub const SOURCE: &str = "fr";

pub fn file(code: &str) -> Option<&'static str> {
    ALL.into_iter()
        .find(|language| language.code == code)
        .map(|language| language.file)
}

pub fn is_choice(value: &str) -> bool {
    value == "auto" || file(value).is_some()
}
