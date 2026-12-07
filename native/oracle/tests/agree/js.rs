use pacha_core::js;
use pacha_oracle::{Draw, Js, agree};
use serde_json::{Value, json};

const KEYS: &[&str] = &[
    "a",
    "b",
    "name",
    "",
    " ",
    "__proto__",
    "constructor",
    "-1",
    "1.5",
    "01",
    "é",
    "猫",
];

const CONTROLS: &[char] = &[
    '\u{0}', '\u{8}', '\u{b}', '\u{c}', '\u{1f}', '\u{1}', '\u{7f}',
];

const BLANKS: &[&str] = &[" ", "\t", "\n", "\r"];

const ODD_ESCAPES: &[&str] = &[
    "\\ud800",
    "\\udc00",
    "\\uDBFF",
    "\\uDFFF",
    "\\ud83d\\udc31",
    "\\uD83D\\uDE00",
    "\\udc31\\ud83d",
    "\\ud800\\u0041",
    "\\ud800\\ud800\\udc00",
    "\\ud800\\\\",
    "\\\\u0041",
    "\\\\ud800",
    "\\\\\\ud800",
    "\\\\\\\\udc00",
    "\\u005cud800",
    "\\u0000",
    "\\u001F",
    "\\u2028",
    "\\u0022",
    "\\/",
    "\\b",
    "\\f",
    "\\n",
    "\\r",
    "\\t",
    "\\\"",
    "\\\\",
];

const BAD_ESCAPES: &[&str] = &[
    "\\x41", "\\u12", "\\U0041", "\\u00g1", "\\'", "\\ud8", "\\u", "\\a", "\\0", "\\",
];

const STRAYS: &[&str] = &[
    ",", "]", "}", "\"", ":", "[", "{", "-", "+", ".", "0", "9", "e", " ", "\u{a0}", "\u{feff}",
    "\u{b}", "\u{1}", "\t", "/", "n", "\\",
];

const EDGES: &[&str] = &[
    "0",
    "-0",
    "-0.0",
    "0.1",
    "0.30000000000000004",
    "1e21",
    "1E+21",
    "1e-7",
    "0.000001",
    "9007199254740993",
    "18446744073709551615",
    "18446744073709551616",
    "-9223372036854775809",
    "123456789012345678901234567890",
    "1.7976931348623157e308",
    "2.2250738585072014e-308",
    "5e-324",
    "4503599627370495.5",
    "0.49999999999999994",
    "1e+0",
    "1E-00",
    "100e-2",
];

const DECIMAL: &[&str] = &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const OCTAL: &[&str] = &["0", "1", "2", "3", "4", "5", "6", "7"];
const BINARY: &[&str] = &["0", "1"];
const HEX: &[&str] = &[
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f", "A", "B", "C",
    "D", "E", "F",
];

const NUMERIC: &[&str] = &[
    "0", "1", "2", "5", "9", "+", "-", ".", "e", "E", "x", "X", "o", "O", "b", "B", "a", "f", "F",
    "_", "n", ",", "Infinity", "infinity", "NaN",
];

const SPACES: &[&str] = &[
    " ", "\t", "\n", "\r", "\u{b}", "\u{c}", "\u{a0}", "\u{1680}", "\u{2000}", "\u{200a}",
    "\u{2028}", "\u{2029}", "\u{202f}", "\u{205f}", "\u{3000}", "\u{feff}", "\u{85}", "\u{180e}",
    "\u{200b}",
];

fn negative_zero(x: f64) -> bool {
    x.to_bits() == (-0.0_f64).to_bits()
}

fn with_controls(draw: &mut Draw) -> String {
    let mut text = draw.text(4);
    for _ in 0..=draw.below(3) {
        text.push(*draw.pick(CONTROLS));
        text.push_str(&draw.text(2));
    }
    text
}

