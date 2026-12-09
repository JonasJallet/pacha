use pacha_core::js;
use pacha_core::reader::{
    Limit, last_ai_title, parse_hook, parse_proc_stat, parse_registry, parse_status,
};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const CASES: usize = 3000;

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

#[test]
fn parse_registry_agrees() {
    let js = Js::new();
    let mut read = 0;
    if agree("parse_registry_agrees", 71, CASES, |draw| {
        let source = registry_source(draw);
        let javascript = js.call("reader.parseRegistry", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_registry(&source)).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        (json!(source), javascript, rust)
    }) {
        assert!(read >= 376, "only {read} readable cases");
    }
}

#[test]
fn parse_status_agrees() {
    let js = Js::new();
    let mut read = 0;
    if agree("parse_status_agrees", 72, CASES, |draw| {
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
        if !javascript.is_null() {
            read += 1;
        }
        (
            json!(source),
            json!([javascript, reset_times]),
            json!([rust, rust_times]),
        )
    }) {
        assert!(read >= 762, "only {read} readable cases");
    }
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
    if agree("parse_proc_stat_agrees", 73, CASES, |draw| {
        let source = stat_source(draw);
        let javascript = js.call("reader.parseProcStat", &[json!(source)]).unwrap();
        let parent = js
            .eval(&format!(
                "((source) => {{ const stat = reader.parseProcStat(source); return stat === null ? null : String(stat.ppid); }})({})",
                json!(source)
            ))
            .unwrap();
        let stat = parse_proc_stat(&source);
        let rust_parent = stat
            .as_ref()
            .map(|stat| stat.ppid.map_or("NaN".to_owned(), js::number_to_string));
        let rust = serde_json::to_value(&stat).unwrap();
        if !javascript.is_null() {
            read += 1;
        }
        (
            json!(source),
            json!([javascript, parent]),
            json!([rust, rust_parent]),
        )
    }) {
        assert!(read >= 837, "only {read} readable cases");
    }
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
        let emoji = if draw.chance(50) { "😀" } else { plain };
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
    if agree("last_ai_title_agrees", 74, CASES, |draw| {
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
    }) {
        assert!(read >= 623, "only {read} readable cases");
        assert!(at_edge >= 139, "only {at_edge} accepted cases at the limit");
        assert!(
            crossed >= 82,
            "only {crossed} rejected cases past the limit"
        );
    }
}

const HOOK_CASES: usize = 5000;

const HOOK_SESSION: &str = "3980c3b7-8b21-4be9-b8ca-0be6ced79e75";

const EVENTS: &[&str] = &[
    "Stop",
    "Notification",
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "StopFailure",
    "RequestEnd",
    "PreToolUse",
    "PostToolUse",
    "FutureEvent",
    "permissionrequest",
    "PermissionRequest ",
    "",
];

const TOOLS: &[&str] = &[
    "Bash",
    "Edit",
    "MultiEdit",
    "Write",
    "AskUserQuestion",
    "ExitPlanMode",
    "Read",
    "WebFetch",
    "mcp__ssh__run",
    "bash",
    "",
];

const INPUT_KEYS: &[&str] = &[
    "command",
    "description",
    "dangerouslyDisableSandbox",
    "file_path",
    "path",
    "notebook_path",
    "old_string",
    "new_string",
    "replace_all",
    "edits",
    "content",
    "questions",
    "plan",
    "url",
    "pattern",
    "query",
    "prompt",
    "timeout",
    "host",
    "cwd",
    "session_id",
    "error",
    "hook_event_name",
    "__proto__",
    "toString",
    "",
];

const PATHS: &[&str] = &[
    "/home/x/Dev/test/src/Invoice.php",
    "/home/x/a.rs",
    "C:\\Users\\x\\notes.txt",
    "\\\\server\\share\\f.txt",
    "relative/dir/",
    "/",
    "",
    "a//b//",
    "~/notes.md",
    "/home/x/a\nb.rs",
];

