use crate::place::Counts;
use pacha_core::text::{self, Format};
use pacha_core::time::{self, Millis};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Value, json};

const CASES: usize = 2000;

const MESSAGE_CASES: usize = 3000;

const SENTENCE_MINIMUMS: &[(&str, u64)] = &[("a sentence", 1460), ("no sentence", 39)];

const QUESTION_MINIMUMS: &[(&str, u64)] = &[("a question", 222), ("no question", 1277)];

const QUESTION_END_MINIMUMS: &[(&str, u64)] =
    &[("ends with a question", 221), ("ends otherwise", 1279)];

const DURATION_EDGES: &[i64] = &[3_600_000, 86_400_000, 172_800_000];

const DAY: i64 = 86_400_000;

const SHIFT_BEFORE_1970: i64 = 4_102_444_800_000;

const PATH_PIECES: &[&str] = &[
    "/", "/", "\\", "\\", "C:", "c:", "D:/", "\\\\", "//", "a", "b", "dev", "x y", " ", ".", "..",
    "é", "猫", "1:", ":",
];

const TEMPLATE_PIECES: &[&str] = &[
    "{m}", "{h}", "{x}", "{}", "{m", "m}", "{{m}}", "{ m}", "{mm}", "{d}", "{é}", "{_}", "{9}",
    "{m}{h}", "a", " ", "min", ", ", "“", "🐱", "{", "}",
];

const FORMAT_KEYS: &[&str] = &[
    "now", "minutes", "hours", "dayHours", "days", "quote", "list", "detail",
];

const EXTRA_KEYS: &[&str] = &["other", "__proto__", "", "Quote", "toString"];

const MARKERS: &[&str] = &[
    "- ", "* ", "+ ", "1. ", "2) ", "10. ", "# ", "## ", "> ", ">> ", "#> ", "  - ", " 3) ",
    "\t* ", "-", "*", "1.", "#", "-\t", "1)\u{a0}", "- - ", "1.2. ", "a. ", "-\r",
];

const FENCES: &[&str] = &[
    "```",
    "~~~",
    "```rust",
    "  ```",
    "~~~~",
    "\t~~~",
    "``",
    "~~",
    "` ``",
    "\u{3000}```",
];

const WORDS: &[&str] = &[
    "it",
    "is",
    "done",
    "Shall",
    "we",
    "go",
    "on",
    "run",
    "tests",
    "x",
    "42",
    "app.config.js",
    "src/*.js",
    "app_config",
    "__init__.py",
    "a_b_",
    "_x",
    "x_",
    "猫",
    "é",
    "ー",
    "e\u{301}",
    "🐱",
    "yes/no",
    "A:",
    "B:",
    "Why",
    "1.",
    "a.b",
];

const EMPHASIS: &[&str] = &[
    "*", "**", "***", "****", "*****", "******", "_", "__", "___", "____", "_____", "*_", "_**",
    "**_*",
];

const BEFORE: &[&str] = &[
    "", "", " ", "(", "«", "\"", "'", "\t", "\u{a0}", "a", "7", "?", "!", ".", ":", ")", "»", "[",
    "#", "\u{1}", "`",
];

const AFTER: &[&str] = &[
    "", "", " ", ")", ".", ",", ";", ":", "!", "?", "»", "\"", "'", "(", "«", "a", "1", "-",
    "\u{3000}", "\u{1}", "`", "\r",
];

const SPANS: &[&str] = &[
    "`code`",
    "`_boot`",
    "`**`",
    "`0`",
    "`12`",
    "``",
    "`",
    "```",
    "``x``",
    "`a`b`",
    "` `",
    "`?`",
    "`a",
    "`a ``b`",
    "`**x**`",
    "`(x)`",
    "\u{1}0\u{1}",
    "\u{1}1\u{1}",
    "\u{1}",
    "\u{1}00\u{1}",
    "\u{1}99999999999999999999\u{1}",
    "`\u{1}0\u{1}`",
    "`a`1\u{1}",
    "\u{1}0\u{1}1\u{1}",
];

const ENDS: &[&str] = &[
    ".", "!", "?", "…", "？", "?!", "!?", "??", "...", ":", ".)", "?)", "?\"", "?»", "?**", "?*",
    ".__", "?`", "？*",
];

const MARKS: &[&str] = &[
    "?", "!", "?!", "!!", "???", "?!?", "!?", "？", "?.", "?)", "?*", "*?*",
];

