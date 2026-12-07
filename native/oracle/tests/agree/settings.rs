use pacha_core::js;
use pacha_core::settings::{merge_phrases, merge_settings};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Map, Value, json};

const CASES: usize = 3000;

const EXTRA_SETTING_KEYS: &[&str] = &["unknown", "__proto__", "toString", "other", ""];

const EXTRA_GROUPS: &[&str] = &[
    "labels",
    "reasons",
    "buttons",
    "health",
    "zz",
    "__proto__",
    "toString",
];

const EXTRA_PHRASE_KEYS: &[&str] = &["new", "__proto__", "toString", "x", ""];

#[expect(
    clippy::unwrap_used,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
fn defaults() -> Map<String, Value> {
    let parsed = js::parse(include_str!("../../../../data/settings.json")).unwrap();
    parsed.as_object().unwrap().clone()
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
fn phrases() -> Map<String, Value> {
    let parsed = js::parse(include_str!("../../../../data/languages/fr.json")).unwrap();
    parsed["phrases"].as_object().unwrap().clone()
}

fn kinds_agree(javascript: &Value, rust: &Value) -> bool {
    match (javascript, rust) {
        (Value::Number(javascript), Value::Number(rust)) => {
            (javascript.is_i64() || javascript.is_u64()) == (rust.is_i64() || rust.is_u64())
        }
        (Value::Array(javascript), Value::Array(rust)) => {
            javascript.len() == rust.len()
                && javascript
                    .iter()
                    .zip(rust)
                    .all(|(javascript, rust)| kinds_agree(javascript, rust))
        }
        (Value::Object(javascript), Value::Object(rust)) => {
            javascript.len() == rust.len()
                && javascript.iter().all(|(name, javascript)| {
                    rust.get(name)
                        .is_some_and(|rust| kinds_agree(javascript, rust))
                })
        }
        _ => true,
    }
}

fn some_number(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => json!(draw.number()),
        1 => json!(draw.below(200)),
        2 => json!(f64::from(draw.below(5_000_000))),
        3 => json!(-i64::from(draw.below(100))),
        4 => json!(f64::from(draw.below(130)) + 0.5),
        _ => json!(i64::from(draw.below(100_000_000)) * 400),
    }
}

fn small_number(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => json!(draw.number()),
        1 => json!(f64::from(draw.below(130))),
        2 => json!(draw.below(130)),
        3 => json!(f64::from(draw.below(100)) + 0.5),
        4 => json!(f64::from(draw.below(90_000_000)) + 500.0),
        _ => json!(-f64::from(draw.below(3))),
    }
}

fn something_else(draw: &mut Draw) -> Value {
    match draw.below(8) {
        0 => Value::Null,
        1 => json!(draw.chance(50)),
        2 => json!(draw.text(8)),
        3 => json!(""),
        4 => json!([]),
        5 => json!([draw.text(3), 1]),
        6 => json!({"a": 1}),
        _ => json!(draw.number()),
    }
}

fn number_list(draw: &mut Draw) -> Value {
    let length = draw.below(5);
    Value::Array(
        (0..length)
            .map(|_| {
                if draw.chance(8) {
                    json!(draw.text(3))
                } else if draw.chance(5) {
                    Value::Null
                } else {
                    small_number(draw)
                }
            })
            .collect(),
    )
}

fn setting_value(draw: &mut Draw, expected: &Value) -> Value {
    if draw.chance(12) {
        return something_else(draw);
    }
    match expected {
        Value::Number(_) => some_number(draw),
        Value::String(_) => json!(draw.text(8)),
        Value::Array(_) => number_list(draw),
        Value::Object(names) => {
            if draw.chance(10) {
                return something_else(draw);
            }
            let mut object = Map::new();
            for name in names.keys().map(String::as_str).chain(["other"]) {
                if draw.chance(60) {
                    let value = if draw.chance(10) {
                        something_else(draw)
                    } else {
                        number_list(draw)
                    };
                    object.insert(name.to_owned(), value);
                }
            }
            Value::Object(object)
        }
        _ => something_else(draw),
    }
}

