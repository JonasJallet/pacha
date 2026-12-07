use crate::js;
use serde_json::{Map, Value};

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
        kept.push(js::number(x));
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
            merged.insert(key.clone(), js::number(high.min(low.max(x))));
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
            .filter(|item| item.as_str().is_some_and(|text| !js::trim(text).is_empty()))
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