const TAILS: &[&str] = &[
    " (yes/no)",
    "(y/n)",
    " (a (b))",
    " ()",
    " (x) ",
    " (x)\t",
    ")",
    "(",
    " [a]",
    " (a) (b)",
    "(?)",
    " (ok?)",
    " (a))",
    " ((a)",
    "\u{a0}(**b**)\r",
];

const BLANKS: &[&str] = &[
    " ", "  ", "\t", "\r", " \r", "\u{a0}", "\u{3000}", "\u{2028}", "\u{feff}", "\u{85}",
    "\u{202f}",
];

const ONLY_MARKUP: &[&str] = &[
    "**", "__", "***", "* * *", "- **", "> ``", "` `", "#", "## ", "- ", "1. ", "`", "*_*", "> ",
    "_",
];

fn from_pieces(draw: &mut Draw, pieces: &[&str], longest: u32) -> String {
    let mut out = String::new();
    for _ in 0..draw.below(longest + 1) {
        if draw.chance(10) {
            out.push_str(&draw.text(3));
        } else {
            out.push_str(draw.pick(pieces));
        }
    }
    out
}

fn glued(draw: &mut Draw) -> String {
    let mut out = String::from(*draw.pick(BEFORE));
    out.push_str(draw.pick(EMPHASIS));
    if draw.chance(25) {
        out.push_str(draw.pick(SPANS));
    } else {
        out.push_str(draw.pick(WORDS));
    }
    if draw.chance(25) {
        out.push_str(draw.pick(ENDS));
    }
    if draw.chance(80) {
        out.push_str(draw.pick(EMPHASIS));
    }
    out.push_str(draw.pick(AFTER));
    out
}

fn message_piece(draw: &mut Draw, line: &mut String) {
    match draw.below(15) {
        0..=3 => {
            if !line.is_empty() && draw.chance(80) {
                line.push(' ');
            }
            line.push_str(draw.pick(WORDS));
        }
        4..=6 => {
            let glued = glued(draw);
            line.push_str(&glued);
        }
        7 => line.push_str(draw.pick(SPANS)),
        8 | 9 => {
            line.push_str(draw.pick(ENDS));
            if draw.chance(70) {
                line.push_str(draw.pick(BLANKS));
            }
        }
        10 => line.push_str(draw.pick(BLANKS)),
        11 => {
            let noise = draw.text(4);
            line.push_str(&noise);
        }
        12 => line.push_str(draw.pick(EMPHASIS)),
        13 => line.push_str(draw.pick(TAILS)),
        _ => line.push_str(draw.pick(MARKS)),
    }
}

fn message_line(draw: &mut Draw) -> String {
    let mut line = String::new();
    match draw.below(14) {
        0 | 1 => {
            line.push_str(draw.pick(FENCES));
            if draw.chance(30) {
                message_piece(draw, &mut line);
            }
        }
        2 => {
            for _ in 0..=draw.below(3) {
                line.push_str(draw.pick(ONLY_MARKUP));
            }
        }
        3 => {
            if draw.chance(50) {
                line.push_str(draw.pick(BLANKS));
            }
        }
        4 => {
            line.push_str(draw.pick(&["(", "[", " (", "- ("]));
            for _ in 0..=draw.below(4) {
                message_piece(draw, &mut line);
            }
            line.push_str(draw.pick(&[")", "]", ") ", "?)", ")\r"]));
        }
        _ => {
            if draw.chance(35) {
                line.push_str(draw.pick(MARKERS));
            }
            if draw.chance(10) {
                line.push_str(draw.pick(BLANKS));
            }
            for _ in 0..=draw.below(9) {
                message_piece(draw, &mut line);
            }
            if draw.chance(20) {
                line.push_str(draw.pick(TAILS));
            }
            if draw.chance(20) {
                line.push(' ');
                line.push_str(draw.pick(MARKS));
            }
            if draw.chance(25) {
                line.push_str(draw.pick(BLANKS));
            }
        }
    }
    line
}

fn message(draw: &mut Draw) -> String {
    let count = draw.below(6) + 1;
    let lines: Vec<String> = (0..count).map(|_| message_line(draw)).collect();
    lines.join("\n")
}

fn javascript_string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

fn wrong_value(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => Value::Null,
        1 => json!(draw.below(100)),
        2 => json!(true),
        3 => json!([]),
        4 => json!(["a", "b"]),
        _ => json!({"a": "b"}),
    }
}

