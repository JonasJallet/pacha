mod accents;
mod address;
mod alike;
mod letters;
mod signs;
mod twins;

pub use alike::code_length;
pub(crate) use alike::{Rule, written};
pub(crate) use twins::told_apart;

use crate::basics;
use serde_json::Value;

const EMOJI_MARK: char = '\u{fe0f}';
const JOINER: char = '\u{200d}';
const KEYCAP: char = '\u{20e3}';

pub fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if basics::is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    basics::trim(&out).to_owned()
}

fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{0}'..='\u{8}'
            | '\u{b}'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{ad}'
            | '\u{34f}'
            | '\u{590}'..='\u{8ff}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{2000}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{205f}'..='\u{206f}'
            | '\u{20dd}'..='\u{20de}'
            | '\u{20e3}'
            | '\u{2800}'
            | '\u{302a}'..='\u{302f}'
            | '\u{3099}'..='\u{309a}'
            | '\u{3164}'
            | '\u{fb1d}'..='\u{fe0f}'
            | '\u{fe70}'..='\u{feff}'
            | '\u{ff9e}'..='\u{ffa0}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{10800}'..='\u{10fff}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{1e800}'..='\u{1efff}'
            | '\u{1f3fb}'..='\u{1f3ff}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

pub fn is_symbol(c: char) -> bool {
    matches!(
        c,
        '\u{a9}'
            | '\u{ae}'
            | '\u{203c}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2190}'..='\u{21ff}'
            | '\u{2300}'..='\u{2335}'
            | '\u{237b}'..='\u{23ff}'
            | '\u{24c2}'
            | '\u{25a0}'..='\u{2775}'
            | '\u{2794}'..='\u{27bf}'
            | '\u{2900}'..='\u{297f}'
            | '\u{2b00}'..='\u{2bff}'
            | '\u{3030}'
            | '\u{303d}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1f000}'..='\u{1f0ff}'
            | '\u{1f170}'..='\u{1f171}'
            | '\u{1f17e}'..='\u{1f17f}'
            | '\u{1f200}'..='\u{1f3fa}'
            | '\u{1f400}'..='\u{1faff}'
    )
}

fn is_skin_tone(c: char) -> bool {
    matches!(c, '\u{1f3fb}'..='\u{1f3ff}')
}

pub(crate) fn marks_a_symbol(c: char) -> bool {
    c == EMOJI_MARK || is_skin_tone(c)
}

fn is_kana(c: char) -> bool {
    matches!(
        c,
        '\u{3041}'..='\u{3096}'
            | '\u{309d}'..='\u{309f}'
            | '\u{30a1}'..='\u{30ff}'
            | '\u{31f0}'..='\u{31ff}'
            | '\u{ff66}'..='\u{ff9d}'
    )
}

fn ends_with(text: &str, kind: fn(char) -> bool) -> bool {
    text.chars().next_back().is_some_and(kind)
}

fn belongs_after(text: &str, mark: char) -> bool {
    (marks_a_symbol(mark) && ends_with(text, is_symbol))
        || (matches!(mark, '\u{3099}'..='\u{309a}' | '\u{ff9e}'..='\u{ff9f}')
            && ends_with(text, is_kana))
}

pub(crate) fn button_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.char_indices().peekable();
    while let Some((at, c)) = letters.next() {
        let before = text.get(..at).unwrap_or_default();
        let joins = c == JOINER
            && ends_with(
                before.strip_suffix(marks_a_symbol).unwrap_or(before),
                is_symbol,
            )
            && letters.peek().is_some_and(|(_, next)| is_symbol(*next));
        let tints = is_skin_tone(c) && ends_with(before, is_symbol);
        if !joins && !tints {
            out.push(c);
        }
        if matches!(c, '0'..='9' | '#' | '*') {
            letters.next_if(|(_, next)| *next == EMOJI_MARK);
            letters.next_if(|(_, next)| *next == KEYCAP);
        }
    }
    out
}

pub fn written_out(c: char) -> String {
    format!("‹U+{:04X}›", u32::from(c))
}

pub fn visible(text: &str) -> String {
    written(text, Rule::Read)
}

