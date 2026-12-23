use std::collections::{HashMap, HashSet};

use super::EMOJI_MARK;
use super::accents::{accents_in_one_order, is_an_accent, letter_and_accents};
use super::alike::{Rule, is_rare_blank, written, written_apart};
use super::letters::{is_japanese, letter_like, letter_of_another_number};
use super::signs::{pair_like, sign_like};

const WIDE_BLANKS: [char; 2] = ['\t', '\u{3000}'];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Blank,
    Sign(char),
    Letter,
    Accent,
}

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t') || is_rare_blank(c)
}

fn read_as(c: char) -> Option<(Kind, char, Option<char>)> {
    let sign = |sign| (Kind::Sign(sign), sign, None);
    let letter = |letter| (Kind::Letter, letter, None);
    if is_an_accent(c) {
        return Some((Kind::Accent, c, None));
    }
    pair_like(c)
        .map(|(one, other)| (Kind::Sign(one), one, Some(other)))
        .or_else(|| sign_like(c).map(sign))
        .or_else(|| letter_like(c).map(letter))
        .or_else(|| letter_of_another_number(c).map(letter))
        .or_else(|| {
            let (inside, accents) = letter_and_accents(c);
            let read = (!accents.is_empty()).then(|| read_as(inside)).flatten();
            read.map(|(kind, ..)| (kind, c, None))
        })
}

fn kind_of(c: char) -> Option<Kind> {
    if c != ' ' && is_blank(c) {
        Some(Kind::Blank)
    } else if c == EMOJI_MARK {
        Some(Kind::Sign(c))
    } else {
        read_as(c).map(|(kind, ..)| kind)
    }
}

fn one_bar(c: char) -> char {
    if matches!(c, 'I' | 'l' | '1') { '|' } else { c }
}

#[derive(Default)]
struct Folded {
    text: String,
    places: HashMap<Kind, Vec<(usize, char)>>,
}

fn put_apart(out: &mut String, c: char) {
    let (letter, accents) = letter_and_accents(c);
    let read = read_as(letter).map_or(letter, |(_, one, _)| one);
    out.push(one_bar(read));
    out.extend(accents);
}

fn folded(line: &str, keeps_blanks: bool) -> Folded {
    let line = if keeps_blanks {
        line
    } else {
        line.trim_end_matches(is_blank)
    };
    let mut folded = Folded::default();
    let out = &mut folded.text;
    let mut before = None;
    let mut letters = line.chars().peekable();
    while let Some(c) = letters.next() {
        if is_blank(c) && !keeps_blanks {
            let width = |c| 1 + usize::from(WIDE_BLANKS.contains(&c));
            let mut room = width(c);
            while let Some(blank) = letters.next_if(|c| is_blank(*c)) {
                room += width(blank);
            }
            let beside = [before, letters.peek().copied()];
            let in_japanese = beside.into_iter().flatten().any(is_japanese);
            let room = if before.is_some() && in_japanese {
                1
            } else {
                room
            };
            out.extend(std::iter::repeat_n(' ', room));
        } else if is_blank(c) {
            out.push(c);
        } else if let Some(kind) = kind_of(c) {
            let places = folded.places.entry(kind).or_default();
            places.push((out.len(), letter_and_accents(c).0));
            if let Some((_, one, other)) = read_as(c) {
                for c in [Some(one), other].into_iter().flatten() {
                    put_apart(out, c);
                }
            }
        } else {
            put_apart(out, c);
        }
        before = Some(c);
    }
    folded.text = accents_in_one_order(&folded.text);
    folded
}

fn told(line: &str, rule: Rule, apart: &HashSet<Kind>) -> String {
    let end = line.trim_end_matches(is_blank).len();
    written_apart(line, rule, |at, c| {
        let kind = if c == ' ' {
            (at >= end).then_some(Kind::Blank)
        } else {
            kind_of(c)
        };
        kind.is_some_and(|kind| apart.contains(&kind))
    })
}

#[derive(Default)]
struct Group<'a> {
    halves: [HashSet<&'a str>; 2],
}

impl Group<'_> {
    fn apart(&self) -> HashSet<Kind> {
        let mut apart = HashSet::new();
        let [old, new] = &self.halves;
        if old.is_empty() || new.is_empty() || old == new {
            return apart;
        }
        let mut lines = old.union(new);
        let Some(first) = lines.next() else {
            return apart;
        };
        let blanks = folded(first, true).text;
        let first = folded(first, false).places;
        for line in lines {
            if folded(line, true).text != blanks {
                apart.insert(Kind::Blank);
            }
            let other = folded(line, false).places;
            let kinds = first.keys().chain(other.keys());
            apart.extend(kinds.filter(|kind| first.get(kind) != other.get(kind)));
        }
        apart
    }
}

pub(crate) fn told_apart(halves: [Option<&str>; 2], rule: Rule) -> [Option<String>; 2] {
    let mut groups: HashMap<String, Group<'_>> = HashMap::new();
    for (index, half) in halves.into_iter().enumerate() {
        for line in half.into_iter().flat_map(|half| half.split('\n')) {
            let group = groups.entry(folded(line, false).text).or_default();
            if let Some(lines) = group.halves.get_mut(index) {
                lines.insert(line);
            }
        }
    }
    let apart = groups
        .into_iter()
        .map(|(read, group)| (read, group.apart()));
    let apart: HashMap<String, HashSet<Kind>> =
        apart.filter(|(_, kinds)| !kinds.is_empty()).collect();
    halves.map(|half| {
        let half = half?;
        if apart.is_empty() {
            return Some(written(half, rule));
        }
        let shown = half
            .split('\n')
            .map(|line| match apart.get(&folded(line, false).text) {
                Some(kinds) => told(line, rule, kinds),
                None => written(line, rule),
            });
        Some(shown.collect::<Vec<_>>().join("\n"))
    })
}
