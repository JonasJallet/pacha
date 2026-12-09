use serde_json::{Number, Value};

pub fn present(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

pub fn serialize_number<S: serde::Serializer>(
    value: &f64,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&number(*value), serializer)
}

pub fn serialize_optional_number<S: serde::Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serialize_number(value, serializer),
        None => serializer.serialize_none(),
    }
}

pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

pub fn head(text: &str, units: usize) -> &str {
    let mut used = 0;
    for (index, c) in text.char_indices() {
        used += c.len_utf16();
        if used > units {
            return text.get(..index).unwrap_or_default();
        }
    }
    text
}

pub fn tail(text: &str, units: usize) -> &str {
    let mut used = 0;
    for (index, c) in text.char_indices().rev() {
        used += c.len_utf16();
        if used > units {
            return text.get(index + c.len_utf8()..).unwrap_or_default();
        }
    }
    text
}

pub fn slice_units(text: &str, units: usize) -> String {
    let kept = head(text, units);
    let mut out = String::from(kept);
    let split = utf16_len(kept) < units
        && text
            .get(kept.len()..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.len_utf16() == 2);
    if split {
        out.push('\u{fffd}');
    }
    out
}

pub fn round_half_up(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else if b > a {
        b
    } else if a.is_sign_positive() {
        a
    } else {
        b
    }
}

pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else if b < a {
        b
    } else if a.is_sign_negative() {
        a
    } else {
        b
    }
}

pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else if x > 0.0 {
        1.0
    } else {
        -1.0
    }
}

pub fn clamp(value: f64, low: f64, high: f64) -> f64 {
    max(low, min(value, high))
}

fn shortest_digits(x: f64) -> String {
    let shortest = format!("{x:e}");
    let (mantissa, _) = shortest.split_once('e').unwrap_or((&shortest, ""));
    let precision = mantissa
        .chars()
        .filter(char::is_ascii_digit)
        .count()
        .saturating_sub(1);
    let closest = format!("{x:.precision$e}");
    if closest
        .parse::<f64>()
        .is_ok_and(|back| back.to_bits() == x.to_bits())
    {
        closest
    } else {
        shortest
    }
}

pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return String::from("NaN");
    }
    if x == 0.0 {
        return String::from("0");
    }
    if x.is_infinite() {
        return String::from(if x < 0.0 { "-Infinity" } else { "Infinity" });
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let scientific = shortest_digits(x.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let k = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let n = exponent + 1;
    let zeros = |count: i32| "0".repeat(usize::try_from(count).unwrap_or(0));
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", zeros(n - k))
    } else if 0 < n && n <= 21 {
        let (whole, fraction) = digits
            .split_at_checked(usize::try_from(n).unwrap_or(0))
            .unwrap_or((&digits, ""));
        format!("{whole}.{fraction}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", zeros(-n))
    } else {
        let power = n - 1;
        let power_sign = if power < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at_checked(1).unwrap_or((&digits, ""));
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        format!("{first}{fraction}e{power_sign}{}", power.unsigned_abs())
    };
    format!("{sign}{body}")
}

fn is_decimal_literal(text: &str) -> bool {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits_only = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if !digits_only(whole) || !digits_only(fraction) || whole.is_empty() && fraction.is_empty() {
        return false;
    }
    exponent.is_none_or(|exponent| {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !exponent.is_empty() && digits_only(exponent)
    })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the 64-bit mantissa carries a sticky bit so the conversion rounds like JavaScript"
)]
fn radix_value(digits: &str, radix: u32) -> f64 {
    let bits = radix.trailing_zeros();
    let mut mantissa: u64 = 0;
    let mut shift: i32 = 0;
    let mut sticky = false;
    for c in digits.chars() {
        let digit = u64::from(c.to_digit(radix).unwrap_or(0));
        if mantissa >> (64 - bits) == 0 {
            mantissa = mantissa << bits | digit;
        } else {
            shift = shift.saturating_add(i32::try_from(bits).unwrap_or(0));
            sticky |= digit != 0;
        }
    }
    if sticky {
        mantissa |= 1;
    }
    mantissa as f64 * 2f64.powi(shift)
}

