use pacha_core::reader::{last_ai_title, parse_proc_stat, parse_registry, parse_status};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Map, Value, json};

const CASES: usize = 3000;

const MARKER: char = '\u{e000}';

const LONE_HALVES: &[&str] = &["\\ud83d", "\\udc31", "\\ud800", "\\udfff"];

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

#[test]
fn parse_registry_agrees() {
    let js = Js::new();
    let mut read = 0;
    agree("parseRegistry", 71, CASES, |draw| {
        let source = registry_source(draw);
        let javascript = js.call("reader.parseRegistry", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_registry(&source)).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        (json!(source), javascript, rust)
    });
    assert!(read >= 300, "only {read} readable cases");
}

#[test]
fn parse_status_agrees() {
    let js = Js::new();
    let mut read = 0;
    agree("parseStatus", 72, CASES, |draw| {
        let source = status_source(draw);
        let javascript = js.call("reader.parseStatus", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_status(&source)).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        (json!(source), javascript, rust)
    });
    assert!(read >= 300, "only {read} readable cases");
}

const STATES: &[&str] = &[
    "R", "S", "T", "t", "Z", "X", "x", "D", "I", "", "TT", "Tt", " ",
];

const NAME_PIECES: &[&str] = &[
    "claude", "(", ")", " ", "a b", "x)", "(y", "é", "猫", "🐱", ":",
];

const STAT_FIELDS: &[&str] = &[
    "0",
    "1",
    "42",
    "-5",
    "1e3",
    "0x10",
    "abc",
    "Infinity",
    "-Infinity",
    "",
    "",
    " ",
    "1.5",
    "0b11",
    "9655",
    "  ",
    "\t",
    "+3",
    ".5",
    "5.",
    "1_0",
];

fn stat_source(draw: &mut Draw) -> String {
    if draw.chance(3) {
        return draw.pick(&["", "no paren", "(", "12 (x", ")"]).to_string();
    }
    let mut name = String::new();
    for _ in 0..draw.below(5) {
        name.push_str(draw.pick(NAME_PIECES));
    }
    let count = 15 + draw.below(11);
    let mut fields = vec![(*draw.pick(STATES)).to_owned()];
    for _ in 1..count {
        if draw.chance(75) {
            fields.push(draw.below(100_000).to_string());
        } else {
            fields.push((*draw.pick(STAT_FIELDS)).to_owned());
        }
    }
    let gap = draw.pick(&[" ", " ", " ", "  ", "\t", ""]);
    let tail = draw.pick(&["", "", "\n", " ", " \n", "\r\n", "\t"]);
    format!(
        "{} ({name}){gap}{}{tail}",
        draw.below(100_000),
        fields.join(" ")
    )
}

#[test]
fn parse_proc_stat_agrees() {
    let js = Js::new();
    let mut read = 0;
    agree("parseProcStat", 73, CASES, |draw| {
        let source = stat_source(draw);
        let javascript = js.call("reader.parseProcStat", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_proc_stat(&source)).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        (json!(source), javascript, rust)
    });
    assert!(read >= 1500, "only {read} readable cases");
}

const TITLE_PIECES: &[&str] = &[
    "a",
    "b",
    "c",
    "x",
    "Z",
    " ",
    "  ",
    "\\n",
    "\\t",
    "\\\"",
    "\\\\",
    "\\/",
    "\\u00e9",
    "\\u0020",
    "\\ud83d\\ude00",
    "\\ud800",
    "\\udc31",
    "😀",
    "é",
    "猫",
    "\u{a0}",
    "\\q",
    "\\u12",
    "\\",
    "\n",
    "\\\n",
    "\\\r",
    "\\\u{2028}",
    "\\\u{2029}",
    "\u{2028}",
    "\"",
    "\\u000a",
    "\u{1}",
];

