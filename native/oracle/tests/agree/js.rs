use crate::place::Counts;
use pacha_core::js;
use pacha_oracle::{Draw, Js, agree, agree_strictly, any_key, any_value, revivable};
use serde_json::json;

const MATH: &str = r"
globalThis.__math = (op, a, b, c) => {
    const [x, y, z] = [a, b, c].map(__revive);
    const value = op === 'max' ? Math.max(x, y) : op === 'min' ? Math.min(x, y)
        : op === 'sign' ? Math.sign(x) : op === 'round' ? Math.round(x) : Math.max(y, Math.min(x, z));
    return [String(value), Object.is(value, -0)];
};
";

const OPERATIONS: &[&str] = &["max", "min", "sign", "round", "clamp"];

const MARKS: &[f64] = &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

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
                    any_key(draw)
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
    agree("rounding_agrees_with_math_round", 2, 2_000, |draw| {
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
    agree("writing_numbers_agrees_with_string", 3, 2_000, |draw| {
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
    agree("reading_numbers_agrees_with_number", 4, 2_000, |draw| {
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
    agree("reading_json_agrees_with_json_parse", 5, 2_000, |draw| {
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
    agree(
        "writing_json_agrees_with_json_stringify",
        6,
        2_000,
        |draw| {
            let value = any_value(draw, 3);
            (
                value.clone(),
                js.call("JSON.stringify", std::slice::from_ref(&value))
                    .unwrap(),
                json!(js::stringify(&value)),
            )
        },
    );
}

#[test]
fn values_become_strings_like_string() {
    let js = Js::new();
    agree("values_become_strings_like_string", 7, 2_000, |draw| {
        let value = any_value(draw, 3);
        (
            value.clone(),
            js.call("String", std::slice::from_ref(&value)).unwrap(),
            json!(js::to_js_string(&value)),
        )
    });
}

fn math_number(draw: &mut Draw, halves: bool) -> f64 {
    if halves && draw.chance(25) {
        let whole = f64::from(draw.below(1_000_001));
        let whole = if draw.chance(50) { -whole } else { whole };
        return whole + *draw.pick(&[0.5, -0.5]);
    }
    match draw.below(100) {
        0..=84 => draw.number(),
        85..=94 => *draw.pick(&[0.0, -0.0]),
        _ => *draw.pick(MARKS),
    }
}

#[test]
fn js_math_agrees() {
    let js = Js::new();
    js.eval(MATH).unwrap();
    let mut counts = Counts::default();
    let covered = agree_strictly("js_math_agrees", 4101, 3_000, |draw| {
        let op = *draw.pick(OPERATIONS);
        let halves = op == "round";
        let a = math_number(draw, halves);
        let b = math_number(draw, halves);
        let c = math_number(draw, halves);
        let value = match op {
            "max" => js::max(a, b),
            "min" => js::min(a, b),
            "sign" => js::sign(a),
            "round" => js::round_half_up(a),
            _ => js::clamp(a, b, c),
        };
        let negative = value == 0.0 && value.is_sign_negative();
        if value.is_nan() {
            counts.add("nan");
        }
        if negative {
            counts.add("negative zero");
        }
        if halves && a.fract() != 0.0 && (a * 2.0).fract() == 0.0 {
            counts.add("half");
        }
        if value.is_infinite() {
            counts.add("infinite");
        }
        if value.is_finite() && value.abs() > 9_007_199_254_740_992.0 {
            counts.add("beyond 2^53");
        }
        let input = [json!(op), revivable(a), revivable(b), revivable(c)];
        (
            json!(input),
            js.call("__math", &input).unwrap(),
            json!([js::number_to_string(value), negative]),
        )
    });
    counts.close(
        "js_math_agrees",
        covered,
        &[
            ("nan", 47),
            ("negative zero", 153),
            ("half", 100),
            ("infinite", 38),
            ("beyond 2^53", 107),
        ],
    );
}

#[test]
fn text_lengths_agree() {
    let js = Js::new();
    js.eval("globalThis.lengthOf = text => text.length")
        .unwrap();
    agree("text_lengths_agree", 8, 2_000, |draw| {
        let text = draw.text(40);
        (
            json!(text),
            js.call("lengthOf", &[json!(text)]).unwrap(),
            json!(js::utf16_len(&text)),
        )
    });
}

#[test]
fn quickjs_reads_json_as_deep_as_the_core() {
    let reads = |depth: usize| {
        Js::new()
            .eval(&format!(
                "JSON.parse('['.repeat({depth}) + ']'.repeat({depth})), true"
            ))
            .is_ok()
    };
    let (mut low, mut high): (usize, usize) = (1, 100_000);
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if reads(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let max = low;
    eprintln!(
        "quickjs_reads_json_as_deep_as_the_core: QuickJS {max}, core {}",
        js::JSON_DEPTH
    );
    assert!(reads(max));
    assert!(js::JSON_DEPTH <= max);
}
