use pacha_core::text::{self, Format};
use pacha_core::time::{self, Millis};
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Value, json};

const CASES: usize = 2000;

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
    agree("one_line", 4001, CASES, |draw| {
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
    agree("clip", 4002, CASES, |draw| {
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
    agree("clip_end", 4003, CASES, |draw| {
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
    agree("truncate", 4004, CASES, |draw| {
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
    agree("folder_of", 4005, CASES, |draw| {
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
    agree("fill", 4006, CASES, |draw| {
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
    agree("format", 4007, CASES, |draw| {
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
    agree("format_duration", 4008, CASES, |draw| {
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

#[test]
fn format_clock_agrees() {
    let js = Js::new();
    agree("format_clock", 4009, CASES, |draw| {
        let mut at = (i64::from(draw.next()) * 1000 + i64::from(draw.below(1000)))
            % 3_155_760_000_000
            + 946_684_800_000;
        if draw.chance(30) {
            at = at / 60_000 * 60_000;
        }
        let offset = js
            .eval(&format!("-new Date({at}).getTimezoneOffset()"))
            .unwrap()
            .as_i64()
            .unwrap();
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