fn quote_value(draw: &mut Draw) -> Value {
    match draw.below(8) {
        0..=3 => json!([draw.text(3), draw.text(3)]),
        4 => Value::Array(
            (0..draw.below(4))
                .map(|_| Value::String(draw.text(2)))
                .collect(),
        ),
        5 => Value::Array(vec![json!("x"), json!(draw.below(10))]),
        6 => Value::String(draw.text(3)),
        _ => wrong_value(draw),
    }
}

fn format_value(draw: &mut Draw) -> Value {
    if draw.chance(10) {
        return wrong_value(draw);
    }
    let mut map = serde_json::Map::new();
    for _ in 0..draw.below(9) {
        let key = if draw.chance(85) {
            *draw.pick(FORMAT_KEYS)
        } else {
            *draw.pick(EXTRA_KEYS)
        };
        let value = if key == "quote" {
            quote_value(draw)
        } else if draw.chance(75) {
            Value::String(from_pieces(draw, TEMPLATE_PIECES, 4))
        } else {
            wrong_value(draw)
        };
        map.insert(key.to_owned(), value);
    }
    Value::Object(map)
}

fn format_shape(format: &Format) -> Value {
    json!({
        "now": format.now,
        "minutes": format.minutes,
        "hours": format.hours,
        "dayHours": format.day_hours,
        "days": format.days,
        "quote": [format.quote.0, format.quote.1],
        "list": format.list,
        "detail": format.detail,
    })
}

fn javascript_format(js: &Js, value: &Value) -> Value {
    let source = javascript_string(&value.to_string());
    let keys = Value::from(FORMAT_KEYS).to_string();
    js.eval(&format!(
        "(v => {{ const all = {{...text.FALLBACK_FORMAT, ...text.cleanFormat(v)}}; return Object.fromEntries({keys}.map(key => [key, all[key]])); }})(JSON.parse({source}))"
    ))
    .unwrap_or_else(Value::String)
}

#[test]
fn one_line_agrees() {
    let js = Js::new();
    agree("one_line_agrees", 4001, CASES, |draw| {
        let input = draw.text(120);
        (
            json!(input),
            js.call("text.oneLine", &[json!(input)]).unwrap(),
            json!(text::one_line(&input)),
        )
    });
}

#[test]
fn clip_agrees() {
    let js = Js::new();
    agree("clip_agrees", 4002, CASES, |draw| {
        let input = draw.text(120);
        let max = draw.below(81);
        (
            json!([input, max]),
            js.call("text.clip", &[json!(input), json!(max)]).unwrap(),
            json!(text::clip(&input, max as usize)),
        )
    });
}

#[test]
fn clip_end_agrees() {
    let js = Js::new();
    agree("clip_end_agrees", 4003, CASES, |draw| {
        let input = draw.text(120);
        let max = draw.below(81);
        (
            json!([input, max]),
            js.call("text.clipEnd", &[json!(input), json!(max)])
                .unwrap(),
            json!(text::clip_end(&input, max as usize)),
        )
    });
}

#[test]
fn truncate_agrees() {
    let js = Js::new();
    agree("truncate_agrees", 4004, CASES, |draw| {
        let input = draw.text(120);
        let max = draw.below(81);
        (
            json!([input, max]),
            js.call("text.truncate", &[json!(input), json!(max)])
                .unwrap(),
            json!(text::truncate(&input, max as usize)),
        )
    });
}

#[test]
fn folder_of_agrees() {
    let js = Js::new();
    agree("folder_of_agrees", 4005, CASES, |draw| {
        let input = from_pieces(draw, PATH_PIECES, 8);
        (
            json!(input),
            js.call("text.folderOf", &[json!(input)]).unwrap(),
            json!(text::folder_of(&input)),
        )
    });
}

#[test]
fn fill_agrees() {
    let js = Js::new();
    agree("fill_agrees", 4006, CASES, |draw| {
        let template = from_pieces(draw, TEMPLATE_PIECES, 6);
        let mut vars: Vec<(&str, String)> = Vec::new();
        for name in ["m", "h", "x", "mm", "d"] {
            if draw.chance(50) {
                vars.push((name, draw.text(6)));
            }
        }
        let object: serde_json::Map<String, Value> = vars
            .iter()
            .map(|(name, value)| ((*name).to_owned(), json!(value)))
            .collect();
        let pairs: Vec<(&str, &str)> = vars
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        (
            json!([template, object]),
            js.call(
                "text.fill",
                &[json!(template), Value::Object(object.clone())],
            )
            .unwrap(),
            json!(text::fill(&template, &pairs)),
        )
    });
}

