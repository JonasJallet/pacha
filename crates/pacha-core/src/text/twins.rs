use std::collections::HashMap;

use super::alike::{Rule, is_rare_blank, written, written_apart};
use super::letters::letter_like;
use super::signs::sign_like;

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
    sign.or_else(|| letter_like(c).map(|letter| (Kind::Letter, letter)))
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

fn told(line: &str, rule: Rule, apart: &[Kind]) -> String {
    let end = line.trim_end_matches(is_blank).len();
    written_apart(line, rule, |at, c| {
        let kind = if c == ' ' {
            (at >= end).then_some(Kind::Blank)
        } else {
            read_as(c).map(|(kind, _)| kind)
        };
        kind.is_some_and(|kind| apart.contains(&kind))
    })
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

pub(crate) fn told_apart(texts: &[&str], rule: Rule) -> Vec<String> {
    let mut groups: HashMap<String, Group<'_>> = HashMap::new();
    for line in texts.iter().flat_map(|text| text.split('\n')) {
        let group = groups.entry(folded(line, None));
        group.or_insert_with(|| Group::new(line)).compare(line);
    }
    groups.retain(|_, group| !group.apart.is_empty());
    if groups.is_empty() {
        return texts.iter().map(|text| written(text, rule)).collect();
    }
    let shown = |line: &str| match groups.get(&folded(line, None)) {
        Some(group) => told(line, rule, &group.apart),
        None => written(line, rule),
    };
    let texts = texts.iter().map(|text| text.split('\n').map(shown));
    texts
        .map(|lines| lines.collect::<Vec<_>>().join("\n"))
        .collect()
}
