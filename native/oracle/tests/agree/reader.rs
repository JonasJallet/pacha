mod hook;
mod proc_stat;
mod title;
mod tool_input;

use crate::place::Counts;
use pacha_core::js;
use pacha_core::reader::{Limit, parse_registry, parse_status};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Map, Value, json};

const CASES: usize = 3000;

const REGISTRY_MINIMUMS: &[(&str, u64)] = &[("readable", 376), ("unreadable", 1124)];

const STATUS_MINIMUMS: &[(&str, u64)] = &[("readable", 762), ("unreadable", 738)];

const MARKER: char = '\u{e000}';

const LONE_HALVES: &[&str] = &["\\ud83d", "\\udc31", "\\ud800", "\\udfff"];

const EDGE_CHARS: &[char] = &[
    '\u{0}', '\u{8}', '\u{9}', '\u{b}', '\u{c}', '\u{d}', '\u{1f}', '\u{20}', '\u{7e}', '\u{7f}',
    '\u{85}', '\u{9f}', '\u{a0}', '\u{2028}', '\u{2029}', '\u{202a}', '\u{202b}', '\u{202c}',
    '\u{202d}', '\u{202e}', '\u{202f}', '\u{2065}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
    '\u{206a}',
];

const EXTRA_KEYS: &[&str] = &["extra", "__proto__", "toString", "", "pid "];

const BIG_NUMBERS: &[f64] = &[
    9_007_199_254_740_991.0,
    9_007_199_254_740_992.0,
    1.7e308,
    1e300,
    1e22,
    -1e21,
    0.1,
    1e-7,
];

fn emit(draw: &mut Draw, value: &Value) -> String {
    let source = value.to_string();
    if !source.contains(MARKER) {
        return source;
    }
    let mut out = String::new();
    for c in source.chars() {
        if c == MARKER {
            out.push_str(draw.pick(LONE_HALVES));
        } else {
            out.push(c);
        }
    }
    out
}

fn whole_text(draw: &mut Draw, max: usize) -> String {
    let filler = |count: usize| "a".repeat(count);
    match draw.below(9) {
        0 => String::new(),
        1 => filler(max),
        2 => filler(max + 1),
        3 => format!("{}😀tail", filler(max - 1)),
        4 => format!("{}😀tail", filler(max - 2)),
        5 => format!("{}{MARKER}{}", draw.text(3), draw.text(3)),
        6 => draw.pick(&[" ", "\u{a0}", "\t"]).to_string(),
        _ => draw.text(12),
    }
}

fn anything(draw: &mut Draw) -> Value {
    match draw.below(11) {
        0 => Value::Null,
        1 => json!(draw.chance(50)),
        2 => json!(draw.text(6)),
        3 => json!(draw.number()),
        4 => json!(*draw.pick(BIG_NUMBERS)),
        5 => json!([]),
        6 => json!([draw.text(3), 1, null, [2], {"a": 1}]),
        7 => json!({}),
        8 => json!({"a": 1, "b": [draw.text(2)]}),
        9 => json!(f64::from(draw.below(100_000))),
        _ => json!(""),
    }
}

fn text_field(draw: &mut Draw, max: usize) -> Value {
    if draw.chance(75) {
        json!(whole_text(draw, max))
    } else {
        anything(draw)
    }
}

fn number_field(draw: &mut Draw) -> Value {
    match draw.below(10) {
        0..=3 => json!(draw.number()),
        4 => json!(f64::from(draw.below(100_000))),
        5 => json!(draw.below(1000)),
        6 => json!(*draw.pick(BIG_NUMBERS)),
        7 => json!(f64::from(draw.below(1000)) / 8.0),
        _ => anything(draw),
    }
}

fn pid_field(draw: &mut Draw) -> Value {
    let value = pid_draw(draw);
    match value.as_f64() {
        Some(number) if number.abs() > 9_007_199_254_740_992.0 => json!(7),
        _ => value,
    }
}

fn pid_draw(draw: &mut Draw) -> Value {
    match draw.below(14) {
        0..=5 => json!(draw.below(100_000) + 1),
        6 => json!(f64::from(draw.below(5000) + 1)),
        7 => json!(0),
        8 => json!(-i64::from(draw.below(50))),
        9 => json!(f64::from(draw.below(5000)) + 0.5),
        10 => json!(draw.below(5000).to_string()),
        11 => json!(*draw.pick(&[9_007_199_254_740_991.0, 9_007_199_254_740_992.0, -0.0, 0.0])),
        _ => anything(draw),
    }
}

fn junk_source(draw: &mut Draw) -> String {
    match draw.below(9) {
        0 => String::new(),
        1 => draw.pick(&[" ", "\n", "\u{a0}", "\u{feff}\t"]).to_string(),
        2 => "null".to_owned(),
        3 => "[]".to_owned(),
        4 => "[{\"pid\":1}]".to_owned(),
        5 => json!(draw.text(4)).to_string(),
        6 => json!(draw.number()).to_string(),
        7 => "{".to_owned(),
        _ => draw.text(10),
    }
}

fn maybe_break(draw: &mut Draw, source: String) -> String {
    if draw.chance(4) {
        return junk_source(draw);
    }
    if draw.chance(6) {
        let count = source.chars().count();
        let keep = usize::try_from(draw.below(u32::try_from(count).unwrap_or(0) + 1)).unwrap_or(0);
        return source.chars().take(keep).collect();
    }
    if draw.chance(10) {
        return format!(
            "{}{source}{}",
            draw.pick(&[" ", "\n", "\u{a0}"]),
            draw.pick(&["", " ", "\n", "x"])
        );
    }
    source
}

