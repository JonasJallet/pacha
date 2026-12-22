mod json;
mod number;

pub use json::{JSON_DEPTH, parse, parse_bounded, stringify, to_js_string};
pub use number::{
    MAX_EXACT, clamp, exact_f64, max, min, number, number_to_string, round_half_up,
    serialize_number, serialize_optional_number, sign, whole,
};

pub fn present(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

pub fn head(text: &str, units: usize) -> &str {
    let mut used = 0;
    for (index, c) in text.char_indices() {
        used += c.len_utf16();
        if used > units {
            return text.get(..index).unwrap_or_default();
        }
    }
    text
}

pub fn tail(text: &str, units: usize) -> &str {
    let mut used = 0;
    for (index, c) in text.char_indices().rev() {
        used += c.len_utf16();
        if used > units {
            return text.get(index + c.len_utf8()..).unwrap_or_default();
        }
    }
    text
}

pub fn slice_units(text: &str, units: usize) -> String {
    let kept = head(text, units);
    let mut out = String::from(kept);
    let split = utf16_len(kept) < units
        && text
            .get(kept.len()..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.len_utf16() == 2);
    if split {
        out.push('\u{fffd}');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_follows_javascript_not_unicode() {
        for c in [
            '\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{a0}', '\u{1680}', '\u{2000}', '\u{200a}',
            '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
        ] {
            assert!(is_space(c), "{c:?}");
        }
        for c in ['\u{85}', '\u{180e}', '\u{200b}', 'a', '_'] {
            assert!(!is_space(c), "{c:?}");
        }
    }

    #[test]
    fn trim_uses_the_javascript_spaces() {
        assert_eq!(trim("\u{feff} a b\u{3000}"), "a b");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert_eq!(trim_end(" a \u{2028}"), " a");
    }

    #[test]
    fn utf16_len_counts_an_emoji_twice() {
        assert_eq!(utf16_len("a😀é"), 4);
        assert_eq!(utf16_len(""), 0);
    }

    #[test]
    fn head_and_tail_never_split_a_pair() {
        assert_eq!(head("ab😀", 4), "ab😀");
        assert_eq!(head("ab😀", 3), "ab");
        assert_eq!(head("abc", 0), "");
        assert_eq!(tail("😀ab", 4), "😀ab");
        assert_eq!(tail("😀ab", 3), "ab");
        assert_eq!(tail("abc", 10), "abc");
    }

    #[test]
    fn slice_units_marks_a_split_pair() {
        assert_eq!(slice_units("ab😀", 3), "ab\u{fffd}");
        assert_eq!(slice_units("ab😀", 4), "ab😀");
        assert_eq!(slice_units("abc", 2), "ab");
    }

    #[test]
    fn present_treats_an_empty_text_as_absent() {
        assert_eq!(present(Some("a")), Some("a"));
        assert_eq!(present(Some("")), None);
        assert_eq!(present(None), None);
    }

    #[test]
    fn cutting_a_character_in_half_follows_javascript() {
        assert_eq!(tail("😀", 1), "");
        assert_eq!(slice_units("😀", 1), "\u{fffd}");
        assert_eq!(head("", 0), "");
    }
}