const TASK_TYPES: &[&str] = &[
    "subagent",
    "monitor",
    "shell",
    "local_bash",
    "remote_agent",
    "Subagent",
    "",
];

const TASK_STATES: &[&str] = &["running", "completed", "killed", "failed", "Running", ""];

#[derive(Clone, Copy)]
enum Slot {
    Body,
    Long,
    Path,
    Flag,
    Edits,
    Questions,
    Number,
    Any,
}

fn around(draw: &mut Draw, base: usize, spread: u32) -> usize {
    base + usize::try_from(draw.below(spread)).unwrap_or(0)
}

fn lines_of(draw: &mut Draw, count: u32, width: usize) -> String {
    (0..count)
        .map(|_| draw.text(width))
        .collect::<Vec<_>>()
        .join("\n")
}

fn many_lines(draw: &mut Draw) -> String {
    let count = *draw.pick(&[998, 999, 1000, 1001, 1998, 1999, 2000, 2001, 2002, 2600]);
    lines_of(draw, count, 3)
}

fn wide_line(draw: &mut Draw) -> String {
    match draw.below(8) {
        0 => "x".repeat(around(draw, 11_998, 5)),
        1 => {
            let before = "x".repeat(around(draw, 11_997, 4));
            format!("{before}😀{}", draw.text(3))
        }
        2 => "\u{1}".repeat(around(draw, 2_999, 3)),
        3 => "\t".repeat(around(draw, 5_999, 3)),
        4 => format!("{}\u{1b}[0m", "x".repeat(around(draw, 11_995, 5))),
        5 => {
            let first = draw.text(10);
            format!("{first}\n{}", "é".repeat(around(draw, 11_999, 3)))
        }
        6 => format!("{}\u{202e}yyy", "x".repeat(around(draw, 11_995, 6))),
        _ => {
            let edge = *draw.pick(EDGE_CHARS);
            format!("{}{edge}yyy", "x".repeat(around(draw, 11_994, 7)))
        }
    }
}

fn body(draw: &mut Draw) -> String {
    match draw.below(44) {
        0 => String::new(),
        1 => many_lines(draw),
        2 => wide_line(draw),
        40..=43 => {
            let edge = *draw.pick(EDGE_CHARS);
            format!("{}{edge}{}", draw.text(4), draw.text(4))
        }
        3 | 4 => format!("{}{MARKER}{}", draw.text(4), draw.text(4)),
        5..=14 => draw.text(20),
        _ => {
            let count = draw.below(8) + 1;
            lines_of(draw, count, 30)
        }
    }
}

fn long_body(draw: &mut Draw) -> String {
    if draw.chance(12) {
        many_lines(draw)
    } else {
        body(draw)
    }
}

fn tail_text(draw: &mut Draw) -> String {
    let filler = |count: usize| "x".repeat(count);
    match draw.below(10) {
        0 => filler(4000),
        1 => filler(4001),
        2 => format!("start 😀{}", filler(3999)),
        3 => format!("😀{}", filler(3999)),
        4 => format!("😀{}", filler(3998)),
        5 => format!("{}{MARKER}{}", draw.text(4), draw.text(4)),
        6 => String::new(),
        _ => {
            let count = draw.below(5) + 1;
            lines_of(draw, count, 40)
        }
    }
}

fn unmarked(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(MARKER, "?")),
        Value::Array(items) => Value::Array(items.into_iter().map(unmarked).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, unmarked(item)))
                .collect(),
        ),
        other => other,
    }
}

fn path_value(draw: &mut Draw) -> Value {
    match draw.below(12) {
        0 => Value::Null,
        1 => anything(draw),
        2 => json!(body(draw)),
        _ => json!(*draw.pick(PATHS)),
    }
}

fn flag(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0..=2 => json!(true),
        3 => json!(false),
        _ => anything(draw),
    }
}

fn input_value(draw: &mut Draw) -> Value {
    match draw.below(10) {
        0..=4 => json!(body(draw)),
        5 => Value::Null,
        6 => json!(""),
        _ => anything(draw),
    }
}