fn key(draw: &mut Draw) -> String {
    let key = if draw.chance(50) {
        (*draw.pick(KEYS)).to_owned()
    } else if draw.chance(15) {
        with_controls(draw)
    } else {
        draw.text(8)
    };
    let index_like = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    if index_like { format!("k{key}") } else { key }
}

fn value(draw: &mut Draw, depth: u32) -> Value {
    match draw.below(if depth == 0 { 4 } else { 8 }) {
        0 => match draw.below(3) {
            0 => Value::Null,
            1 => Value::Bool(true),
            _ => Value::Bool(false),
        },
        1 => {
            let x = draw.number();
            if draw.chance(50) {
                js::number(x)
            } else {
                json!(x)
            }
        }
        2 | 3 if draw.chance(15) => Value::String(with_controls(draw)),
        2 | 3 => Value::String(draw.text(12)),
        4 | 5 => Value::Array((0..draw.below(5)).map(|_| value(draw, depth - 1)).collect()),
        _ => Value::Object(
            (0..draw.below(5))
                .map(|_| (key(draw), value(draw, depth - 1)))
                .collect(),
        ),
    }
}

fn blank(draw: &mut Draw, out: &mut String) {
    while draw.chance(20) {
        out.push_str(draw.pick(BLANKS));
    }
}

fn write_units(draw: &mut Draw, out: &mut String, c: char) {
    let mut units = [0; 2];
    for unit in c.encode_utf16(&mut units) {
        let hex = format!("{unit:04x}");
        out.push_str("\\u");
        out.push_str(&if draw.chance(50) {
            hex.to_uppercase()
        } else {
            hex
        });
    }
}

fn write_string(draw: &mut Draw, out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        if draw.chance(5) {
            out.push_str(draw.pick(ODD_ESCAPES));
        }
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' || draw.chance(5) => write_units(draw, out, c),
            c => out.push(c),
        }
    }
    if draw.chance(5) {
        out.push_str(draw.pick(ODD_ESCAPES));
    }
    out.push('"');
}

fn write_digits(draw: &mut Draw, out: &mut String, set: &[&str], longest: u32) {
    let count = if draw.chance(20) {
        draw.below(longest) + 1
    } else {
        draw.below(4) + 1
    };
    for _ in 0..count {
        out.push_str(draw.pick(set));
    }
}

fn write_number(draw: &mut Draw, out: &mut String) {
    if draw.chance(10) {
        out.push_str(draw.pick(EDGES));
        return;
    }
    if draw.chance(40) {
        out.push('-');
    }
    if draw.chance(30) {
        out.push('0');
    } else {
        out.push_str(draw.pick(DECIMAL.get(1..).unwrap_or(DECIMAL)));
        if draw.chance(70) {
            write_digits(draw, out, DECIMAL, 20);
        }
    }
    if draw.chance(40) {
        out.push('.');
        write_digits(draw, out, DECIMAL, 20);
    }
    if draw.chance(25) {
        out.push_str(draw.pick(&["e", "E"]));
        if draw.chance(50) {
            out.push_str(draw.pick(&["+", "-"]));
        }
        write_digits(draw, out, DECIMAL, 2);
    }
}

fn write_value(draw: &mut Draw, out: &mut String, depth: u32) {
    blank(draw, out);
    match draw.below(if depth == 0 { 4 } else { 8 }) {
        0 => out.push_str(draw.pick(&["null", "true", "false"])),
        1 => write_number(draw, out),
        2 | 3 => {
            let text = draw.text(10);
            write_string(draw, out, &text);
        }
        4 | 5 => {
            out.push('[');
            for index in 0..draw.below(5) {
                if index > 0 {
                    out.push(',');
                }
                write_value(draw, out, depth - 1);
            }
            blank(draw, out);
            out.push(']');
        }
        _ => {
            out.push('{');
            let mut names: Vec<String> = Vec::new();
            for index in 0..draw.below(5) {
                if index > 0 {
                    out.push(',');
                }
                blank(draw, out);
                let name = if !names.is_empty() && draw.chance(20) {
                    draw.pick(&names).clone()
                } else {
                    key(draw)
                };
                write_string(draw, out, &name);
                names.push(name);
                blank(draw, out);
                out.push(':');
                write_value(draw, out, depth - 1);
            }
            blank(draw, out);
            out.push('}');
        }
    }
    blank(draw, out);
}

