use crate::basics;
use crate::time::Millis;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

const DAY: f64 = 86_400_000.0;
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

const BOUNDS: &[(&str, f64, f64)] = &[
    ("size", 48.0, 512.0),
    ("height", 80.0, 600.0),
    ("marginRight", 0.0, 4000.0),
    ("marginBottom", 0.0, 4000.0),
    ("dozeMs", 0.0, 3_600_000.0),
    ("settleMs", 0.0, 10_000.0),
    ("gapMs", 0.0, 60_000.0),
    ("bubbleMs", 500.0, 120_000.0),
    ("bubbleMsPerChar", 0.0, 1000.0),
    ("bubbleMaxMs", 500.0, 300_000.0),
    ("stickyMaxMs", 1000.0, 3_600_000.0),
    ("staleMs", 1000.0, DAY),
    ("doneFreshMs", 1000.0, DAY),
    ("doneRestMs", 1000.0, DAY),
    ("forgottenMs", 60_000.0, 30.0 * DAY),
    ("forgottenGapMs", 0.0, 30.0 * DAY),
    ("quotaHigh", 1.0, 100.0),
    ("contextHigh", 1.0, 100.0),
    ("playIdleStopMs", 1000.0, 600_000.0),
    ("playMaxMs", 1000.0, 3_600_000.0),
    ("yarnAwakeMs", 1000.0, 3_600_000.0),
    ("animationBudgetMs", 0.0, 3_600_000.0),
];

const LISTS: &[(&str, f64, f64)] = &[("remind", 1000.0, DAY), ("quotaSteps", 1.0, 100.0)];

const PLAIN_GROUPS: &[&str] = &["labels", "reasons", "buttons", "health"];

fn numbers(value: &Value, low: f64, high: f64) -> Option<Value> {
    let items = value.as_array()?;
    let mut kept = Vec::with_capacity(items.len());
    for item in items {
        let x = item.as_f64()?;
        if !x.is_finite() || x < low || x > high {
            return None;
        }
        kept.push(basics::number(x));
    }
    Some(Value::Array(kept))
}

pub fn merge_settings(defaults: &Map<String, Value>, user: &Value) -> Map<String, Value> {
    let mut merged = defaults.clone();
    let Some(user) = user.as_object() else {
        return merged;
    };
    for (key, value) in user {
        let Some(expected) = defaults.get(key) else {
            continue;
        };
        if let Some(&(_, low, high)) = LISTS.iter().find(|(name, _, _)| name == key) {
            let (Some(value), Some(expected)) = (value.as_object(), expected.as_object()) else {
                continue;
            };
            let Some(target) = merged.get_mut(key).and_then(Value::as_object_mut) else {
                continue;
            };
            for name in expected.keys() {
                if let Some(list) = value.get(name).and_then(|item| numbers(item, low, high)) {
                    target.insert(name.clone(), list);
                }
            }
        } else if expected.is_array() {
            if let Some(list) = numbers(value, 1.0, 100.0) {
                merged.insert(key.clone(), list);
            }
        } else if expected.is_number() {
            let Some(x) = value.as_f64() else {
                continue;
            };
            if !x.is_finite() || x < 0.0 {
                continue;
            }
            let (low, high) = BOUNDS
                .iter()
                .find(|(name, _, _)| name == key)
                .map_or((0.0, MAX_SAFE_INTEGER), |&(_, low, high)| (low, high));
            merged.insert(key.clone(), basics::number(high.min(low.max(x))));
        } else if expected.is_string() && value.as_str().is_some_and(|text| !text.is_empty()) {
            merged.insert(key.clone(), value.clone());
        }
    }
    merged
}

