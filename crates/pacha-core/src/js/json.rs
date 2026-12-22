use super::number_to_string;
use serde::Deserialize;
use serde_json::Value;

pub const JSON_DEPTH: usize = 600;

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

fn within_depth(source: &str) -> bool {
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;
    for &byte in source.as_bytes() {
        if escaped {
            escaped = false;
        } else if in_string {
            match byte {
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > JSON_DEPTH {
                        return false;
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    true
}

pub fn parse_bounded(source: &str) -> Option<Value> {
    if !within_depth(source) {
        return None;
    }
    let mut deserializer = serde_json::Deserializer::from_str(source);
    deserializer.disable_recursion_limit();
    let value = Value::deserialize(&mut deserializer).ok()?;
    deserializer.end().ok()?;
    Some(value)
}

pub fn parse(source: &str) -> Option<Value> {
    parse_bounded(&mend_lone_halves(source))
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
    fn a_lone_half_in_json_becomes_a_replacement_character() {
        assert_eq!(
            parse(r#"{"a":"x\ud800y"}"#),
            Some(json!({"a": "x\u{fffd}y"}))
        );
        assert_eq!(parse(r#""\udc00😀""#), Some(json!("\u{fffd}😀")));
        assert_eq!(parse(r#""\\ud800""#), Some(json!("\\ud800")));
        assert_eq!(parse(r#""😀""#), Some(json!("😀")));
        assert_eq!(parse("{"), None);
    }

    #[test]
    fn json_is_written_like_javascript() {
        let source = "{\"b\":1,\"a\":[1.0,\"x\\u0001\u{2028}é\",null,true,-0,1e21]}";
        let value = parse(source).unwrap();
        assert_eq!(
            stringify(&value),
            "{\"b\":1,\"a\":[1,\"x\\u0001\u{2028}é\",null,true,0,1e+21]}"
        );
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
}
