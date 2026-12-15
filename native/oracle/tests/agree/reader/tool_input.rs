use super::{EDGE_CHARS, MARKER, anything, insert, whole_text};
use pacha_oracle::Draw;
use serde_json::{Map, Value, json};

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

pub(super) fn tail_text(draw: &mut Draw) -> String {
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

pub(super) fn tool_input(draw: &mut Draw, tool: &str) -> Value {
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