pub fn merge_phrases(base: &Map<String, Value>, user: &Value) -> Map<String, Value> {
    let mut merged = base.clone();
    let Some(user) = user.as_object() else {
        return merged;
    };
    for (group, entries) in user {
        let Some(entries) = entries.as_object() else {
            continue;
        };
        let plain = PLAIN_GROUPS.contains(&group.as_str());
        let mut target = base
            .get(group)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, value) in entries {
            if key == "__proto__" {
                continue;
            }
            if plain {
                if value.as_str().is_some_and(|text| !text.is_empty()) {
                    target.insert(key.clone(), value.clone());
                }
                continue;
            }
            let texts: Vec<Value> = match value {
                Value::Array(items) => items.clone(),
                other => vec![other.clone()],
            }
            .into_iter()
            .filter(|item| {
                item.as_str()
                    .is_some_and(|text| !basics::trim(text).is_empty())
            })
            .collect();
            if !texts.is_empty() {
                target.insert(key.clone(), Value::Array(texts));
            }
        }
        if group != "__proto__" {
            merged.insert(group.clone(), Value::Object(target));
        }
    }
    merged
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remind {
    pub permission: Vec<Millis>,
    pub question: Vec<Millis>,
    pub failed: Vec<Millis>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaSteps {
    pub five_hour: Vec<f64>,
    pub seven_day: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub tone: String,
    pub settle_ms: Millis,
    pub gap_ms: Millis,
    pub bubble_ms: Millis,
    pub bubble_ms_per_char: Millis,
    pub bubble_max_ms: Millis,
    pub sticky_max_ms: Millis,
    pub request_wait_ms: Millis,
    pub decision_result_ms: Millis,
    pub stale_ms: Millis,
    pub done_rest_ms: Millis,
    pub forgotten_ms: Millis,
    pub forgotten_gap_ms: Millis,
    pub remind: Remind,
    pub quota_steps: QuotaSteps,
    pub quota_high: f64,
    pub context_steps: Vec<f64>,
    pub context_high: f64,
}

fn number_list(parent: &Map<String, Value>, key: &str) -> Option<Vec<f64>> {
    match parent.get(key) {
        None => Some(Vec::new()),
        Some(value) => value.as_array()?.iter().map(Value::as_f64).collect(),
    }
}

fn duration_list(parent: &Map<String, Value>, key: &str) -> Option<Vec<Millis>> {
    Some(
        number_list(parent, key)?
            .into_iter()
            .map(Millis::from_f64)
            .collect(),
    )
}

fn group<'a>(merged: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    match merged.get(key) {
        None => Some(empty_map()),
        Some(value) => value.as_object(),
    }
}

fn empty_map() -> &'static Map<String, Value> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(Map::new)
}

impl Settings {
    pub fn read(merged: &Map<String, Value>) -> Option<Settings> {
        let duration = |key: &str| merged.get(key)?.as_f64().map(Millis::from_f64);
        let remind = group(merged, "remind")?;
        let quota_steps = group(merged, "quotaSteps")?;
        Some(Settings {
            tone: merged.get("tone")?.as_str()?.to_owned(),
            settle_ms: duration("settleMs")?,
            gap_ms: duration("gapMs")?,
            bubble_ms: duration("bubbleMs")?,
            bubble_ms_per_char: duration("bubbleMsPerChar")?,
            bubble_max_ms: duration("bubbleMaxMs")?,
            sticky_max_ms: duration("stickyMaxMs")?,
            request_wait_ms: duration("requestWaitMs")?,
            decision_result_ms: duration("decisionResultMs")?,
            stale_ms: duration("staleMs")?,
            done_rest_ms: duration("doneRestMs")?,
            forgotten_ms: duration("forgottenMs")?,
            forgotten_gap_ms: duration("forgottenGapMs")?,
            remind: Remind {
                permission: duration_list(remind, "permission")?,
                question: duration_list(remind, "question")?,
                failed: duration_list(remind, "failed")?,
            },
            quota_steps: QuotaSteps {
                five_hour: number_list(quota_steps, "fiveHour")?,
                seven_day: number_list(quota_steps, "sevenDay")?,
            },
            quota_high: merged.get("quotaHigh")?.as_f64()?,
            context_steps: number_list(merged, "contextSteps")?,
            context_high: merged.get("contextHigh")?.as_f64()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Phrases {
    groups: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    labels: BTreeMap<String, String>,
    reasons: BTreeMap<String, String>,
    buttons: BTreeMap<String, String>,
}

fn texts_of(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
    .into_iter()
    .filter(|text| !text.is_empty())
    .collect()
}

fn strings_of(phrases: &Map<String, Value>, group: &str) -> BTreeMap<String, String> {
    phrases
        .get(group)
        .and_then(Value::as_object)
        .map_or_default(|entries| {
            entries
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
                .collect()
        })
}

impl Phrases {
    pub fn read(phrases: &Map<String, Value>) -> Phrases {
        let groups = phrases
            .iter()
            .filter_map(|(name, entries)| {
                let entries = entries
                    .as_object()?
                    .iter()
                    .filter_map(|(key, value)| {
                        let texts = texts_of(value);
                        (!texts.is_empty()).then(|| (key.clone(), texts))
                    })
                    .collect();
                Some((name.clone(), entries))
            })
            .collect();
        Phrases {
            groups,
            labels: strings_of(phrases, "labels"),
            reasons: strings_of(phrases, "reasons"),
            buttons: strings_of(phrases, "buttons"),
        }
    }

    pub fn texts(&self, group: &str, key: &str) -> Option<&[String]> {
        self.groups.get(group)?.get(key).map(Vec::as_slice)
    }

    pub fn label(&self, key: &str) -> Option<&str> {
        self.labels.get(key).map(String::as_str)
    }

    pub fn reason(&self, key: &str) -> Option<&str> {
        self.reasons.get(key).map(String::as_str)
    }

    pub fn button(&self, key: &str) -> Option<&str> {
        self.buttons.get(key).map(String::as_str)
    }
}