fn edit(draw: &mut Draw) -> Value {
    match draw.below(10) {
        0 => Value::Null,
        1 => json!(draw.text(3)),
        2 => json!([draw.text(3)]),
        _ => {
            let mut object = Map::new();
            let old = json!(long_body(draw));
            insert(draw, &mut object, "old_string", old);
            let new = json!(long_body(draw));
            insert(draw, &mut object, "new_string", new);
            if draw.chance(20) {
                let all = flag(draw);
                object.insert("replace_all".to_owned(), all);
            }
            Value::Object(object)
        }
    }
}

fn option(draw: &mut Draw) -> Value {
    match draw.below(10) {
        0 => Value::Null,
        1 => json!(draw.text(4)),
        2 => json!([draw.text(2)]),
        _ => {
            let mut object = Map::new();
            let label = if draw.chance(80) {
                json!(whole_text(draw, 80))
            } else {
                anything(draw)
            };
            insert(draw, &mut object, "label", label);
            let description = json!(draw.text(10));
            insert(draw, &mut object, "description", description);
            Value::Object(object)
        }
    }
}

fn question(draw: &mut Draw) -> Value {
    match draw.below(12) {
        0 => Value::Null,
        1 => json!(draw.text(5)),
        2 => json!([draw.text(3)]),
        _ => {
            let mut object = Map::new();
            let text = match draw.below(8) {
                0 => anything(draw),
                1 => json!(whole_text(draw, 12_000)),
                _ => {
                    let count = draw.below(3) + 1;
                    json!(lines_of(draw, count, 30))
                }
            };
            insert(draw, &mut object, "question", text);
            let header = json!(draw.text(8));
            insert(draw, &mut object, "header", header);
            let options = if draw.chance(85) {
                let count = draw.below(4) + u32::from(draw.chance(85));
                Value::Array((0..count).map(|_| option(draw)).collect())
            } else {
                anything(draw)
            };
            insert(draw, &mut object, "options", options);
            let multi = if draw.chance(70) {
                json!(draw.chance(50))
            } else {
                anything(draw)
            };
            insert(draw, &mut object, "multiSelect", multi);
            Value::Object(object)
        }
    }
}

fn slot_value(draw: &mut Draw, slot: Slot) -> Value {
    match slot {
        Slot::Body if draw.chance(85) => json!(body(draw)),
        Slot::Long if draw.chance(85) => json!(long_body(draw)),
        Slot::Edits if draw.chance(92) => {
            let count = draw.below(4);
            unmarked(Value::Array((0..count).map(|_| edit(draw)).collect()))
        }
        Slot::Questions if draw.chance(92) => {
            let count = draw.below(3) + u32::from(draw.chance(85));
            unmarked(Value::Array((0..count).map(|_| question(draw)).collect()))
        }
        Slot::Body | Slot::Long | Slot::Edits | Slot::Questions => anything(draw),
        Slot::Path => path_value(draw),
        Slot::Flag => flag(draw),
        Slot::Number => json!(draw.below(100_000)),
        Slot::Any => input_value(draw),
    }
}

fn tool_slots(tool: &str) -> &'static [(&'static str, Slot, u32)] {
    match tool {
        "Bash" => &[
            ("command", Slot::Long, 95),
            ("description", Slot::Body, 70),
            ("dangerouslyDisableSandbox", Slot::Flag, 30),
            ("timeout", Slot::Number, 30),
        ],
        "Edit" => &[
            ("file_path", Slot::Path, 90),
            ("old_string", Slot::Long, 90),
            ("new_string", Slot::Long, 90),
            ("replace_all", Slot::Flag, 30),
        ],
        "MultiEdit" => &[
            ("file_path", Slot::Path, 90),
            ("edits", Slot::Edits, 90),
            ("replace_all", Slot::Flag, 20),
        ],
        "Write" => &[
            ("file_path", Slot::Path, 70),
            ("notebook_path", Slot::Path, 40),
            ("path", Slot::Path, 40),
            ("content", Slot::Long, 90),
        ],
        "AskUserQuestion" => &[("questions", Slot::Questions, 92)],
        "ExitPlanMode" => &[("plan", Slot::Body, 90)],
        "Read" => &[
            ("file_path", Slot::Path, 90),
            ("offset", Slot::Number, 40),
            ("limit", Slot::Number, 40),
        ],
        "WebFetch" => &[("url", Slot::Body, 90), ("prompt", Slot::Body, 90)],
        _ => &[
            ("command", Slot::Body, 50),
            ("host", Slot::Body, 50),
            ("description", Slot::Body, 50),
            ("pattern", Slot::Body, 30),
            ("query", Slot::Body, 30),
            ("url", Slot::Body, 30),
        ],
    }
}

