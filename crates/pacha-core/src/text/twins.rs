use std::collections::{HashMap, HashSet};

use super::EMOJI_MARK;
use super::alike::{Rule, is_rare_blank, written, written_apart};
use super::letters::{is_japanese, letter_like, letter_of_another_number};
use super::signs::{pair_like, sign_like};

const WIDE_BLANKS: [char; 2] = ['\t', '\u{3000}'];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blank,
    Sign,
    Letter,
}

const KINDS: [Kind; 3] = [Kind::Blank, Kind::Sign, Kind::Letter];

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t') || is_rare_blank(c)
}

fn read_as(c: char) -> Option<(Kind, char, Option<char>)> {
    let sign = |sign| (Kind::Sign, sign, None);
    let letter = |letter| (Kind::Letter, letter, None);
    pair_like(c)
        .map(|(one, other)| (Kind::Sign, one, Some(other)))
        .or_else(|| sign_like(c).map(sign))
        .or_else(|| letter_like(c).map(letter))
        .or_else(|| letter_of_another_number(c).map(letter))
}

fn kind_of(c: char) -> Option<Kind> {
    if c != ' ' && is_blank(c) {
        Some(Kind::Blank)
    } else if c == EMOJI_MARK {
        Some(Kind::Sign)
    } else {
        read_as(c).map(|(kind, ..)| kind)
    }
}

fn one_bar(c: char) -> char {
    if matches!(c, 'I' | 'l' | '1') { '|' } else { c }
}

fn folded(line: &str, kept: Option<Kind>) -> String {
    let keeps_blanks = kept == Some(Kind::Blank);
    let line = if keeps_blanks {
        line
    } else {
        line.trim_end_matches(is_blank)
    };
    let mut out = String::with_capacity(line.len());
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
        } else if kind_of(c).is_none_or(|kind| Some(kind) == kept) {
            out.push(one_bar(c));
        } else if let Some((_, one, other)) = read_as(c) {
            out.extend([Some(one), other].into_iter().flatten().map(one_bar));
        }
        before = Some(c);
    }
    out
}

fn told(line: &str, rule: Rule, apart: &[Kind]) -> String {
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
    fn apart(&self) -> Vec<Kind> {
        let [old, new] = &self.halves;
        if old.is_empty() || new.is_empty() || old == new {
            return Vec::new();
        }
        let mut lines = old.union(new);
        let Some(first) = lines.next() else {
            return Vec::new();
        };
        let sides = KINDS.map(|kind| folded(first, Some(kind)));
        let mut apart = Vec::new();
        for line in lines {
            for (kind, side) in KINDS.into_iter().zip(&sides) {
                if !apart.contains(&kind) && *side != folded(line, Some(kind)) {
                    apart.push(kind);
                }
            }
        }
        apart
    }
}

pub(crate) fn told_apart(halves: [Option<&str>; 2], rule: Rule) -> [Option<String>; 2] {
    let mut groups: HashMap<String, Group<'_>> = HashMap::new();
    for (index, half) in halves.into_iter().enumerate() {
        for line in half.into_iter().flat_map(|half| half.split('\n')) {
            let group = groups.entry(folded(line, None)).or_default();
            if let Some(lines) = group.halves.get_mut(index) {
                lines.insert(line);
            }
        }
    }
    let apart = groups
        .into_iter()
        .map(|(read, group)| (read, group.apart()));
    let apart: HashMap<String, Vec<Kind>> = apart.filter(|(_, kinds)| !kinds.is_empty()).collect();
    halves.map(|half| {
        let half = half?;
        if apart.is_empty() {
            return Some(written(half, rule));
        }
        let shown = half
            .split('\n')
            .map(|line| match apart.get(&folded(line, None)) {
                Some(kinds) => told(line, rule, kinds),
                None => written(line, rule),
            });
        Some(shown.collect::<Vec<_>>().join("\n"))
    })
}