pub fn visible_again(text: &str) -> String {
    written(text, Rule::Again)
}

pub fn exact(text: &str) -> String {
    written(text, Rule::Exact)
}

pub fn exact_name(text: &str) -> String {
    written(text, Rule::Name)
}

pub(crate) fn end_of(text: &str, units: usize) -> &str {
    let end = basics::tail(text, units);
    let before = text.strip_suffix(end).unwrap_or_default();
    end.strip_prefix(|mark| belongs_after(before, mark))
        .unwrap_or(end)
}

fn as_float(count: usize) -> f64 {
    i64::try_from(count).map_or(f64::INFINITY, basics::exact_f64)
}

pub fn truncate(text: &str, max: usize) -> String {
    if basics::utf16_len(text) <= max {
        return text.to_owned();
    }
    let mut cut = basics::head(text, max.saturating_sub(1));
    if let Some(at) = cut.rfind(' ') {
        let before = cut.get(..at).unwrap_or(cut);
        if as_float(basics::utf16_len(before)) >= as_float(max) * 0.6 {
            cut = before;
        }
    }
    format!("{}…", basics::trim_end(cut))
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

const SPAN: char = '\u{1}';

fn after_marker(line: &str, headings: bool) -> Option<&str> {
    let rest = line.trim_start_matches(basics::is_space);
    let after = if headings && rest.starts_with(['#', '>']) {
        rest.trim_start_matches(['#', '>'])
    } else if let Some(after) = rest.strip_prefix(['-', '*', '+']) {
        after
    } else {
        let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if digits.len() == rest.len() {
            return None;
        }
        digits.strip_prefix(['.', ')'])?
    };
    let spaced = after.trim_start_matches(basics::is_space);
    (spaced.len() < after.len()).then_some(spaced)
}

fn is_fence(line: &str) -> bool {
    let rest = line.trim_start_matches(basics::is_space);
    rest.starts_with("```") || rest.starts_with("~~~")
}

fn hide_spans(line: &str) -> (String, Vec<&str>) {
    let mut out = String::with_capacity(line.len());
    let mut spans = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let after = rest.get(open + 1..).unwrap_or_default();
        let Some(close) = after.find('`') else {
            break;
        };
        if close == 0 {
            out.push_str(rest.get(..=open).unwrap_or_default());
            rest = after;
            continue;
        }
        out.push_str(rest.get(..open).unwrap_or_default());
        out.push(SPAN);
        out.push_str(&spans.len().to_string());
        out.push(SPAN);
        spans.push(after.get(..close).unwrap_or_default());
        rest = after.get(close + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    (out, spans)
}

fn is_emphasis(c: char) -> bool {
    matches!(c, '*' | '_')
}

fn emphasis_run(chars: &[char], from: usize) -> usize {
    chars
        .get(from..)
        .unwrap_or_default()
        .iter()
        .take_while(|c| is_emphasis(**c))
        .count()
}

fn opens_after(c: char) -> bool {
    basics::is_space(c) || matches!(c, '(' | '«' | '"' | '\'')
}

fn opens_onto(next: Option<&char>) -> bool {
    next.is_some_and(|&c| c.is_alphanumeric() || matches!(c, '«' | '"' | '\'' | '(' | SPAN))
}

fn closes_after(before: Option<&char>) -> bool {
    before.is_some_and(|&c| {
        c.is_alphanumeric() || matches!(c, '?' | '!' | '.' | ':' | ')' | '»' | '"' | '\'' | SPAN)
    })
}

fn closes_onto(next: Option<&char>) -> bool {
    next.is_none_or(|&c| {
        basics::is_space(c)
            || matches!(
                c,
                ')' | '.' | ',' | ';' | ':' | '!' | '?' | '»' | '"' | '\''
            )
    })
}

fn drop_openers(chars: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let start = if at == 0 && is_emphasis(c) {
            Some(at)
        } else if opens_after(c) {
            Some(at + 1)
        } else {
            None
        };
        if let Some(start) = start {
            let run = emphasis_run(chars, start);
            if (1..=3).contains(&run) && opens_onto(chars.get(start + run)) {
                if start > at {
                    out.push(c);
                }
                at = start + run;
                continue;
            }
        }
        out.push(c);
        at += 1;
    }
    out
}

fn drop_closers(chars: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let before = at.checked_sub(1).and_then(|index| chars.get(index));
        if is_emphasis(c) && closes_after(before) {
            let run = emphasis_run(chars, at);
            if run <= 3 && closes_onto(chars.get(at + run)) {
                at += run;
                continue;
            }
        }
        out.push(c);
        at += 1;
    }
    out
}

