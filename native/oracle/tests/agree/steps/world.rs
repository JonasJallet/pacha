use super::step::Step;
use crate::settings::{defaults, format, phrases};
use pacha_core::engine::{BubbleClose, EnvironmentChange};
use pacha_core::settings::{merge_phrases, merge_settings};
use pacha_core::time::Millis;
use pacha_oracle::Draw;
use serde_json::{Map, Value, json};

const TONE_GROUPS: [&str; 2] = ["polite", "sober"];

const PLAIN_GROUPS: [&str; 3] = ["labels", "reasons", "buttons"];

const SETTING_RANGES: [(&str, u32, u32); 14] = [
    ("settleMs", 0, 2000),
    ("gapMs", 0, 3000),
    ("bubbleMs", 500, 10_000),
    ("bubbleMsPerChar", 0, 100),
    ("bubbleMaxMs", 500, 20_000),
    ("stickyMaxMs", 1000, 90_000),
    ("requestWaitMs", 1000, 600_000),
    ("decisionResultMs", 0, 3000),
    ("staleMs", 1000, 1_200_000),
    ("doneRestMs", 1000, 2_400_000),
    ("forgottenMs", 60_000, 7_200_000),
    ("forgottenGapMs", 0, 3_600_000),
    ("quotaHigh", 40, 100),
    ("contextHigh", 40, 100),
];

const SETTING_TONES: [&str; 4] = ["polite", "sober", "labels", "zz"];

const PIECES: [&str; 14] = [
    "{name}",
    "{n}",
    "{reason}",
    "{inconnu}",
    "{duration}",
    "{time}",
    "{pct}",
    "🐱",
    "👍🏽",
    "\u{a0}",
    "\u{3000}",
    "\u{2028}",
    " ",
    "{tool}",
];

const FORMAT_WORDS: [(&str, &[&str]); 7] = [
    ("now", &["à l'instant 🐱", "", "now"]),
    ("minutes", &["{m} min", "{m}′", "{m} 🐾", "{mm}{m}"]),
    ("hours", &["{h} h {mm}", "{h}:{mm}", "{h} 🐱 {mm}"]),
    ("dayHours", &["{d} j {h} h", "{d}d{h}h"]),
    ("days", &["{d} j", "{d} 🌙"]),
    ("list", &[", ", " · ", "、", " 🐱 ", ""]),
    ("detail", &[": ", " — ", " 🐾 ", ""]),
];

const QUOTES: [[&str; 2]; 4] = [
    ["🐱 ", " 🐾"],
    ["«\u{a0}", "\u{a0}»"],
    ["👉", "👈"],
    ["", ""],
];

pub(crate) struct Library {
    pub(super) defaults: Map<String, Value>,
    phrases: Map<String, Value>,
    pub(super) format: Map<String, Value>,
    keys: Vec<String>,
}

impl Library {
    pub(crate) fn shipped() -> Library {
        let phrases = phrases();
        let keys = phrases
            .get("sober")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |group| group.keys().cloned().collect());
        Library {
            defaults: defaults(),
            phrases,
            format: format(),
            keys,
        }
    }

    pub(crate) fn keys(&self) -> &[String] {
        &self.keys
    }
}

pub(crate) struct Tables {
    pub(crate) settings: Map<String, Value>,
    pub(crate) phrases: Map<String, Value>,
    pub(crate) format: Map<String, Value>,
}

pub(crate) fn draw_world(draw: &mut Draw, library: &Library) -> Tables {
    let settings = draw_settings(draw, &library.defaults);
    let phrases = draw_phrases(draw, library);
    let format = draw_format(draw, &library.format);
    Tables {
        settings,
        phrases,
        format,
    }
}

fn ranged(draw: &mut Draw, low: u32, high: u32) -> u32 {
    low + draw.below(high - low + 1)
}

fn delays(draw: &mut Draw) -> Value {
    let mut list: Vec<u32> = (0..draw.below(5))
        .map(|_| ranged(draw, 1000, 600_000))
        .collect();
    if draw.chance(50) {
        list.sort_unstable();
    }
    json!(list)
}

fn steps(draw: &mut Draw) -> Value {
    let list: Vec<u32> = (0..draw.below(5)).map(|_| ranged(draw, 1, 100)).collect();
    json!(list)
}

pub(super) fn draw_settings(draw: &mut Draw, defaults: &Map<String, Value>) -> Map<String, Value> {
    let mut user = Map::new();
    for (key, low, high) in SETTING_RANGES {
        if draw.chance(70) {
            user.insert(key.to_owned(), json!(ranged(draw, low, high)));
        }
    }
    if draw.chance(80) {
        user.insert("tone".to_owned(), json!(*draw.pick(&SETTING_TONES)));
    }
    if draw.chance(70) {
        let remind = json!({
            "permission": delays(draw),
            "question": delays(draw),
            "failed": delays(draw),
        });
        user.insert("remind".to_owned(), remind);
    }
    if draw.chance(60) {
        let quota_steps = json!({"fiveHour": steps(draw), "sevenDay": steps(draw)});
        user.insert("quotaSteps".to_owned(), quota_steps);
    }
    if draw.chance(60) {
        user.insert("contextSteps".to_owned(), steps(draw));
    }
    merge_settings(defaults, &Value::Object(user))
}