pub fn to_number(text: &str) -> f64 {
    let text = trim(text);
    if text.is_empty() {
        return 0.0;
    }
    let radix = match text.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0o" | "0O") => Some(8),
        Some("0b" | "0B") => Some(2),
        _ => None,
    };
    if let Some(radix) = radix {
        let digits = text.get(2..).unwrap_or_default();
        if !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)) {
            return radix_value(digits, radix);
        }
        return f64::NAN;
    }
    match text {
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ if is_decimal_literal(text) => text.parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is a whole number no larger than 2^53 in magnitude"
)]
pub fn number(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    if x.fract() == 0.0 && x.abs() <= 9_007_199_254_740_992.0 {
        return Value::from(x as i64);
    }
    Number::from_f64(x).map_or(Value::Null, Value::Number)
}

fn hex4(bytes: &[u8], at: usize) -> Option<u32> {
    let digits = bytes.get(at..at.checked_add(4)?)?;
    if !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
}

fn escape_at(bytes: &[u8], at: usize) -> Option<u32> {
    if bytes.get(at) == Some(&b'\\') && bytes.get(at + 1) == Some(&b'u') {
        hex4(bytes, at + 2)
    } else {
        None
    }
}

fn mend_lone_halves(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut in_string = false;
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        if !in_string {
            in_string = byte == b'"';
            out.push(byte);
            i += 1;
        } else if byte == b'"' {
            in_string = false;
            out.push(byte);
            i += 1;
        } else if byte != b'\\' {
            out.push(byte);
            i += 1;
        } else if let Some(unit) = escape_at(bytes, i) {
            let paired = (0xd800..0xdc00).contains(&unit)
                && escape_at(bytes, i + 6).is_some_and(|low| (0xdc00..0xe000).contains(&low));
            if paired {
                out.extend(bytes.get(i..i + 12).unwrap_or_default());
                i += 12;
            } else if (0xd800..0xe000).contains(&unit) {
                out.extend_from_slice(b"\\ufffd");
                i += 6;
            } else {
                out.extend(bytes.get(i..i + 6).unwrap_or_default());
                i += 6;
            }
        } else {
            out.push(byte);
            if let Some(&next) = bytes.get(i + 1) {
                out.push(next);
            }
            i += 2;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

pub fn parse(source: &str) -> Option<Value> {
    serde_json::from_str(&mend_lone_halves(source)).ok()
}

fn write_json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                let code = u32::from(c);
                out.push_str("\\u00");
                out.extend(
                    [16, 1].map(|unit| char::from_digit(code / unit % 16, 16).unwrap_or('0')),
                );
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_json(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number_to_string(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(text) => write_json_string(out, text),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json(out, item);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json_string(out, key);
                out.push(':');
                write_json(out, item);
            }
            out.push('}');
        }
    }
}

pub fn stringify(value: &Value) -> String {
    let mut out = String::new();
    write_json(&mut out, value);
    out
}

