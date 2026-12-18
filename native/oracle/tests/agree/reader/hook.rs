use super::tool_input::{tail_text, tool_input};
use super::{LONE_HALVES, anything, emit, extras, insert, junk_source, text_field};
use crate::place::Counts;
use pacha_core::js;
use pacha_core::reader::parse_hook;
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Map, Value, json};

const HOOK_CASES: usize = 5000;

const MINIMUMS: &[(&str, u64)] = &[
    ("null", 345),
    ("command", 121),
    ("salvaged", 299),
    ("raw salvaged text", 10),
    ("salvaged past a backslash before a line end", 11),
    ("empty salvaged session", 9),
    ("lone half read", 647),
    ("agents", 58),
    ("tasks", 430),
    ("command request", 123),
    ("edit", 120),
    ("write", 68),
    ("question", 63),
    ("plan", 55),
    ("other", 315),
    ("truncated", 131),
    ("full", 16),
    ("wide", 22),
    ("split", 13),
    ("labels", 16),
    ("replace_all", 20),
    ("sandbox line", 9),
    ("budget over several edits", 5),
];

const MAX_LINES: usize = 2000;

const SALVAGED: &[&str] = &[
    "sessionId",
    "event",
    "cwd",
    "title",
    "notificationType",
    "error",
    "requestId",
];

const ESCAPED_LINE_ENDS: &[&str] = &["\\\n", "\\\r", "\\\u{2028}", "\\\u{2029}"];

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
    "{\"session_id\":\"s\",\"cwd\":\"a\\\rb\",\"cwd\":\"/c\"",
    "{\"session_id\":\"x\\\u{2028}y\",\"session_id\":\"z\"",
    "{\"session_id\":\"\",\"cwd\":\"/x\",\"session_id\":\"later\"",
    "{\"session_id\":\"s\\x\",\"error\":\"\u{1}\"",
];

fn junk_hook(draw: &mut Draw) -> String {
    match draw.below(9) {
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
        3..=6 => (*draw.pick(BROKEN_HOOKS)).to_owned(),
        7 => {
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

fn raw_text(source: &str, answer: &Map<String, Value>) -> bool {
    SALVAGED
        .iter()
        .filter_map(|name| answer.get(*name).and_then(Value::as_str))
        .any(|value| {
            let quoted = format!("\"{value}\"");
            source.contains(&quoted) && js::parse(&quoted).is_none()
        })
}

fn escaped_line_end(source: &str) -> bool {
    ESCAPED_LINE_ENDS.iter().any(|end| {
        source.match_indices(end).any(|(at, _)| {
            source
                .get(..at)
                .is_some_and(|head| head.chars().rev().take_while(|c| *c == '\\').count() % 2 == 0)
        })
    })
}

fn is_line(line: &Value, text: &str, tone: &str) -> bool {
    line.get("text") == Some(&json!(text)) && line.get("tone") == Some(&json!(tone))
}

fn shared_budget(lines: &[Value]) -> bool {
    let tones: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.get("tone").and_then(Value::as_str))
        .collect();
    let lines_in = |wanted: &str| tones.iter().filter(|tone| **tone == wanted).count();
    let room = MAX_LINES.saturating_sub(lines_in("muted"));
    let removed = room.div_ceil(2);
    let second_edit = tones.windows(2).any(|pair| pair == ["added", "removed"]);
    second_edit && (lines_in("removed") == removed || lines_in("added") == room - removed)
}

fn tally_request(counts: &mut Counts, request: &Map<String, Value>) {
    let kind = request.get("kind").and_then(Value::as_str);
    match kind {
        Some("question") => counts.add("question"),
        Some("plan") => counts.add("plan"),
        Some("command") => counts.add("command request"),
        Some("edit") => counts.add("edit"),
        Some("write") => counts.add("write"),
        _ => counts.add("other"),
    }
    if request.get("truncated") == Some(&json!(true)) {
        counts.add("truncated");
    }
    let lines = request
        .get("lines")
        .and_then(Value::as_array)
        .map_or_default(Vec::as_slice);
    if lines.len() >= MAX_LINES - 1 {
        counts.add("full");
    }
    if lines.iter().any(|line| units(line.get("text")) >= 11_996) {
        counts.add("wide");
    }
    let removed = lines
        .iter()
        .filter(|line| line.get("tone") == Some(&json!("removed")))
        .count();
    if removed >= 999 {
        counts.add("split");
    }
    if kind == Some("edit")
        && lines
            .iter()
            .any(|line| is_line(line, "replace_all: true", "muted"))
    {
        counts.add("replace_all");
    }
    if kind == Some("command")
        && lines
            .iter()
            .any(|line| is_line(line, "dangerouslyDisableSandbox: true", "removed"))
    {
        counts.add("sandbox line");
    }
    if kind == Some("edit") && shared_budget(lines) {
        counts.add("budget over several edits");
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
        counts.add("labels");
    }
}

fn tally(counts: &mut Counts, source: &str, answer: &Value) {
    let Some(answer) = answer.as_object() else {
        counts.add("null");
        if js::parse(source).is_none() && source.contains("\"session_id\":\"\"") {
            counts.add("empty salvaged session");
        }
        return;
    };
    if answer.contains_key("command") {
        counts.add("command");
        return;
    }
    let count = |name: &str| answer.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    if answer.get("partial") == Some(&json!(true)) {
        counts.add("salvaged");
        if raw_text(source, answer) {
            counts.add("raw salvaged text");
        }
        if escaped_line_end(source) {
            counts.add("salvaged past a backslash before a line end");
        }
    } else if LONE_HALVES.iter().any(|half| source.contains(half)) {
        counts.add("lone half read");
    }
    if count("backgroundAgents") > 0.0 {
        counts.add("agents");
    }
    if count("backgroundTasks") > 0.0 {
        counts.add("tasks");
    }
    if let Some(request) = answer.get("request").and_then(Value::as_object) {
        tally_request(counts, request);
    }
}

#[test]
fn parse_hook_agrees() {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree("parse_hook_agrees", 75, HOOK_CASES, |draw| {
        let source = hook_source(draw);
        let javascript = js.call("reader.parseHook", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(parse_hook(&source)).unwrap();
        tally(&mut counts, &source, &javascript);
        (json!(source), javascript, rust)
    });
    counts.close("parse_hook_agrees", covered, MINIMUMS);
}
