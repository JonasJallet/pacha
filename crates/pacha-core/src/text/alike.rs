use std::ops::Range;

use super::address::parts;
use super::letters::{
    is_a_stop_of_a_sentence, is_armenian, is_japanese, is_japanese_letter, is_kanji, is_latin,
    is_letter, is_mark, letter_like, letter_of_the_card, stroke_stays, wide_letter_stays,
};
use super::signs::{goes_between_marks, is_common, is_private_use, opens, sign_drawn_like};
use super::{belongs_after, is_hidden, is_kana, is_skin_tone, marks_a_symbol, written_out};

const CODE: &str = "‹U+";
const MARK: char = '‹';
const CODE_END: char = '›';
const CODE_OF_A_TAB: &str = "‹U+0009›";
const TAKES_TABS_OFF: &str = "<<-";
const GOES_ON: &str = "\\\n";
const IDEOGRAPHIC_BLANK: char = '\u{3000}';

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    Read,
    Again,
    Exact,
    Name,
}

impl Rule {
    pub(crate) fn to_run<'a>(mut texts: impl Iterator<Item = &'a str>) -> Rule {
        if texts.any(|text| text.replace(GOES_ON, "").contains(TAKES_TABS_OFF)) {
            Rule::Name
        } else {
            Rule::Exact
        }
    }

    fn is_exact(self) -> bool {
        matches!(self, Rule::Exact | Rule::Name)
    }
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

pub(super) fn is_ascii_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

pub(super) fn is_rare_blank(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{202f}' | IDEOGRAPHIC_BLANK)
}

struct Word {
    start: usize,
    end: usize,
    has_latin: bool,
    is_alike: bool,
    letters: usize,
}

struct Suspect {
    place: Range<usize>,
    whole: bool,
}

fn words(piece: &str) -> Vec<Word> {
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
                letters: 0,
            });
            goes_on = true;
        }
        if let Some(word) = words.last_mut() {
            let is_alike = is_mark(c) || letter_like(c).is_some();
            word.end = at + c.len_utf8();
            word.has_latin |= is_latin(c) && !is_alike;
            word.is_alike &= is_alike;
            word.letters += usize::from(!is_mark(c));
        }
    }
    words
}

fn ties(c: char) -> bool {
    let sign = sign_drawn_like(c).unwrap_or(c);
    matches!(sign, '.' | '/' | ':' | '@' | '_' | '-')
        || sign.is_ascii_digit()
        || is_hidden(c)
        || is_mark(c)
        || is_private_use(c)
}

fn is_an_ending(piece: &str, before: Option<&Word>, word: &Word) -> bool {
    let after_a_hyphen = before
        .is_some_and(|before| before.has_latin && piece.get(before.end..word.start) == Some("-"));
    let rest = piece.get(word.end..).unwrap_or_default();
    after_a_hyphen && word.letters <= 2 && !rest.contains(char::is_alphanumeric)
}

fn suspects(piece: &str, rule: Rule) -> Vec<Suspect> {
    let words = words(piece);
    let tied = |one: &Word, other: &Word| {
        let between = piece.get(one.end..other.start).unwrap_or_default();
        rule.is_exact() || between.chars().all(ties)
    };
    let mut found = Vec::new();
    for group in words.chunk_by(tied) {
        let beside_latin = group.iter().any(|word| word.has_latin);
        for (index, word) in group.iter().enumerate() {
            let before = index.checked_sub(1).and_then(|before| group.get(before));
            let stays = !rule.is_exact() && is_an_ending(piece, before, word);
            if word.has_latin || (word.is_alike && beside_latin && !stays) {
                found.push(Suspect {
                    place: word.start..word.end,
                    whole: rule.is_exact() || (word.is_alike && word.letters > 1),
                });
            }
        }
    }
    found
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

fn is_a_foreign_letter(c: char) -> bool {
    (is_letter(c) || is_mark(c)) && !is_japanese_letter(c)
}

struct Place<'a> {
    c: char,
    around: (&'a str, &'a str),
    before: Option<char>,
    after: Option<char>,
    opens_a_code: bool,
    in_a_site: bool,
    after_a_letter: bool,
    suspect: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Bare,
    BetweenMarks,
    Code,
}