pub fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(n) => number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => to_js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => String::from("[object Object]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn space_follows_javascript_not_unicode() {
        for c in [
            '\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{a0}', '\u{1680}', '\u{2000}', '\u{200a}',
            '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
        ] {
            assert!(is_space(c), "{c:?}");
        }
        for c in ['\u{85}', '\u{180e}', '\u{200b}', 'a', '_'] {
            assert!(!is_space(c), "{c:?}");
        }
    }

    #[test]
    fn trim_uses_the_javascript_spaces() {
        assert_eq!(trim("\u{feff} a b\u{3000}"), "a b");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert_eq!(trim_end(" a \u{2028}"), " a");
    }

    #[test]
    fn utf16_len_counts_an_emoji_twice() {
        assert_eq!(utf16_len("a😀é"), 4);
        assert_eq!(utf16_len(""), 0);
    }

    #[test]
    fn head_and_tail_never_split_a_pair() {
        assert_eq!(head("ab😀", 4), "ab😀");
        assert_eq!(head("ab😀", 3), "ab");
        assert_eq!(head("abc", 0), "");
        assert_eq!(tail("😀ab", 4), "😀ab");
        assert_eq!(tail("😀ab", 3), "ab");
        assert_eq!(tail("abc", 10), "abc");
    }

    #[test]
    fn slice_units_marks_a_split_pair() {
        assert_eq!(slice_units("ab😀", 3), "ab\u{fffd}");
        assert_eq!(slice_units("ab😀", 4), "ab😀");
        assert_eq!(slice_units("abc", 2), "ab");
    }

    #[test]
    fn round_half_up_matches_math_round() {
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(-2.5), -2.0);
        assert_eq!(round_half_up(1.5), 2.0);
        assert_eq!(round_half_up(-1.5), -1.0);
        assert_eq!(round_half_up(0.499_999_999_999_999_94), 0.0);
        assert_eq!(
            round_half_up(4_503_599_627_370_495.5),
            4_503_599_627_370_496.0
        );
        assert!(round_half_up(f64::NAN).is_nan());
    }

    #[test]
    fn numbers_are_written_like_javascript() {
        let cases = [
            (5.0, "5"),
            (-0.0, "0"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (0.000_001, "0.000001"),
            (1e-7, "1e-7"),
            (1.5e300, "1.5e+300"),
            (0.1 + 0.2, "0.30000000000000004"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (-2.5, "-2.5"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
        ];
        for (number, text) in cases {
            assert_eq!(number_to_string(number), text, "{number}");
        }
    }

    #[test]
    fn strings_are_read_as_numbers_like_javascript() {
        let cases = [
            (" 12 ", 12.0),
            ("", 0.0),
            ("0x1A", 26.0),
            ("1e3", 1000.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("-Infinity", f64::NEG_INFINITY),
            ("\u{a0}7\u{feff}", 7.0),
            ("0b11", 3.0),
        ];
        for (text, number) in cases {
            assert_eq!(to_number(text), number, "{text:?}");
        }
        for text in ["abc", "1_000", "-0x1A", "1e", "--1", "0x"] {
            assert!(to_number(text).is_nan(), "{text:?}");
        }
    }

    #[test]
    fn a_lone_half_in_json_becomes_a_replacement_character() {
        assert_eq!(
            parse(r#"{"a":"x\ud800y"}"#),
            Some(json!({"a": "x\u{fffd}y"}))
        );
        assert_eq!(parse(r#""\udc00😀""#), Some(json!("\u{fffd}😀")));
        assert_eq!(parse(r#""\\ud800""#), Some(json!("\\ud800")));
        assert_eq!(parse("{"), None);
    }

    #[test]
    fn json_is_written_like_javascript() {
        let value = parse("{\"b\":1,\"a\":[1.0,\"x\\u0001\u{2028}é\",null,true,-0,1e21]}").unwrap();
        assert_eq!(
            stringify(&value),
            "{\"b\":1,\"a\":[1,\"x\\u0001\u{2028}é\",null,true,0,1e+21]}"
        );
    }

    #[test]
    fn whole_numbers_stay_integers() {
        assert_eq!(number(144.0), json!(144));
        assert_eq!(number(1.5), json!(1.5));
        assert_eq!(number(f64::NAN), Value::Null);
    }

    #[test]
    fn values_become_strings_like_javascript() {
        assert_eq!(to_js_string(&json!([1, [2, null], "a"])), "1,2,,a");
        assert_eq!(to_js_string(&json!({"a": 1})), "[object Object]");
        assert_eq!(to_js_string(&json!(1.0)), "1");
        assert_eq!(to_js_string(&json!(true)), "true");
        assert_eq!(to_js_string(&Value::Null), "null");
    }

    #[test]
    fn edge_cases_agree_with_javascript() {
        let cases = [
            ("0x1fffffffffffff1", 144_115_188_075_855_860.0),
            ("0xfffffffffffffbff", 18_446_744_073_709_550_000.0),
            ("+Infinity", f64::INFINITY),
            ("1e1000", f64::INFINITY),
            ("+.5e-2", 0.005),
            ("0X1f", 31.0),
        ];
        for (text, number) in cases {
            assert_eq!(to_number(text), number, "{text:?}");
        }
        for text in ["1 2", "0x+1", ".", "e5"] {
            assert!(to_number(text).is_nan(), "{text:?}");
        }
        assert_eq!(number_to_string(123e-20), "1.23e-18");
        assert_eq!(number_to_string(-1.5e-9), "-1.5e-9");
        assert!(round_half_up(-0.2).is_sign_negative());
        assert_eq!(parse(r#""😀""#), Some(json!("😀")));
    }

    #[test]
    fn a_tie_between_shortest_digits_goes_to_the_even_one() {
        assert_eq!(
            number_to_string(1_519_179_086_687_577.0 + 0.25),
            "1519179086687577.2"
        );
        assert_eq!(
            number_to_string(-1_435_067_362_417_653.0 - 0.25),
            "-1435067362417653.2"
        );
    }

    #[test]
    fn json_numbers_are_read_to_the_nearest_double() {
        let number = |text: &str| parse(text).and_then(|value| value.as_f64());
        assert_eq!(
            number("-95736.8685720213854064431"),
            Some(-95_736.868_572_021_38)
        );
        assert_eq!(
            number("-999999999999999900000"),
            Some(-f64::from_bits(1e21_f64.to_bits() - 1))
        );
    }

    #[test]
    fn stringify_escapes_control_characters_as_javascript_does() {
        assert_eq!(
            stringify(&json!("\u{8}\u{c}\u{b}\u{0}\u{1f}")),
            "\"\\b\\f\\u000b\\u0000\\u001f\""
        );
    }

    #[test]
    fn present_treats_an_empty_text_as_absent() {
        assert_eq!(present(Some("a")), Some("a"));
        assert_eq!(present(Some("")), None);
        assert_eq!(present(None), None);
    }

    #[test]
    fn numbers_are_serialized_like_javascript() {
        #[derive(serde::Serialize)]
        struct Probe {
            #[serde(serialize_with = "serialize_number")]
            whole: f64,
            #[serde(serialize_with = "serialize_number")]
            half: f64,
            #[serde(serialize_with = "serialize_optional_number")]
            zero: Option<f64>,
            #[serde(serialize_with = "serialize_optional_number")]
            none: Option<f64>,
        }
        let probe = Probe {
            whole: 144.0,
            half: 1.5,
            zero: Some(-0.0),
            none: None,
        };
        assert_eq!(
            serde_json::to_string(&probe).unwrap(),
            r#"{"whole":144,"half":1.5,"zero":0,"none":null}"#
        );
    }

    #[test]
    fn max_and_min_follow_javascript_on_nan_and_signed_zeros() {
        assert!(max(f64::NAN, 1.0).is_nan());
        assert!(max(1.0, f64::NAN).is_nan());
        assert!(min(f64::NAN, 1.0).is_nan());
        assert!(max(0.0, -0.0).is_sign_positive());
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(max(-0.0, -0.0).is_sign_negative());
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(min(-0.0, 0.0).is_sign_negative());
        assert_eq!(max(2.0, f64::INFINITY), f64::INFINITY);
        assert_eq!(min(-3.0, 2.0), -3.0);
        assert_eq!(round_half_up(-1001.5), -1001.0);
        assert!(round_half_up(-0.4).is_sign_negative());
    }

    #[test]
    fn sign_keeps_the_zeros_and_nan() {
        assert_eq!(sign(-3.5), -1.0);
        assert_eq!(sign(1e-300), 1.0);
        assert_eq!(sign(f64::NEG_INFINITY), -1.0);
        assert!(sign(0.0) == 0.0 && sign(0.0).is_sign_positive());
        assert!(sign(-0.0) == 0.0 && sign(-0.0).is_sign_negative());
        assert!(sign(f64::NAN).is_nan());
    }

    #[test]
    fn clamp_lets_the_low_bound_win() {
        assert_eq!(clamp(5.0, 0.0, 10.0), 5.0);
        assert_eq!(clamp(-5.0, 0.0, 10.0), 0.0);
        assert_eq!(clamp(15.0, 10.0, 0.0), 10.0);
        assert!(clamp(f64::NAN, 0.0, 1.0).is_nan());
        assert!(clamp(-0.0, 0.0, 1.0).is_sign_positive());
    }
}