#[test]
fn format_agrees() {
    let js = Js::new();
    agree("format_agrees", 4007, CASES, |draw| {
        let value = format_value(draw);
        (
            value.clone(),
            javascript_format(&js, &value),
            format_shape(&Format::read(&value)),
        )
    });
}

#[test]
fn format_duration_agrees() {
    let js = Js::new();
    agree("format_duration_agrees", 4008, CASES, |draw| {
        let scale = *draw.pick(&[1_i64, 100, 1000, 10_000]);
        let mut duration = i64::from(draw.below(1_000_000)) * scale;
        if draw.chance(30) {
            duration = duration / 60_000 * 60_000 + *draw.pick(&[-1_i64, 0, 1]);
        }
        if draw.chance(15) {
            duration = -i64::from(draw.below(1_000_000));
        }
        let value = if draw.chance(20) {
            Value::Null
        } else {
            format_value(draw)
        };
        if draw.chance(30) {
            duration = *draw.pick(DURATION_EDGES) + *draw.pick(&[-1_i64, 0, 1]);
        }
        (
            json!([duration, value]),
            js.call("text.formatDuration", &[json!(duration), value.clone()])
                .unwrap(),
            json!(time::format_duration(
                Millis(duration),
                &Format::read(&value)
            )),
        )
    });
}

#[expect(
    clippy::unwrap_used,
    reason = "an interpreter that gives no local offset is a mistake in the test"
)]
fn local_offset(js: &Js, at: i64) -> i64 {
    js.eval(&format!("-new Date({at}).getTimezoneOffset()"))
        .unwrap()
        .as_i64()
        .unwrap()
}

fn local_midnight(js: &Js, at: i64) -> i64 {
    let day_start = (at + local_offset(js, at) * 60_000).div_euclid(DAY) * DAY;
    let guess = day_start - local_offset(js, at) * 60_000;
    day_start - local_offset(js, guess) * 60_000
}

#[test]
fn format_clock_agrees() {
    let js = Js::new();
    agree("format_clock_agrees", 4009, CASES, |draw| {
        let mut at = (i64::from(draw.next()) * 1000 + i64::from(draw.below(1000)))
            % 3_155_760_000_000
            + 946_684_800_000;
        if draw.chance(30) {
            at = at / 60_000 * 60_000;
        }
        if draw.chance(10) {
            at -= SHIFT_BEFORE_1970;
        }
        match draw.below(10) {
            0 | 1 => at = at.div_euclid(60_000) * 60_000 + 59_999,
            2 | 3 => at = local_midnight(&js, at) + *draw.pick(&[-1_i64, 0, 1]),
            _ => {}
        }
        let offset = local_offset(&js, at);
        (
            json!([at, offset]),
            js.call("text.formatClock", &[json!(at)]).unwrap(),
            json!(time::format_clock(
                Millis(at),
                i32::try_from(offset).unwrap()
            )),
        )
    });
}

#[expect(
    clippy::unwrap_used,
    reason = "an answer the interpreter cannot give is a mistake in the test"
)]
fn message_agrees(
    name: &str,
    seed: u32,
    path: &str,
    rust: impl Fn(&str) -> Value,
    [found, empty]: [&str; 2],
    minimums: &[(&str, u64)],
) {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree(name, seed, MESSAGE_CASES, |draw| {
        let input = message(draw);
        let javascript = js.call(path, &[json!(input)]).unwrap();
        if javascript == json!("") || javascript == json!(false) {
            counts.add(empty);
        } else {
            counts.add(found);
        }
        (json!(input), javascript, rust(&input))
    });
    counts.report(name);
    if covered {
        counts.check(minimums);
    }
}

#[test]
fn last_sentence_agrees() {
    message_agrees(
        "last_sentence_agrees",
        4010,
        "text.lastSentence",
        |input| json!(text::last_sentence(input)),
        ["a sentence", "no sentence"],
        SENTENCE_MINIMUMS,
    );
}

#[test]
fn final_question_agrees() {
    message_agrees(
        "final_question_agrees",
        4011,
        "text.finalQuestion",
        |input| json!(text::final_question(input)),
        ["a question", "no question"],
        QUESTION_MINIMUMS,
    );
}

#[test]
fn ends_with_question_agrees() {
    message_agrees(
        "ends_with_question_agrees",
        4012,
        "text.endsWithQuestion",
        |input| json!(text::ends_with_question(input)),
        ["ends with a question", "ends otherwise"],
        QUESTION_END_MINIMUMS,
    );
}
