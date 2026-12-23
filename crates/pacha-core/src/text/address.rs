use std::ops::Range;

use super::alike::{is_ascii_blank, is_rare_blank};
use super::letters::is_japanese_letter;

const START: &str = "//";
const SCHEMES: [&str; 4] = ["http", "https", "ftp", "ssh"];
const SLASHES: [char; 2] = ['/', '\\'];
const USER_END: char = '@';
const FULL_STOP: char = '。';
const DOTS: [char; 4] = ['.', FULL_STOP, '．', '｡'];
const DOT_IN_HEXADECIMAL: &str = "%2e";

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

fn host_at_the_start(rest: &str) -> usize {
    let end = end_of_a_host(rest);
    let (host, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
    if after.starts_with('/') {
        end
    } else {
        without_the_sentence(host)
    }
}

fn names_a_site(before: &str) -> bool {
    SCHEMES.iter().any(|scheme| {
        let start = before.len().checked_sub(scheme.len());
        let end = start.and_then(|start| before.get(start..));
        end.is_some_and(|end| end.eq_ignore_ascii_case(scheme))
    })
}

fn holds_a_dot(part: &str) -> bool {
    part.contains(DOTS) || part.to_ascii_lowercase().contains(DOT_IN_HEXADECIMAL)
}

pub(super) struct Part {
    pub(super) place: Range<usize>,
    pub(super) is_a_host: bool,
}

pub(super) fn parts(text: &str, after_one_slash: bool) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut read_to = 0;
    for (at, colon) in text.match_indices(':') {
        let (before, after) = text.split_at_checked(at).unwrap_or_default();
        let after = after.strip_prefix(colon).unwrap_or_default();
        let has_a_slash = after_one_slash && after.starts_with(SLASHES) && names_a_site(before);
        if !after.starts_with(START) && !has_a_slash {
            continue;
        }
        let rest = after.trim_start_matches(SLASHES);
        let start = text.len() - rest.len();
        if start < read_to {
            continue;
        }
        let stop = rest.find(|c: char| c == '/' || is_blank(c));
        let stop = stop.unwrap_or(rest.len());
        read_to = start + stop;
        let mut add = |from: usize, to: usize, is_a_host: bool| {
            if is_a_host || rest.get(from..to).is_some_and(holds_a_dot) {
                let place = start + from..start + to;
                parts.push(Part { place, is_a_host });
            }
        };
        let mut end = host_at_the_start(rest);
        add(0, end, true);
        let user = rest.get(..stop).and_then(|site| site.rfind(USER_END));
        if let Some(user) = user.map(|at| at + USER_END.len_utf8()) {
            add(end, user, false);
            end = user + host_at_the_start(rest.get(user..).unwrap_or_default());
            add(user, end, true);
        }
        add(end, stop, false);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn a_text_full_of_addresses_is_not_read_again_for_each_one() {
        for address in [
            "http:\\a",
            "http:\\é.",
            "http:\\,.",
            "http:\\@.",
            "http:\\\".",
            "http:/",
            "://",
            "://@.",
        ] {
            let text = address.repeat(1_000);
            let parts = parts(&text, true);
            let read: usize = parts.iter().map(|part| part.place.len()).sum();
            assert!(read <= 2 * text.len(), "{address}: {read}");
        }
    }
}