fn corrupt(draw: &mut Draw, text: &mut String) {
    let bounds: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    let at = *draw.pick(&bounds);
    match draw.below(4) {
        0 => text.truncate(at),
        1 => text.insert_str(at, draw.pick(STRAYS)),
        2 => text.insert_str(at, draw.pick(BAD_ESCAPES)),
        _ => {
            if at < text.len() {
                text.remove(at);
            }
        }
    }
}

fn fits(run: &str) -> bool {
    let mantissa = run.split(['e', 'E']).next().unwrap_or_default();
    let underflow = |x: f64| x == 0.0 && mantissa.bytes().any(|byte| (b'1'..=b'9').contains(&byte));
    run.parse::<f64>()
        .map_or(true, |x| x.is_finite() && !underflow(x))
}

fn inside_f64(text: &str) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    let mut run = String::new();
    for c in text.chars().chain([' ']) {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E') {
            run.push(c);
        } else {
            if !fits(&run) {
                return false;
            }
            run.clear();
            in_string = c == '"';
        }
    }
    true
}

fn json_text(draw: &mut Draw) -> String {
    loop {
        let mut text = String::new();
        write_value(draw, &mut text, 3);
        if draw.chance(30) {
            corrupt(draw, &mut text);
        }
        if inside_f64(&text) {
            return text;
        }
    }
}

fn spaces(draw: &mut Draw, out: &mut String) {
    while draw.chance(25) {
        out.push_str(draw.pick(SPACES));
    }
}

fn halfway(draw: &mut Draw, width: u32) -> String {
    let mut bits = vec![true];
    bits.extend((0..52).map(|_| draw.chance(50)));
    bits.push(true);
    bits.extend((0..draw.below(80)).map(|_| false));
    if draw.chance(50) {
        bits.push(true);
    }
    let size = usize::try_from(width).unwrap_or(1);
    let mut padded = vec![false; (size - bits.len() % size) % size];
    padded.extend(bits);
    padded
        .chunks(size)
        .map(|chunk| {
            let digit = chunk
                .iter()
                .fold(0, |value, &bit| value * 2 + u32::from(bit));
            char::from_digit(digit, 1 << width).unwrap_or('0')
        })
        .collect()
}

fn numeric_text(draw: &mut Draw) -> String {
    let mut out = String::new();
    spaces(draw, &mut out);
    match draw.below(5) {
        0 => {
            for _ in 0..draw.below(10) {
                let set = if draw.chance(80) { NUMERIC } else { SPACES };
                out.push_str(draw.pick(set));
            }
        }
        1 | 2 => {
            if draw.chance(40) {
                out.push_str(draw.pick(&["+", "-"]));
            }
            if draw.chance(85) {
                write_digits(draw, &mut out, DECIMAL, 25);
            }
            if draw.chance(40) {
                out.push('.');
                if draw.chance(85) {
                    write_digits(draw, &mut out, DECIMAL, 25);
                }
            }
            if draw.chance(30) {
                out.push_str(draw.pick(&["e", "E"]));
                if draw.chance(50) {
                    out.push_str(draw.pick(&["+", "-"]));
                }
                if draw.chance(90) {
                    write_digits(draw, &mut out, DECIMAL, 3);
                }
            }
        }
        3 => {
            if draw.chance(10) {
                out.push_str(draw.pick(&["+", "-"]));
            }
            let (prefix, set, width) = *draw.pick(&[
                ("0x", HEX, 4),
                ("0X", HEX, 4),
                ("0o", OCTAL, 3),
                ("0O", OCTAL, 3),
                ("0b", BINARY, 1),
                ("0B", BINARY, 1),
            ]);
            out.push_str(prefix);
            if draw.chance(50) {
                out.push_str(&halfway(draw, width));
            } else if draw.chance(90) {
                write_digits(draw, &mut out, set, 120 / width);
            }
            if draw.chance(5) {
                out.push_str(draw.pick(NUMERIC));
            }
        }
        _ => {
            let x = draw.number();
            let written = match draw.below(3) {
                0 => js::number_to_string(x),
                1 => format!("{x}"),
                _ => format!("{x:e}"),
            };
            out.push_str(&written);
        }
    }
    spaces(draw, &mut out);
    out
}