pub(super) fn retouched_text(draw: &mut Draw) -> String {
    let mut text = String::new();
    for _ in 0..=draw.below(4) {
        if draw.chance(50) {
            text.push_str(draw.pick(&PIECES));
        } else {
            text.push_str(&draw.text(8));
        }
    }
    text
}

fn not_text(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => Value::Null,
        1 => json!(draw.below(10)),
        2 => json!(true),
        3 => json!([]),
        4 => json!({"a": "b"}),
        _ => json!(2.5),
    }
}

fn tone_item(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => json!(""),
        1 => json!("  "),
        2 => not_text(draw),
        _ => json!(retouched_text(draw)),
    }
}

fn tone_value(draw: &mut Draw) -> Value {
    match draw.below(5) {
        0 | 1 => json!(retouched_text(draw)),
        2 | 3 => Value::Array((0..draw.below(4)).map(|_| tone_item(draw)).collect()),
        _ => not_text(draw),
    }
}

fn group_mut<'a>(
    phrases: &'a mut Map<String, Value>,
    group: &str,
) -> Option<&'a mut Map<String, Value>> {
    phrases.get_mut(group).and_then(Value::as_object_mut)
}

pub(super) fn draw_phrases(draw: &mut Draw, library: &Library) -> Map<String, Value> {
    let mut base = library.phrases.clone();
    for key in &library.keys {
        match draw.below(100) {
            0..7 => {
                for group in TONE_GROUPS {
                    if let Some(entries) = group_mut(&mut base, group) {
                        entries.shift_remove(key);
                    }
                }
            }
            7..12 => {
                if let Some(entries) = group_mut(&mut base, "polite") {
                    entries.shift_remove(key);
                }
            }
            12..32 => {
                let group = if draw.chance(50) { "polite" } else { "sober" };
                let value = tone_value(draw);
                if let Some(entries) = group_mut(&mut base, group) {
                    entries.insert(key.clone(), value);
                }
            }
            _ => {}
        }
    }
    for group in PLAIN_GROUPS {
        let names: Vec<String> = base
            .get(group)
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |entries| entries.keys().cloned().collect());
        let empty = if group == "buttons" { 35 } else { 15 };
        for name in names {
            let value = match draw.below(100) {
                chosen if chosen < empty => json!(""),
                chosen if chosen < empty + 10 => json!(retouched_text(draw)),
                _ => continue,
            };
            if let Some(entries) = group_mut(&mut base, group) {
                entries.insert(name, value);
            }
        }
    }
    let user = phrases_user(draw, &library.keys);
    merge_phrases(&base, &user)
}

fn phrases_user(draw: &mut Draw, keys: &[String]) -> Value {
    if draw.chance(50) || keys.is_empty() {
        return Value::Null;
    }
    let mut tone = Map::new();
    for _ in 0..=draw.below(3) {
        let key = draw.pick(keys).clone();
        tone.insert(key, json!(retouched_text(draw)));
    }
    let group = *draw.pick(&TONE_GROUPS);
    let mut user = Map::new();
    user.insert(group.to_owned(), Value::Object(tone));
    user.insert("labels".to_owned(), json!({"busy": retouched_text(draw)}));
    Value::Object(user)
}

pub(super) fn draw_format(draw: &mut Draw, shipped: &Map<String, Value>) -> Map<String, Value> {
    let mut format = if draw.chance(20) {
        Map::new()
    } else {
        shipped.clone()
    };
    for (key, words) in FORMAT_WORDS {
        match draw.below(10) {
            0 => {
                format.shift_remove(key);
            }
            1 => {
                format.insert(key.to_owned(), not_text(draw));
            }
            2 | 3 => {
                format.insert(key.to_owned(), json!(*draw.pick(words)));
            }
            _ => {}
        }
    }
    match draw.below(6) {
        0 => {
            format.shift_remove("quote");
        }
        1 => {
            let broken = match draw.below(4) {
                0 => json!(["«"]),
                1 => json!(["«", 1]),
                2 => json!("« »"),
                _ => json!(["«", "»", "!"]),
            };
            format.insert("quote".to_owned(), broken);
        }
        2 | 3 => {
            format.insert("quote".to_owned(), json!(*draw.pick(&QUOTES)));
        }
        _ => {}
    }
    if draw.chance(10) {
        format.insert("other".to_owned(), json!("x"));
    }
    format
}

pub(crate) struct World {
    pub(crate) at: Millis,
    pub(crate) quiet: bool,
    pub(crate) discreet: bool,
    pub(crate) sick: bool,
    pub(crate) close: BubbleClose,
}

impl World {
    pub(crate) fn follow(&mut self, step: &Step) {
        let Step::Environment(change) = step else {
            return;
        };
        if let Some(quiet) = change.quiet {
            self.quiet = quiet;
        }
        if let Some(discreet) = change.discreet {
            self.discreet = discreet;
        }
        if let Some(sick) = change.sick {
            self.sick = sick;
        }
        if let Some(close) = change.close {
            self.close = close;
        }
    }

    pub(crate) fn environment(&self) -> EnvironmentChange {
        EnvironmentChange {
            quiet: Some(self.quiet),
            discreet: Some(self.discreet),
            sick: Some(self.sick),
            close: Some(self.close),
        }
    }
}