const OTHER_LINES: &[&str] = &[
    "{\"type\":\"user\",\"message\":\"hi\"}",
    "not json",
    "",
    "\"aiTitle\"",
    "\"aiTitle\":",
    "\"aiTitle\":\"",
    "\"aiTitle\": 12",
    "{\"AITITLE\":\"x\"}",
    "{\"aiTitle\":\"first\"}",
    "{\"aiTitle\":\"Second one\"}",
];

fn title_line(draw: &mut Draw) -> String {
    let target = if draw.chance(40) {
        380 + usize::try_from(draw.below(41)).unwrap_or(0)
    } else {
        usize::try_from(draw.below(30)).unwrap_or(0)
    };
    let filler = *draw.pick(&["a", "b", " ", "😀", "\\n", "é", "\\ud83d\\ude00"]);
    let mut value = String::new();
    while value.encode_utf16().count() < target {
        if draw.chance(70) {
            value.push_str(filler);
        } else {
            value.push_str(draw.pick(TITLE_PIECES));
        }
    }
    let colon = *draw.pick(&[
        ":",
        " : ",
        ": ",
        "\t:\t",
        "\n:\n",
        "\u{a0}:\u{3000}",
        "\u{85}:",
        "",
    ]);
    let close = *draw.pick(&["\"", "\"", "\"", "\"}", ""]);
    let open = *draw.pick(&["{", "", "x"]);
    format!("{open}\"aiTitle\"{colon}\"{value}{close}")
}

fn edge_line(draw: &mut Draw) -> String {
    let target = 398 + usize::try_from(draw.below(5)).unwrap_or(0);
    let plain = *draw.pick(&["a", "é", "b"]);
    let mut pieces: Vec<&str> = Vec::new();
    let mut used = 0;
    while used < target {
        if target - used >= 2 && draw.chance(8) {
            pieces.push("😀");
            used += 2;
        } else if draw.chance(2) {
            pieces.push("\\n");
            used += 1;
        } else {
            pieces.push(plain);
            used += 1;
        }
    }
    if draw.chance(60) {
        let at = if draw.chance(50) {
            pieces.len()
        } else {
            pieces
                .len()
                .saturating_sub(usize::try_from(draw.below(3)).unwrap_or(0))
        };
        let tail = pieces.split_off(at.min(pieces.len()));
        let emoji = if used + 2 <= target + 1 && draw.chance(50) {
            "😀"
        } else {
            plain
        };
        pieces.push(emoji);
        pieces.extend(tail);
    }
    format!("{{\"aiTitle\":\"{}\"}}", pieces.concat())
}

fn title_text(draw: &mut Draw) -> String {
    if draw.chance(30) {
        return edge_line(draw);
    }
    let lines = draw.below(5) + u32::from(draw.chance(95));
    let mut out = Vec::new();
    for _ in 0..lines {
        if draw.chance(75) {
            out.push(title_line(draw));
        } else {
            out.push((*draw.pick(OTHER_LINES)).to_owned());
        }
    }
    out.join(*draw.pick(&["\n", "\n", " ", ""]))
}

#[test]
fn last_ai_title_agrees() {
    let js = Js::new();
    let mut read = 0;
    let mut at_edge = 0;
    let mut crossed = 0;
    agree("lastAiTitle", 74, CASES, |draw| {
        let source = title_text(draw);
        let javascript = js.call("reader.lastAiTitle", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(last_ai_title(&source)).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        let units = source.encode_utf16().count();
        match javascript
            .as_str()
            .map(|title| title.encode_utf16().count())
        {
            Some(399 | 400) => at_edge += 1,
            None if (411..=420).contains(&units) => crossed += 1,
            _ => {}
        }
        (json!(source), javascript, rust)
    });
    assert!(read >= 500, "only {read} readable cases");
    assert!(at_edge >= 100, "only {at_edge} accepted cases at the limit");
    assert!(
        crossed >= 100,
        "only {crossed} rejected cases past the limit"
    );
}