#[test]
fn rounding_agrees_with_math_round() {
    let js = Js::new();
    js.eval("globalThis.signedRound = x => [Math.round(x), Object.is(Math.round(x), -0), Object.is(x, -0)]")
        .unwrap();
    agree("Math.round", 2, 2_000, |draw| {
        let x = draw.number();
        let rounded = js::round_half_up(x);
        (
            json!(x),
            js.call("signedRound", &[json!(x)]).unwrap(),
            json!([rounded, negative_zero(rounded), negative_zero(x)]),
        )
    });
}

#[test]
fn writing_numbers_agrees_with_string() {
    let js = Js::new();
    agree("String(number)", 3, 2_000, |draw| {
        let x = draw.number();
        (
            json!(x),
            js.call("String", &[json!(x)]).unwrap(),
            json!(js::number_to_string(x)),
        )
    });
}

#[test]
fn reading_numbers_agrees_with_number() {
    let js = Js::new();
    js.eval("globalThis.readNumber = text => { const x = Number(text); return [String(x), Object.is(x, -0)]; }")
        .unwrap();
    agree("Number", 4, 2_000, |draw| {
        let text = numeric_text(draw);
        let x = js::to_number(&text);
        (
            json!(text),
            js.call("readNumber", &[json!(text)]).unwrap(),
            json!([js::number_to_string(x), negative_zero(x)]),
        )
    });
}

#[test]
fn reading_json_agrees_with_json_parse() {
    let js = Js::new();
    assert_ne!(js.call("JSON.parse", &[json!("{")]).unwrap_err(), "");
    js.eval("globalThis.readJson = text => { try { return {read: JSON.parse(text)}; } catch (error) { return {thrown: error.name}; } }")
        .unwrap();
    agree("JSON.parse", 5, 2_000, |draw| {
        let text = json_text(draw);
        let rust = js::parse(&text).map_or_else(
            || json!({"thrown": "SyntaxError"}),
            |value| json!({ "read": value }),
        );
        (
            json!(text),
            js.call("readJson", &[json!(text)]).unwrap(),
            rust,
        )
    });
}

#[test]
fn writing_json_agrees_with_json_stringify() {
    let js = Js::new();
    agree("JSON.stringify", 6, 2_000, |draw| {
        let value = value(draw, 3);
        (
            value.clone(),
            js.call("JSON.stringify", std::slice::from_ref(&value))
                .unwrap(),
            json!(js::stringify(&value)),
        )
    });
}

#[test]
fn values_become_strings_like_string() {
    let js = Js::new();
    agree("String", 7, 2_000, |draw| {
        let value = value(draw, 3);
        (
            value.clone(),
            js.call("String", std::slice::from_ref(&value)).unwrap(),
            json!(js::to_js_string(&value)),
        )
    });
}

#[test]
fn text_lengths_agree() {
    let js = Js::new();
    js.eval("globalThis.lengthOf = text => text.length")
        .unwrap();
    agree("length", 8, 2_000, |draw| {
        let text = draw.text(40);
        (
            json!(text),
            js.call("lengthOf", &[json!(text)]).unwrap(),
            json!(js::utf16_len(&text)),
        )
    });
}
