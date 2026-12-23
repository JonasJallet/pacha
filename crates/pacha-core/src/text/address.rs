use std::ops::Range;

use super::alike::{is_ascii_blank, is_rare_blank};
use super::letters::is_japanese_letter;

const START: &str = "://";
const FULL_STOP: char = '。';
const DOTS: [char; 4] = ['.', FULL_STOP, '．', '｡'];

fn is_blank(c: char) -> bool {
    is_ascii_blank(c) || c == '\r' || is_rare_blank(c)
}

fn ends_an_address(c: char) -> bool {
    is_blank(c)
        || matches!(
            c,
            '/' | '"'
                | '\''
                | '`'
                | ')'
                | ']'
                | '>'
                | '}'
                | ','
                | '）'
                | '」'
                | '』'
                | '】'
                | '〉'
                | '》'
                | '、'
                | '，'
        )
}

fn closes(c: char) -> bool {
    matches!(
        c,
        '”' | '’'
            | '»'
            | '…'
            | '）'
            | '」'
            | '』'
            | '】'
            | '〉'
            | '》'
            | '、'
            | '。'
            | '，'
            | '！'
            | '？'
            | '：'
            | '；'
    )
}

fn end_of_a_host(rest: &str) -> usize {
    let mut letters = rest.char_indices().peekable();
    while let Some((at, c)) = letters.next() {
        let after = letters.peek().map(|(_, c)| *c);
        let goes_on = |c: char| !(is_blank(c) || closes(c) || is_japanese_letter(c));
        if ends_an_address(c) || (c == FULL_STOP && !after.is_some_and(goes_on)) {
            return at;
        }
    }
    rest.len()
}

fn without_the_sentence(host: &str) -> usize {
    let whole = host.trim_end_matches(['.', ':', ';', '!', '?']);
    let label = whole.rfind(DOTS).map_or(whole, |dot| {
        whole
            .get(dot..)
            .unwrap_or_default()
            .trim_start_matches(DOTS)
    });
    let ascii = label.find(|c: char| !c.is_ascii()).unwrap_or(label.len());
    let (name, sentence) = label.split_at_checked(ascii).unwrap_or((label, ""));
    let goes_on = whole.len() == host.len();
    let is_left_out =
        |c: char| closes(c) || (goes_on && (c.is_ascii_alphanumeric() || is_japanese_letter(c)));
    if name.ends_with(|c: char| c.is_ascii_alphanumeric()) && sentence.chars().all(is_left_out) {
        whole.len() - sentence.len()
    } else {
        host.len()
    }
}

pub(super) fn hosts(text: &str) -> Vec<Range<usize>> {
    let starts = text.match_indices(START).map(|(at, _)| at + START.len());
    let hosts = starts.map(|start| {
        let rest = text.get(start..).unwrap_or_default();
        let end = end_of_a_host(rest);
        let (host, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
        let end = if after.starts_with('/') {
            end
        } else {
            without_the_sentence(host)
        };
        start..start + end
    });
    hosts.collect()
}