impl Place<'_> {
    fn misleads(&self) -> bool {
        self.suspect.is_some_and(|whole| {
            let letter = if whole {
                letter_like(self.c)
            } else {
                letter_of_the_card(self.c)
            };
            letter.is_some()
        })
    }

    fn to_read(&self, out: &str, wide_blanks: bool) -> bool {
        let c = self.c;
        match c {
            IDEOGRAPHIC_BLANK => wide_blanks,
            _ if is_rare_blank(c) => narrow_blank_stays(self.before, self.after),
            _ if is_hidden(c) => !is_skin_tone(c) && belongs_after(out, c),
            'ｰ' => stroke_stays(self.before),
            '\u{55d}' => self.before.is_some_and(is_armenian),
            '\u{201a}' => {
                self.before.is_none_or(opens) && self.after.is_some_and(char::is_alphabetic)
            }
            _ => {
                !self.opens_a_code
                    && !is_private_use(c)
                    && sign_drawn_like(c).is_none()
                    && !self.misleads()
            }
        }
    }

    fn shown(&self, rule: Rule, out: &str, wide_blanks: bool) -> Shown {
        if self.c.is_ascii() && self.c != '\t' && !is_hidden(self.c) {
            Shown::Bare
        } else if self.in_a_site {
            Shown::Code
        } else if rule.is_exact() {
            self.to_run(out)
        } else if self.to_read(out, wide_blanks) {
            Shown::Bare
        } else {
            Shown::Code
        }
    }

    fn to_run(&self, out: &str) -> Shown {
        let c = self.c;
        let stays = if is_hidden(c) {
            !is_skin_tone(c) && belongs_after(out, c)
        } else if is_mark(c) {
            self.after_a_letter
        } else {
            let (before, after) = self.around;
            is_common(c)
                || is_a_stop_of_a_sentence(c, before, after)
                || (is_letter(c) && !self.misleads() && wide_letter_stays(c, before, after))
        };
        if stays {
            Shown::Bare
        } else if goes_between_marks(c) {
            Shown::BetweenMarks
        } else {
            Shown::Code
        }
    }
}

struct Page {
    out: String,
    open: bool,
}

impl Page {
    fn close(&mut self) {
        if self.open {
            self.out.push(CODE_END);
            self.open = false;
        }
    }

    fn put(&mut self, c: char, shown: Shown) {
        let joins = shown == Shown::BetweenMarks || (shown == Shown::Bare && marks_a_symbol(c));
        if !joins {
            self.close();
        }
        match shown {
            Shown::Code => self.out.push_str(&written_out(c)),
            Shown::BetweenMarks if !self.open => {
                self.open = true;
                self.out.extend([MARK, c]);
            }
            Shown::Bare | Shown::BetweenMarks => self.out.push(c),
        }
    }
}

fn is_plain(piece: &str) -> bool {
    piece
        .bytes()
        .all(|byte| matches!(byte, b' '..=b'~' | b'\n'))
}

pub(crate) fn written(text: &str, rule: Rule) -> String {
    let rule = if rule == Rule::Exact {
        Rule::to_run([text].into_iter())
    } else {
        rule
    };
    written_apart(text, rule, |_, _| false)
}

pub(super) fn written_apart(text: &str, rule: Rule, apart: impl Fn(usize, char) -> bool) -> String {
    let mut page = Page {
        out: String::with_capacity(text.len()),
        open: false,
    };
    let sites = if rule == Rule::Again || text.is_ascii() {
        Vec::new()
    } else {
        parts(text, rule.is_exact())
    };
    let mut sites = sites.iter().peekable();
    let mut wide_blanks = (0, false);
    let mut start = 0;
    let pieces = text.split_inclusive(is_ascii_blank);
    for piece in pieces.flat_map(|piece| piece.split_inclusive(CODE_OF_A_TAB)) {
        let mut places = piece.char_indices();
        let is_told_apart = places.any(|(at, c)| apart(start + at, c));
        if is_plain(piece) && !is_told_apart {
            page.out.push_str(piece);
            start += piece.len();
            continue;
        }
        let suspects = suspects(piece, rule);
        let mut suspects = suspects.iter().peekable();
        let mut before = text.get(..start).and_then(|text| text.chars().next_back());
        let mut after_a_letter = false;
        let mut letters = piece.char_indices().peekable();
        while let Some((at, c)) = letters.next() {
            let place = start + at;
            while suspects.next_if(|word| word.place.end <= at).is_some() {}
            while sites.next_if(|part| part.place.end <= place).is_some() {}
            if c == IDEOGRAPHIC_BLANK && place >= wide_blanks.0 {
                let rest = text.get(place..).unwrap_or_default();
                let others = rest.trim_start_matches(IDEOGRAPHIC_BLANK);
                let stay = wide_blanks_stay(text.get(..place).unwrap_or_default(), others);
                wide_blanks = (text.len() - others.len(), stay);
            }
            let after = letters.peek().map(|(_, c)| *c);
            let here = Place {
                c,
                around: (
                    text.get(..place).unwrap_or_default(),
                    text.get(place + c.len_utf8()..).unwrap_or_default(),
                ),
                before,
                after,
                opens_a_code: rule != Rule::Again
                    && piece.get(at..).is_some_and(|rest| rest.starts_with(CODE)),
                in_a_site: sites.peek().is_some_and(|part| {
                    let shows_it = part.is_a_host || (rule.is_exact() && is_a_foreign_letter(c));
                    part.place.start <= place && shows_it
                }),
                after_a_letter,
                suspect: suspects
                    .peek()
                    .filter(|word| word.place.start <= at)
                    .map(|word| word.whole),
            };
            if is_told_apart && apart(place, c) {
                page.put(c, Shown::Code);
            } else if c == '\t' && rule != Rule::Name {
                page.close();
                page.out.push_str("  ");
            } else {
                page.put(c, here.shown(rule, &page.out, wide_blanks.1));
            }
            after_a_letter =
                is_letter(c) || c.is_ascii_alphabetic() || (is_mark(c) && after_a_letter);
            before = Some(c);
        }
        start += piece.len();
    }
    page.close();
    page.out
}