fn settings_user(draw: &mut Draw, defaults: &Map<String, Value>) -> Value {
    if draw.chance(5) {
        return match draw.below(5) {
            0 => Value::Null,
            1 => json!([1, 2]),
            2 => json!(draw.number()),
            3 => json!(draw.text(5)),
            _ => json!(true),
        };
    }
    let mut user = Map::new();
    for (key, expected) in defaults {
        if draw.chance(25) {
            let value = setting_value(draw, expected);
            user.insert(key.clone(), value);
        }
    }
    for key in EXTRA_SETTING_KEYS {
        if draw.chance(15) {
            let value = if draw.chance(50) {
                something_else(draw)
            } else {
                some_number(draw)
            };
            user.insert((*key).to_owned(), value);
        }
    }
    Value::Object(user)
}

fn phrase_text(draw: &mut Draw) -> Value {
    match draw.below(5) {
        0 => json!(draw.text(10)),
        1 => json!(""),
        2 => json!(*draw.pick(&[" ", "\t", "\u{a0}", "\u{3000}", "\u{feff}", " \n "])),
        3 => json!(format!("{} ", draw.text(6))),
        _ => json!(draw.text(20)),
    }
}

fn phrase_value(draw: &mut Draw) -> Value {
    match draw.below(8) {
        0..=2 => phrase_text(draw),
        3 | 4 => {
            let length = draw.below(4);
            Value::Array(
                (0..length)
                    .map(|_| {
                        if draw.chance(25) {
                            some_number(draw)
                        } else if draw.chance(10) {
                            something_else(draw)
                        } else {
                            phrase_text(draw)
                        }
                    })
                    .collect(),
            )
        }
        5 => some_number(draw),
        6 => something_else(draw),
        _ => json!([]),
    }
}

fn phrases_user(draw: &mut Draw, base: &Map<String, Value>) -> Value {
    if draw.chance(5) {
        return match draw.below(4) {
            0 => Value::Null,
            1 => json!([1]),
            2 => json!(draw.text(5)),
            _ => json!(1),
        };
    }
    let mut user = Map::new();
    let groups: Vec<&str> = base
        .keys()
        .map(String::as_str)
        .chain(EXTRA_GROUPS.iter().copied())
        .collect();
    for group in groups {
        if !draw.chance(20) {
            continue;
        }
        if draw.chance(8) {
            let value = something_else(draw);
            user.insert(group.to_owned(), value);
            continue;
        }
        let known: Vec<&str> = base
            .get(group)
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |entries| {
                entries.keys().map(String::as_str).collect()
            });
        let mut entries = Map::new();
        for key in known.iter().chain(EXTRA_PHRASE_KEYS) {
            if draw.chance(25) {
                entries.insert((*key).to_owned(), phrase_value(draw));
            }
        }
        user.insert(group.to_owned(), Value::Object(entries));
    }
    Value::Object(user)
}

#[test]
fn merge_settings_agrees() {
    let js = Js::new();
    let defaults = defaults();
    agree("mergeSettings", 61, CASES, |draw| {
        let user = settings_user(draw, &defaults);
        let javascript = js
            .call(
                "settings.mergeSettings",
                &[Value::Object(defaults.clone()), user.clone()],
            )
            .unwrap();
        let rust = Value::Object(merge_settings(&defaults, &user));
        assert_eq!(
            js::stringify(&javascript),
            js::stringify(&rust),
            "text differs for {user}"
        );
        assert!(
            kinds_agree(&javascript, &rust),
            "integer kinds differ for {user}\n  JavaScript: {javascript}\n  Rust: {rust}"
        );
        (user, javascript, rust)
    });
}

#[test]
fn merge_phrases_agrees() {
    let js = Js::new();
    let base = phrases();
    agree("mergePhrases", 62, CASES, |draw| {
        let user = phrases_user(draw, &base);
        let javascript = js
            .call(
                "settings.mergePhrases",
                &[Value::Object(base.clone()), user.clone()],
            )
            .unwrap();
        let rust = Value::Object(merge_phrases(&base, &user));
        assert_eq!(
            js::stringify(&javascript),
            js::stringify(&rust),
            "text differs for {user}"
        );
        (user, javascript, rust)
    });
}
