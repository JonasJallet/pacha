use std::ops::Range;

use super::{belongs_after, is_hidden, is_kana, is_skin_tone, written_out};

const CODE: &str = "‹U+";
const CODE_END: char = '›';
const CODE_OF_A_TAB: &str = "‹U+0009›";
const IDEOGRAPHIC_BLANK: char = '\u{3000}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    Read,
    Exact,
}

pub fn code_length(text: &str) -> usize {
    let Some(after) = text.strip_prefix(CODE) else {
        return 0;
    };
    let digits = after.bytes().take(7).take_while(u8::is_ascii_hexdigit);
    let digits = digits.count();
    let ends = after
        .get(digits..)
        .is_some_and(|rest| rest.starts_with(CODE_END));
    if (4..=6).contains(&digits) && ends {
        CODE.len() + digits + CODE_END.len_utf8()
    } else {
        0
    }
}

fn is_ascii_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

pub(super) fn is_rare_blank(c: char) -> bool {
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

fn is_latin(c: char) -> bool {
    c.is_ascii_alphabetic()
        || (matches!(c, '\u{c0}'..='\u{2af}' | '\u{1e00}'..='\u{1eff}') && c.is_alphabetic())
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

struct Word {
    start: usize,
    end: usize,
    has_latin: bool,
    is_alike: bool,
}

fn words(piece: &str, rule: Rule) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut free_from = 0;
    let mut goes_on = false;
    for (at, c) in piece.char_indices() {
        if at < free_from {
            continue;
        }
        free_from = at + code_length(piece.get(at..).unwrap_or_default());
        let belongs = c.is_alphabetic() || (goes_on && is_mark(c));
        if !belongs {
            goes_on = false;
            continue;
        }
        if !goes_on {
            words.push(Word {
                start: at,
                end: at,
                has_latin: false,
                is_alike: true,
            });
            goes_on = true;
        }
        if let Some(word) = words.last_mut() {
            let is_alike = is_mark(c) || letter_like(c, rule).is_some();
            word.end = at + c.len_utf8();
            word.has_latin |= is_latin(c) && !is_alike;
            word.is_alike &= is_alike;
        }
    }
    words
}

fn mixed_words(piece: &str, rule: Rule) -> Vec<Range<usize>> {
    let words = words(piece, rule);
    let beside_latin = words.iter().any(|word| word.has_latin);
    let tied = |one: Option<&Word>, other: Option<&Word>| {
        one.zip(other).is_some_and(|(one, other)| {
            (one.has_latin || other.has_latin) && piece.get(one.end..other.start) == Some("-")
        })
    };
    let is_mixed = |index: usize, word: &Word| {
        let before = index.checked_sub(1).and_then(|before| words.get(before));
        let is_an_ending = tied(before, Some(word)) || tied(Some(word), words.get(index + 1));
        word.has_latin || (word.is_alike && beside_latin && !(is_an_ending && rule == Rule::Read))
    };
    let mixed = words.iter().enumerate();
    mixed
        .filter(|(index, word)| is_mixed(*index, word))
        .map(|(_, word)| word.start..word.end)
        .collect()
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
    let mut start = 0;
    let pieces = text.split_inclusive(is_ascii_blank);
    for piece in pieces.flat_map(|piece| piece.split_inclusive(CODE_OF_A_TAB)) {
        let mixed = if piece.is_ascii() {
            Vec::new()
        } else {
            mixed_words(piece, rule)
        };
        let mut mixed = mixed.iter().peekable();
        let mut before = text.get(..start).and_then(|text| text.chars().next_back());
        let mut letters = piece.char_indices().peekable();
        while let Some((at, c)) = letters.next() {
            let after = letters.peek().map(|(_, c)| *c);
            while mixed.next_if(|word| word.end <= at).is_some() {}
            let place = start + at;
            if c == IDEOGRAPHIC_BLANK && place >= wide_blanks.0 {
                let rest = text.get(place..).unwrap_or_default();
                let others = rest.trim_start_matches(IDEOGRAPHIC_BLANK);
                let stay = wide_blanks_stay(text.get(..place).unwrap_or_default(), others);
                wide_blanks = (text.len() - others.len(), stay && rule == Rule::Read);
            }
            let hidden = match c {
                IDEOGRAPHIC_BLANK => !wide_blanks.1,
                _ if is_rare_blank(c) => rule == Rule::Exact || !narrow_blank_stays(before, after),
                _ if is_hidden(c) => is_skin_tone(c) || !belongs_after(&out, c),
                _ if sign_drawn_like(c).is_some() => true,
                _ if rule == Rule::Exact && !sign_stays(c, before, after) => true,
                _ => {
                    letter_like(c, rule).is_some()
                        && mixed.peek().is_some_and(|word| word.start <= at)
                }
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
        start += piece.len();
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

pub(super) fn sign_like(c: char) -> Option<char> {
    sign_drawn_like(c).or_else(|| sign_close_to(c))
}

fn letter_of_the_card(c: char) -> Option<char> {
    Some(match c {
        '\u{417}' => '3',
        '\u{391}' | '\u{410}' => 'A',
        '\u{392}' | '\u{412}' => 'B',
        '\u{421}' => 'C',
        '\u{395}' | '\u{415}' => 'E',
        '\u{397}' | '\u{41d}' => 'H',
        '\u{399}' | '\u{406}' | '\u{4c0}' => 'I',
        '\u{408}' => 'J',
        '\u{39a}' | '\u{41a}' | '\u{212a}' => 'K',
        '\u{53c}' => 'L',
        '\u{39c}' | '\u{41c}' => 'M',
        '\u{39d}' => 'N',
        '\u{39f}' | '\u{41e}' | '\u{555}' => 'O',
        '\u{3a1}' | '\u{420}' => 'P',
        '\u{51a}' => 'Q',
        '\u{405}' => 'S',
        '\u{3a4}' | '\u{422}' => 'T',
        '\u{54d}' => 'U',
        '\u{51c}' => 'W',
        '\u{3a7}' | '\u{425}' => 'X',
        '\u{4ae}' => 'Y',
        '\u{396}' => 'Z',
        '\u{430}' => 'a',
        '\u{441}' => 'c',
        '\u{435}' => 'e',
        '\u{581}' => 'g',
        '\u{4bb}' | '\u{570}' => 'h',
        '\u{456}' => 'i',
        '\u{458}' => 'j',
        '\u{578}' => 'n',
        '\u{3bf}' | '\u{43e}' | '\u{585}' => 'o',
        '\u{440}' => 'p',
        '\u{51b}' | '\u{566}' => 'q',
        '\u{455}' => 's',
        '\u{57d}' => 'u',
        '\u{51d}' => 'w',
        '\u{445}' => 'x',
        '\u{443}' => 'y',
        '\u{4d2}' => 'Ä',
        '\u{4aa}' => 'Ç',
        '\u{400}' => 'È',
        '\u{401}' => 'Ë',
        '\u{407}' => 'Ï',
        '\u{4e6}' => 'Ö',
        '\u{4d3}' => 'ä',
        '\u{4ab}' => 'ç',
        '\u{450}' => 'è',
        '\u{451}' => 'ë',
        '\u{3af}' => 'í',
        '\u{3ca}' | '\u{457}' => 'ï',
        '\u{3cc}' => 'ó',
        '\u{4e7}' => 'ö',
        '\u{4ef}' | '\u{4f1}' => 'ÿ',
        '\u{4d0}' => 'Ă',
        '\u{4d1}' => 'ă',
        '\u{4d6}' => 'Ĕ',
        '\u{4d7}' => 'ĕ',
        '\u{1fe9}' => 'Ȳ',
        _ => return None,
    })
}

fn letter_close_to(c: char) -> Option<char> {
    Some(match c {
        '\u{4de}' => '3',
        '\u{10dc}' => '6',
        '\u{472}' => 'B',
        '\u{4cf}' => 'I',
        '\u{544}' => 'U',
        '\u{3a5}' => 'Y',
        '\u{4d9}' | '\u{4db}' => 'a',
        '\u{184}' | '\u{10ee}' => 'b',
        '\u{53a}' | '\u{56a}' | '\u{10eb}' => 'd',
        '\u{261}' => 'g',
        '\u{131}' | '\u{3b9}' => 'i',
        '\u{1f30}' | '\u{1f31}' => 'l',
        '\u{448}' | '\u{561}' | '\u{57f}' => 'm',
        '\u{3c0}' | '\u{43f}' => 'n',
        '\u{3c3}' | '\u{10d8}' => 'o',
        '\u{3c1}' => 'p',
        '\u{563}' => 'q',
        '\u{433}' | '\u{491}' => 'r',
        '\u{3c5}' => 'u',
        '\u{3bd}' | '\u{475}' => 'v',
        '\u{3c7}' => 'x',
        '\u{3aa}' => 'Ï',
        '\u{1f77}' => 'í',
        '\u{1f78}' => 'ò',
        '\u{1f79}' => 'ó',
        '\u{3cb}' => 'ü',
        '\u{45e}' => 'ÿ',
        '\u{1fb9}' => 'Ā',
        '\u{1fb8}' => 'Ă',
        '\u{1fd9}' => 'Ī',
        '\u{1fd8}' => 'Ĭ',
        '\u{453}' => 'ŕ',
        '\u{3ab}' => 'Ÿ',
        _ => return None,
    })
}

pub(super) fn letter_like(c: char, rule: Rule) -> Option<char> {
    letter_of_the_card(c).or_else(|| letter_close_to(c).filter(|_| rule == Rule::Exact))
}