fn input_slot(key: &str) -> Slot {
    match key {
        "edits" => Slot::Edits,
        "questions" => Slot::Questions,
        "file_path" | "path" | "notebook_path" => Slot::Path,
        "replace_all" | "dangerouslyDisableSandbox" => Slot::Flag,
        _ => Slot::Any,
    }
}

fn tool_input(draw: &mut Draw, tool: &str) -> Value {
    match draw.below(25) {
        0 => return anything(draw),
        1 => {
            let first = body(draw);
            let second = draw.text(3);
            return json!([first, draw.number(), null, "", {"a": second, "__proto__": {"b": 1}, "toString": 2}, [1, "b"]]);
        }
        _ => {}
    }
    let mut object = Map::new();
    for (key, slot, percent) in tool_slots(tool) {
        if draw.chance(*percent) {
            let value = slot_value(draw, *slot);
            object.insert((*key).to_owned(), value);
        }
    }
    if draw.chance(35) {
        for _ in 0..=draw.below(3) {
            let key = *draw.pick(INPUT_KEYS);
            let value = slot_value(draw, input_slot(key));
            object.insert(key.to_owned(), value);
        }
    }
    Value::Object(object)
}

fn task(draw: &mut Draw) -> Value {
    match draw.below(12) {
        0 => Value::Null,
        1 => json!([]),
        2 => json!(draw.text(3)),
        3 => json!(draw.below(9)),
        _ => {
            let mut object = Map::new();
            let id = json!(draw.text(3));
            insert(draw, &mut object, "id", id);
            if draw.chance(80) {
                let kind = if draw.chance(85) {
                    json!(*draw.pick(TASK_TYPES))
                } else {
                    anything(draw)
                };
                object.insert("type".to_owned(), kind);
            }
            if draw.chance(75) {
                let state = match draw.below(8) {
                    0 => Value::Null,
                    1 => anything(draw),
                    _ => json!(*draw.pick(TASK_STATES)),
                };
                object.insert("status".to_owned(), state);
            }
            Value::Object(object)
        }
    }
}

fn background_tasks(draw: &mut Draw) -> Value {
    if draw.chance(10) {
        return anything(draw);
    }
    let count = draw.below(7);
    Value::Array((0..count).map(|_| task(draw)).collect())
}

fn session_value(draw: &mut Draw) -> Value {
    match draw.below(10) {
        0..=6 => json!(HOOK_SESSION),
        7 => json!(format!("s{}", draw.below(100))),
        _ => text_field(draw, 80),
    }
}

fn put(draw: &mut Draw, fields: &mut Vec<(String, Value)>, key: &str, value: Value, percent: u32) {
    if draw.chance(percent) {
        fields.push((key.to_owned(), value));
    }
}

