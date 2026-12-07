use crate::js;
use serde_json::Value;

pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if js::is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    js::trim(&out).to_owned()
}

pub fn clip(text: &str, max: usize) -> &str {
    js::head(text, max)
}

pub fn clip_end(text: &str, max: usize) -> &str {
    js::tail(text, max)
}

fn as_float(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}

pub fn truncate(text: &str, max: usize) -> String {
    if js::utf16_len(text) <= max {
        return text.to_owned();
    }
    let mut cut = clip(text, max.saturating_sub(1));
    if let Some(at) = cut.rfind(' ') {
        let before = cut.get(..at).unwrap_or(cut);
        if as_float(js::utf16_len(before)) >= as_float(max) * 0.6 {
            cut = before;
        }
    }
    format!("{}…", js::trim_end(cut))
}

pub fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open + 1..).unwrap_or_default();
        let length = after
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        let name = after.get(..length).unwrap_or_default();
        if length > 0 && after.as_bytes().get(length) == Some(&b'}') {
            if let Some((_, value)) = vars.iter().rev().find(|(known, _)| *known == name) {
                out.push_str(value);
            } else {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
            rest = after.get(length + 1..).unwrap_or_default();
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn starts_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.get(1) == Some(&b':')
        && matches!(bytes.get(2), Some(b'\\' | b'/'));
    drive || path.starts_with("\\\\")
}

pub fn folder_of(path: &str) -> String {
    let separator: &[char] = if starts_windows_path(path) {
        &['\\', '/']
    } else {
        &['/']
    };
    if path.is_empty() {
        return String::new();
    }
    path.split(separator)
        .rfind(|part| !part.is_empty())
        .unwrap_or("/")
        .to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    pub now: String,
    pub minutes: String,
    pub hours: String,
    pub day_hours: String,
    pub days: String,
    pub quote: (String, String),
    pub list: String,
    pub detail: String,
}

impl Default for Format {
    fn default() -> Format {
        Format {
            now: String::from("just now"),
            minutes: String::from("{m} min"),
            hours: String::from("{h} h {mm}"),
            day_hours: String::from("{d} d {h} h"),
            days: String::from("{d} d"),
            quote: (String::from("“"), String::from("”")),
            list: String::from(", "),
            detail: String::from(": "),
        }
    }
}

impl Format {
    pub fn read(value: &Value) -> Format {
        let mut format = Format::default();
        let Some(map) = value.as_object() else {
            return format;
        };
        for (key, item) in map {
            if key == "quote" {
                if let Some([Value::String(open), Value::String(close)]) =
                    item.as_array().map(Vec::as_slice)
                {
                    format.quote = (open.clone(), close.clone());
                }
                continue;
            }
            let Some(word) = item.as_str() else {
                continue;
            };
            let slot = match key.as_str() {
                "now" => &mut format.now,
                "minutes" => &mut format.minutes,
                "hours" => &mut format.hours,
                "dayHours" => &mut format.day_hours,
                "days" => &mut format.days,
                "list" => &mut format.list,
                "detail" => &mut format.detail,
                _ => continue,
            };
            word.clone_into(slot);
        }
        format
    }
}
