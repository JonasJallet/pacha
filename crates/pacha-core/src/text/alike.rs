use super::{belongs_after, is_hidden, is_kana, is_skin_tone, written_out};

const IDEOGRAPHIC_BLANK: char = '\u{3000}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    Read,
    Exact,
}

fn is_ascii_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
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

fn sign_stays(c: char, before: Option<char>, after: Option<char>) -> bool {
    match sign_close_to(c) {
        None => true,
        Some('-') if c == '\u{ff70}' => before.is_some_and(|c| is_kana(c) && c != '\u{ff70}'),
        Some('-') => before.is_some_and(is_ascii_blank) && after.is_some_and(is_ascii_blank),
        Some(_) => false,
    }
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
            _ if is_hidden(c) => is_skin_tone(c) || !belongs_after(&out, c),
            _ if sign_drawn_like(c).is_some() => true,
            _ => rule == Rule::Exact && !sign_stays(c, before, after),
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

fn sign_drawn_like(c: char) -> Option<char> {
    Some(match c {
        '\u{1c3}' => '!',
        '\u{201a}' => ',',
        '\u{2012}' => '-',
        '\u{2024}' => '.',
        '\u{2215}' => '/',
        '\u{f800}' => '0',
        '\u{f801}' => '1',
        '\u{f802}' => '2',
        '\u{f803}' => '3',
        '\u{f804}' => '4',
        '\u{f805}' => '5',
        '\u{f806}' => '6',
        '\u{f807}' => '7',
        '\u{f808}' => '8',
        '\u{f809}' => '9',
        '\u{2236}' => ':',
        '\u{37e}' => ';',
        '\u{55d}' | '\u{1fef}' => '`',
        '\u{1c0}' | '\u{2223}' => '|',
        _ => return None,
    })
}

fn sign_close_to(c: char) -> Option<char> {
    Some(match c {
        '\u{a8}'
        | '\u{2d8}'
        | '\u{2dd}'
        | '\u{1fc0}'
        | '\u{1fce}'
        | '\u{1fdd}'
        | '\u{201c}'..='\u{201d}' => '"',
        '\u{2772}' | '\u{2774}' | '\u{27e8}' | '\u{2997}' => '(',
        '\u{2773}' | '\u{27e9}' | '\u{2998}' => ')',
        '\u{22c6}' => '*',
        '\u{f7}' | '\u{223b}' | '\u{2794}' | '\u{279c}' | '\u{ffe9}' | '\u{ffeb}' => '+',
        '\u{2e25}' => ',',
        '\u{b7}'
        | '\u{58a}'
        | '\u{2010}'..='\u{2011}'
        | '\u{2013}'..='\u{2015}'
        | '\u{208b}'..='\u{208c}'
        | '\u{2212}'
        | '\u{2219}'
        | '\u{223d}'
        | '\u{2500}'
        | '\u{2504}'
        | '\u{2508}'
        | '\u{254c}'
        | '\u{2574}'
        | '\u{2576}'
        | '\u{2799}'
        | '\u{279b}'
        | '\u{279e}'
        | '\u{ff70}' => '-',
        '\u{208a}' | '\u{f815}' | '\u{ff64}' => '.',
        '\u{2044}' => '/',
        '\u{227a}' => '<',
        '\u{21e6}'
        | '\u{21e8}'
        | '\u{2242}'..='\u{2243}'
        | '\u{2248}'
        | '\u{2256}'
        | '\u{22cd}'
        | '\u{2550}' => '=',
        '\u{227b}' => '>',
        '\u{20a3}' => 'F',
        '\u{22ce}' => 'Y',
        '\u{27e6}' => '[',
        '\u{2bb}'..='\u{2bc}'
        | '\u{559}'..='\u{55a}'
        | '\u{1fbd}'
        | '\u{1fbf}'
        | '\u{1fc1}'
        | '\u{2018}'..='\u{2019}'
        | '\u{201b}'
        | '\u{2032}'
        | '\u{207a}'
        | '\u{207d}'
        | '\u{f80b}' => '\'',
        '\u{385}' | '\u{1fcd}' => '^',
        '\u{2017}' | '\u{203f}' => '_',
        '\u{b4}'
        | '\u{2c6}'..='\u{2c7}'
        | '\u{2d9}'
        | '\u{384}'
        | '\u{1ffd}'..='\u{1ffe}'
        | '\u{2035}' => '`',
        '\u{2282}' => 'c',
        '\u{20a5}' | '\u{229e}' => 'm',
        '\u{2229}' => 'n',
        '\u{25c7}' => 'o',
        '\u{222a}' => 'u',
        '\u{2228}' => 'v',
        '\u{a6}'
        | '\u{2045}'..='\u{2046}'
        | '\u{2308}'
        | '\u{230a}'
        | '\u{239c}'
        | '\u{239f}'
        | '\u{23a2}'
        | '\u{23a5}'
        | '\u{23ae}'
        | '\u{2502}'
        | '\u{2506}'
        | '\u{ffe8}' => '|',
        '\u{2775}' => '}',
        '\u{223c}' => '~',
        _ => return None,
    })
}