fn hook_fields(draw: &mut Draw) -> Vec<(String, Value)> {
    let mut fields = Vec::new();
    if draw.chance(8) {
        let pacha = text_field(draw, 40);
        put(draw, &mut fields, "pacha", pacha, 95);
        let argument = text_field(draw, 400);
        put(draw, &mut fields, "argument", argument, 70);
    }
    let session = session_value(draw);
    put(draw, &mut fields, "session_id", session, 95);
    let name = if draw.chance(45) {
        json!("PermissionRequest")
    } else if draw.chance(90) {
        json!(*draw.pick(EVENTS))
    } else {
        anything(draw)
    };
    put(draw, &mut fields, "hook_event_name", name, 95);
    let tool = *draw.pick(TOOLS);
    let tool_name = if tool.is_empty() && draw.chance(50) {
        anything(draw)
    } else {
        json!(tool)
    };
    put(draw, &mut fields, "tool_name", tool_name, 92);
    let input = tool_input(draw, tool);
    put(draw, &mut fields, "tool_input", input, 92);
    for (key, max) in [
        ("cwd", 1000),
        ("session_title", 200),
        ("source", 40),
        ("reason", 40),
        ("notification_type", 60),
        ("message", 400),
        ("error", 60),
        ("error_details", 400),
        ("pacha_request", 64),
    ] {
        let value = text_field(draw, max);
        put(draw, &mut fields, key, value, 45);
    }
    let last = if draw.chance(85) {
        json!(tail_text(draw))
    } else {
        anything(draw)
    };
    put(draw, &mut fields, "last_assistant_message", last, 50);
    let tasks = background_tasks(draw);
    put(draw, &mut fields, "background_tasks", tasks, 50);
    let clipped = if draw.chance(60) {
        json!(true)
    } else {
        anything(draw)
    };
    put(draw, &mut fields, "pacha_clipped", clipped, 20);
    fields
}

fn shuffle<T>(draw: &mut Draw, items: &mut [T]) {
    for index in (1..items.len()).rev() {
        let span = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let other = usize::try_from(draw.below(span)).unwrap_or(0);
        items.swap(index, other);
    }
}

const BROKEN_HOOKS: &[&str] = &[
    "{\"session_id\":\"bad\\q\",\"cwd\":\"tab\there\",\"hook_event_name\":\"Stop\"",
    "{\"session_id\" :\t\"x\\u12\", \"error\": \"e\\\"rr\"",
    "{\"session_id\":\"a\\\nb\",\"session_id\":\"ok\"",
    "{\"session_id\":\"s\",\"tool_input\":{\"cwd\":\"inner\"},\"cwd\":\"outer\"",
    "{\"session_id\":\"a\",\"session_id\":\"b\",\"hook_event_name\":\"PermissionRequest\",\"tool_name\":\"Other\",\"tool_input\":{\"a\":\"1\",\"b\":\"2\",\"a\":\"3\"}}",
    "{\"session_id\":\"\",\"hook_event_name\":\"Stop\"",
    "{\"session_id\":\"\\u0000\",\"pacha_request\":\"\\ud83d\\ude00 r\"",
    "{\"session_id\":\"\\ud83d\\ud83d\",\"session_title\":\"\u{2028}\"",
    "{\"hook_event_name\":\"Stop\",\"session_id\":\"s\"\u{a0}",
];

fn junk_hook(draw: &mut Draw) -> String {
    match draw.below(6) {
        0 => junk_source(draw),
        1 => (*draw.pick(&[
            "null",
            "42",
            "true",
            "\"text\"",
            "[]",
            "[{\"session_id\":\"s\"}]",
            "-0",
            "{}",
        ]))
        .to_owned(),
        2 => {
            r#"{"session_id":"s","hook_event_name":"Stop","last_assistant_message":"done \ud800"}"#
                .to_owned()
        }
        3 => (*draw.pick(BROKEN_HOOKS)).to_owned(),
        4 => {
            let count = *draw.pick(&[39, 40, 41]);
            format!("{{\"session_id\":\"{}\"", "😀".repeat(count))
        }
        _ => format!(
            "{{\"session_id\":\"s{}\",\"cwd\":\"/x\",\"hook_event_name\":\"Stop\"",
            draw.below(9)
        ),
    }
}

