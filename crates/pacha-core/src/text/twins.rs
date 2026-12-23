use std::borrow::Cow;
use std::collections::HashMap;

use super::alike::{Rule, is_rare_blank, letter_like, sign_like};
use super::written_out;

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

fn read_as(c: char) -> Option<(Kind, char)> {
    if c != ' ' && is_blank(c) {
        return Some((Kind::Blank, ' '));
    }
    let sign = sign_like(c).map(|sign| (Kind::Sign, sign));
    sign.or_else(|| letter_like(c, Rule::Exact).map(|letter| (Kind::Letter, letter)))
}

fn folded(line: &str, kept: Option<Kind>) -> String {
    let line = if kept == Some(Kind::Blank) {
        line
    } else {
        line.trim_end_matches(is_blank)
    };
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        match read_as(c).filter(|(kind, _)| Some(*kind) != kept) {
            Some((_, read)) if c == '\t' => out.extend([read, read]),
            Some((_, read)) => out.push(read),
            None => out.push(c),
        }
    }
    out
}

fn written_apart(line: &str, apart: &[Kind]) -> String {
    let end = line.trim_end_matches(is_blank).len();
    let mut out = String::with_capacity(line.len());
    for (at, c) in line.char_indices() {
        let kind = if c == ' ' {
            (at >= end).then_some(Kind::Blank)
        } else {
            read_as(c).map(|(kind, _)| kind)
        };
        if kind.is_some_and(|kind| apart.contains(&kind)) {
            out.push_str(&written_out(c));
        } else {
            out.push(c);
        }
    }
    out
}

struct Group<'a> {
    first: &'a str,
    sides: Option<[String; 3]>,
    apart: Vec<Kind>,
}

impl<'a> Group<'a> {
    fn new(first: &'a str) -> Group<'a> {
        Group {
            first,
            sides: None,
            apart: Vec::new(),
        }
    }

    fn compare(&mut self, line: &str) {
        if line == self.first || self.apart.len() == KINDS.len() {
            return;
        }
        let first = self.first;
        let sides = self
            .sides
            .get_or_insert_with(|| KINDS.map(|kind| folded(first, Some(kind))));
        for (kind, side) in KINDS.into_iter().zip(sides) {
            if !self.apart.contains(&kind) && *side != folded(line, Some(kind)) {
                self.apart.push(kind);
            }
        }
    }
}

pub(crate) fn told_apart<'a>(texts: &[&'a str]) -> Vec<Cow<'a, str>> {
    let mut groups: HashMap<String, Group<'a>> = HashMap::new();
    for line in texts.iter().flat_map(|text| text.split('\n')) {
        let group = groups.entry(folded(line, None));
        group.or_insert_with(|| Group::new(line)).compare(line);
    }
    groups.retain(|_, group| !group.apart.is_empty());
    if groups.is_empty() {
        return texts.iter().map(|text| Cow::Borrowed(*text)).collect();
    }
    let shown = |line: &'a str| match groups.get(&folded(line, None)) {
        Some(group) => Cow::Owned(written_apart(line, &group.apart)),
        None => Cow::Borrowed(line),
    };
    let texts = texts.iter().map(|text| text.split('\n').map(shown));
    texts
        .map(|lines| Cow::Owned(lines.collect::<Vec<_>>().join("\n")))
        .collect()
}
