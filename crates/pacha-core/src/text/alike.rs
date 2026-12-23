use super::{belongs_after, is_hidden, is_kana, is_skin_tone, written_out};

const IDEOGRAPHIC_BLANK: char = '\u{3000}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    Read,
    Exact,
}

fn is_rare_blank(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{202f}' | IDEOGRAPHIC_BLANK)
}

fn is_kanji(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{20000}'..='\u{323af}'
    )
}

fn is_japanese(c: char) -> bool {
    is_kana(c)
        || is_kanji(c)
        || matches!(c, '\u{3001}'..='\u{303f}' | '\u{ff01}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}')
}

fn narrow_blank_stays(before: Option<char>, after: Option<char>) -> bool {
    let after_a_digit = before.is_some_and(|c| c.is_ascii_digit());
    before == Some('«')
        || after.is_some_and(|c| matches!(c, '»' | ':' | ';' | '!' | '?' | '%' | '€'))
        || (after_a_digit && after.is_some_and(|c| c.is_ascii_digit() || c.is_alphabetic()))
}

fn wide_blanks_stay(before: &str, after: &str) -> bool {
    let left = before.chars().next_back().filter(|c| *c != '\n');
    let right = after.chars().next().filter(|c| *c != '\n');
    let calm = |c: char| is_japanese(c) || c.is_alphanumeric();
    let mut line = after.chars().take_while(|c| *c != '\n');
    let starts_the_line = left.is_none() && line.any(|c| is_kana(c) || is_kanji(c));
    left.is_none_or(calm)
        && right.is_none_or(calm)
        && (left.is_some_and(is_japanese) || right.is_some_and(is_japanese) || starts_the_line)
}

pub(super) fn written(text: &str, rule: Rule) -> String {
    let mut out = String::with_capacity(text.len());
    let mut wide_blanks = (0, false);
    let mut before = None;
    let mut letters = text.char_indices().peekable();
    while let Some((at, c)) = letters.next() {
        let after = letters.peek().map(|(_, c)| *c);
        if c == IDEOGRAPHIC_BLANK && at >= wide_blanks.0 {
            let rest = text.get(at..).unwrap_or_default();
            let others = rest.trim_start_matches(IDEOGRAPHIC_BLANK);
            let stay = wide_blanks_stay(text.get(..at).unwrap_or_default(), others);
            wide_blanks = (text.len() - others.len(), stay && rule == Rule::Read);
        }
        let hidden = match c {
            IDEOGRAPHIC_BLANK => !wide_blanks.1,
            _ if is_rare_blank(c) => rule == Rule::Exact || !narrow_blank_stays(before, after),
            _ => is_hidden(c) && (is_skin_tone(c) || !belongs_after(&out, c)),
        };
        if c == '\t' {
            out.push_str("  ");
        } else if hidden {
            out.push_str(&written_out(c));
        } else {
            out.push(c);
        }
        before = Some(c);
    }
    out
}