fn break_hook(draw: &mut Draw, source: String) -> String {
    match draw.below(100) {
        0..=9 => {
            let count = u32::try_from(source.chars().count()).unwrap_or(u32::MAX);
            let keep = usize::try_from(draw.below(count)).unwrap_or(0);
            source.chars().take(keep).collect()
        }
        10..=14 => junk_hook(draw),
        15 | 16 => format!("{source}{}", draw.pick(&["x", ",", "}", "\u{a0}"])),
        17 | 18 => format!(
            "{}{source}{}",
            draw.pick(&[" ", "\n", "\t", "\u{feff}"]),
            draw.pick(&["", " ", "\n\r"])
        ),
        _ => source,
    }
}

fn hook_source(draw: &mut Draw) -> String {
    let mut fields = hook_fields(draw);
    if draw.chance(25) {
        shuffle(draw, &mut fields);
    }
    let mut object: Map<String, Value> = fields.into_iter().collect();
    extras(draw, &mut object);
    let source = emit(draw, &Value::Object(object));
    break_hook(draw, source)
}

fn units(value: Option<&Value>) -> usize {
    value
        .and_then(Value::as_str)
        .map_or(0, |text| text.encode_utf16().count())
}

fn tally(seen: &mut BTreeMap<&'static str, usize>, source: &str, answer: &Value) {
    let mut note = |name: &'static str| *seen.entry(name).or_default() += 1;
    let Some(answer) = answer.as_object() else {
        note("null");
        return;
    };
    if answer.contains_key("command") {
        note("command");
        return;
    }
    let count = |name: &str| answer.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    if answer.get("partial") == Some(&json!(true)) {
        note("salvaged");
    } else if LONE_HALVES.iter().any(|half| source.contains(half)) {
        note("lone half read");
    }
    if count("backgroundAgents") > 0.0 {
        note("agents");
    }
    if count("backgroundTasks") > 0.0 {
        note("tasks");
    }
    let Some(request) = answer.get("request").and_then(Value::as_object) else {
        return;
    };
    match request.get("kind").and_then(Value::as_str) {
        Some("question") => note("question"),
        Some("plan") => note("plan"),
        Some("command") => note("command request"),
        Some("edit") => note("edit"),
        Some("write") => note("write"),
        _ => note("other"),
    }
    if request.get("truncated") == Some(&json!(true)) {
        note("truncated");
    }
    let lines = request
        .get("lines")
        .and_then(Value::as_array)
        .map_or_default(Vec::as_slice);
    if lines.len() >= 1999 {
        note("full");
    }
    if lines.iter().any(|line| units(line.get("text")) >= 11_996) {
        note("wide");
    }
    let removed = lines
        .iter()
        .filter(|line| line.get("tone") == Some(&json!("removed")))
        .count();
    if removed >= 999 {
        note("split");
    }
    let labelled = request
        .get("questions")
        .and_then(Value::as_array)
        .is_some_and(|questions| {
            questions.iter().any(|question| {
                question
                    .get("labels")
                    .and_then(Value::as_array)
                    .is_some_and(|labels| !labels.is_empty())
            })
        });
    if labelled {
        note("labels");
    }
}

#[test]
fn parse_hook_agrees() {
    let js = Js::new();
    let mut seen = BTreeMap::new();
    if agree("parse_hook_agrees", 75, HOOK_CASES, |draw| {
        let source = hook_source(draw);
        let javascript = js.call("reader.parseHook", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_hook(&source)).unwrap();
        tally(&mut seen, &source, &javascript);
        (json!(source), javascript, rust)
    }) {
        for (name, floor) in [
            ("null", 358),
            ("command", 121),
            ("salvaged", 286),
            ("lone half read", 648),
            ("agents", 58),
            ("tasks", 430),
            ("command request", 123),
            ("edit", 120),
            ("write", 68),
            ("question", 63),
            ("plan", 55),
            ("other", 314),
            ("truncated", 131),
            ("full", 16),
            ("wide", 22),
            ("split", 13),
            ("labels", 16),
        ] {
            let count = seen.get(name).copied().unwrap_or(0);
            assert!(count >= floor, "only {count} cases of {name}: {seen:?}");
        }
    }
}