fn insert(draw: &mut Draw, object: &mut Map<String, Value>, key: &str, value: Value) {
    if draw.chance(88) {
        object.insert(key.to_owned(), value);
    }
}

fn extras(draw: &mut Draw, object: &mut Map<String, Value>) {
    for key in EXTRA_KEYS {
        if draw.chance(10) {
            let value = anything(draw);
            object.insert((*key).to_owned(), value);
        }
    }
}

fn registry_source(draw: &mut Draw) -> String {
    let mut object = Map::new();
    let pid = pid_field(draw);
    insert(draw, &mut object, "pid", pid);
    let session = text_field(draw, 80);
    insert(draw, &mut object, "sessionId", session);
    for (key, max) in [
        ("cwd", 1000),
        ("name", 200),
        ("nameSource", 40),
        ("status", 40),
        ("waitingFor", 80),
        ("kind", 40),
    ] {
        let value = text_field(draw, max);
        insert(draw, &mut object, key, value);
    }
    let updated = number_field(draw);
    insert(draw, &mut object, "statusUpdatedAt", updated);
    let start = match draw.below(6) {
        0 => json!(draw.below(100_000).to_string()),
        1 => json!(whole_text(draw, 40)),
        _ => anything(draw),
    };
    insert(draw, &mut object, "procStart", start);
    extras(draw, &mut object);
    let source = emit(draw, &Value::Object(object));
    maybe_break(draw, source)
}

fn container(draw: &mut Draw, fields: &[(&str, bool)]) -> Value {
    if draw.chance(12) {
        return anything(draw);
    }
    let mut object = Map::new();
    for (key, is_number) in fields {
        if draw.chance(75) {
            let value = if *is_number {
                number_field(draw)
            } else {
                text_field(draw, 20)
            };
            object.insert((*key).to_owned(), value);
        }
    }
    extras(draw, &mut object);
    Value::Object(object)
}

fn limits(draw: &mut Draw) -> Value {
    if draw.chance(12) {
        return anything(draw);
    }
    let mut object = Map::new();
    for key in ["five_hour", "seven_day"] {
        if draw.chance(75) {
            let value = container(draw, &[("used_percentage", true), ("resets_at", true)]);
            object.insert(key.to_owned(), value);
        }
    }
    extras(draw, &mut object);
    Value::Object(object)
}

fn status_source(draw: &mut Draw) -> String {
    let mut object = Map::new();
    let session = text_field(draw, 80);
    insert(draw, &mut object, "session_id", session);
    let name = text_field(draw, 200);
    insert(draw, &mut object, "session_name", name);
    let context = container(
        draw,
        &[("used_percentage", true), ("context_window_size", true)],
    );
    insert(draw, &mut object, "context_window", context);
    let rate_limits = limits(draw);
    insert(draw, &mut object, "rate_limits", rate_limits);
    let cost = container(draw, &[("total_cost_usd", true)]);
    insert(draw, &mut object, "cost", cost);
    extras(draw, &mut object);
    let source = emit(draw, &Value::Object(object));
    maybe_break(draw, source)
}

pub(super) fn readable(counts: &mut Counts, answer: &Value) {
    if answer.is_null() {
        counts.add("unreadable");
    } else {
        counts.add("readable");
    }
}

pub(super) fn finish(counts: &Counts, name: &str, covered: bool, minimums: &[(&str, u64)]) {
    counts.report(name);
    if covered {
        counts.check(minimums);
    }
}

#[test]
fn parse_registry_agrees() {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree("parse_registry_agrees", 71, CASES, |draw| {
        let source = registry_source(draw);
        let javascript = js.call("reader.parseRegistry", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_registry(&source)).unwrap();
        readable(&mut counts, &javascript);
        (json!(source), javascript, rust)
    });
    finish(&counts, "parse_registry_agrees", covered, REGISTRY_MINIMUMS);
}

#[test]
fn parse_status_agrees() {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree("parse_status_agrees", 72, CASES, |draw| {
        let source = status_source(draw);
        let javascript = js.call("reader.parseStatus", &[json!(source)]).unwrap();
        let reset_times = js
            .eval(&format!(
                "((source) => {{ const status = reader.parseStatus(source); const shown = (limit) => limit === null ? null : String(limit.resetsAt); return status === null ? null : [shown(status.fiveHour), shown(status.sevenDay)]; }})({})",
                json!(source)
            ))
            .unwrap();
        let status = parse_status(&source);
        let shown = |limit: &Option<Limit>| {
            limit.as_ref().map(|limit| {
                limit
                    .resets_at
                    .map_or("null".to_owned(), js::number_to_string)
            })
        };
        let rust_times = status
            .as_ref()
            .map(|status| json!([shown(&status.five_hour), shown(&status.seven_day)]));
        let rust = serde_json::to_value(&status).unwrap();
        readable(&mut counts, &javascript);
        (
            json!(source),
            json!([javascript, reset_times]),
            json!([rust, rust_times]),
        )
    });
    finish(&counts, "parse_status_agrees", covered, STATUS_MINIMUMS);
}