fn span_at<'a>(spans: &[&'a str], digits: &str) -> &'a str {
    digits
        .parse::<usize>()
        .ok()
        .and_then(|index| spans.get(index).copied())
        .unwrap_or("undefined")
}

fn show_spans(chars: &[char], spans: &[&str]) -> String {
    let mut out = String::with_capacity(chars.len());
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        if c == SPAN {
            let digits: String = chars
                .get(at + 1..)
                .unwrap_or_default()
                .iter()
                .take_while(|d| d.is_ascii_digit())
                .collect();
            if !digits.is_empty() && chars.get(at + 1 + digits.len()) == Some(&SPAN) {
                out.push_str(span_at(spans, &digits));
                at += digits.len() + 2;
                continue;
            }
        }
        out.push(c);
        at += 1;
    }
    out
}

fn strip_markup(line: &str) -> String {
    let unmarked = after_marker(line, true).unwrap_or(line);
    let (hidden, spans) = hide_spans(unmarked);
    let chars: Vec<char> = hidden.chars().filter(|c| *c != '`').collect();
    let shown = show_spans(&drop_closers(&drop_openers(&chars)), &spans);
    basics::trim(&shown).to_owned()
}

fn ends_sentence(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

fn sentences(line: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut previous = None;
    for (at, c) in line.char_indices() {
        if basics::is_space(c) && previous.is_some_and(ends_sentence) {
            let rest = line
                .get(at..)
                .unwrap_or_default()
                .trim_start_matches(basics::is_space);
            if !rest.is_empty() {
                pieces.push(line.get(start..at).unwrap_or_default());
                start = line.len() - rest.len();
            }
        }
        previous = Some(c);
    }
    pieces.push(line.get(start..).unwrap_or_default());
    pieces
}

fn is_marks(piece: &str) -> bool {
    !piece.is_empty() && piece.chars().all(|c| matches!(c, '?' | '!'))
}

fn last_sentence_of(line: &str) -> String {
    match sentences(line).as_slice() {
        [.., before, last] if is_marks(last) => format!("{before} {last}"),
        [.., last] => (*last).to_owned(),
        [] => String::new(),
    }
}

pub fn last_sentence(text: &str) -> String {
    text.split('\n')
        .rev()
        .map(strip_markup)
        .find(|line| !line.is_empty())
        .map_or_default(|line| last_sentence_of(&line))
}

fn without_final_parenthesis(line: &str) -> &str {
    let Some(inner) = basics::trim_end(line).strip_suffix(')') else {
        return line;
    };
    match inner.rmatch_indices(['(', ')']).next() {
        Some((open, "(")) => basics::trim_end(inner.get(..open).unwrap_or_default()),
        _ => line,
    }
}

pub fn final_question(text: &str) -> String {
    let mut fenced = text.split('\n').filter(|raw| is_fence(raw)).count() % 2 == 1;
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        if is_fence(raw) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let clean = strip_markup(raw);
        if !clean.is_empty() {
            let extra = after_marker(raw, false).is_some() || clean.starts_with(['(', '[']);
            lines.push((clean, extra));
        }
    }
    let Some((chosen, _)) = lines.iter().rfind(|(_, extra)| !extra).or(lines.last()) else {
        return String::new();
    };
    let sentence = last_sentence_of(without_final_parenthesis(chosen));
    if basics::trim_end(&sentence).ends_with(['?', '？']) {
        sentence
    } else {
        String::new()
    }
}

pub(crate) fn is_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.get(1) == Some(&b':')
        && matches!(bytes.get(2), Some(b'\\' | b'/'));
    drive || path.starts_with("\\\\")
}

pub fn folder_of(path: &str) -> String {
    let separator: &[char] = if is_windows_path(path) {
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
