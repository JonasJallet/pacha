use super::{CASES, finish};
use crate::place::Counts;
use pacha_core::reader::last_ai_title;
use pacha_oracle::{Draw, Js, agree};
use serde_json::json;

const MINIMUMS: &[(&str, u64)] = &[
    ("readable", 604),
    ("accepted at the limit", 124),
    ("rejected past the limit", 244),
    ("backslash before a line end at the limit", 44),
];

const REPEATS: usize = 400;

const LINE_ENDS: &[&str] = &["\n", "\r", "\u{2028}", "\u{2029}"];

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

struct Edge {
    repetitions: usize,
    broken: bool,
}

fn edge_line(draw: &mut Draw) -> (String, Edge) {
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
        used += emoji.encode_utf16().count();
        pieces.push(emoji);
        pieces.extend(tail);
    }
    let broken = draw.chance(10);
    if broken {
        pieces.push("\\");
        pieces.push(*draw.pick(LINE_ENDS));
    }
    let edge = Edge {
        repetitions: used,
        broken,
    };
    (format!("{{\"aiTitle\":\"{}\"}}", pieces.concat()), edge)
}

fn title_text(draw: &mut Draw) -> (String, Option<Edge>) {
    if draw.chance(30) {
        let (line, edge) = edge_line(draw);
        return (line, Some(edge));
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
    (out.join(*draw.pick(&["\n", "\n", " ", ""])), None)
}

#[test]
fn last_ai_title_agrees() {
    let js = Js::new();
    let mut counts = Counts::default();
    let covered = agree("last_ai_title_agrees", 74, CASES, |draw| {
        let (source, edge) = title_text(draw);
        let javascript = js.call("reader.lastAiTitle", &[json!(source)]).unwrap();
        let rust = serde_json::to_value(last_ai_title(&source)).unwrap();
        if !javascript.is_null() {
            counts.add("readable");
        }
        if javascript
            .as_str()
            .is_some_and(|title| (399..=400).contains(&title.encode_utf16().count()))
        {
            counts.add("accepted at the limit");
        }
        match edge {
            Some(edge) if javascript.is_null() && edge.broken => {
                counts.add("backslash before a line end at the limit");
            }
            Some(edge) if javascript.is_null() && edge.repetitions > REPEATS => {
                counts.add("rejected past the limit");
            }
            _ => {}
        }
        (json!(source), javascript, rust)
    });
    finish(&counts, "last_ai_title_agrees", covered, MINIMUMS);
}
