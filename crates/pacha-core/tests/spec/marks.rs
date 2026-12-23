use pacha_core::text::{visible, visible_again};

#[test]
fn a_skin_tone_is_always_written_out() {
    for (text, shown) in [
        ("get1\u{1f3fb}.example", "get1‹U+1F3FB›.example"),
        ("https://👍\u{1f3fb}.ws", "https://‹U+1F44D›‹U+1F3FB›.ws"),
        ("a\u{1f3fa}\u{1f3fb}", "a\u{1f3fa}‹U+1F3FB›"),
        ("a\u{1f3ff}\u{1f400}", "a‹U+1F3FF›\u{1f400}"),
        ("\u{1f3fd}", "‹U+1F3FD›"),
        ("👍 \u{1f3fd}", "👍 ‹U+1F3FD›"),
        ("👍\u{1f3fb}", "👍‹U+1F3FB›"),
        ("👍\u{1f3ff}", "👍‹U+1F3FF›"),
        ("👍\u{1f3fb}\u{1f3fb}", "👍‹U+1F3FB›‹U+1F3FB›"),
        ("👍\u{1f3fb}👍\u{1f3ff}", "👍‹U+1F3FB›👍‹U+1F3FF›"),
        ("☝\u{fe0f}\u{1f3fb}", "☝\u{fe0f}‹U+1F3FB›"),
        ("☝\u{1f3fb}\u{fe0f}", "☝‹U+1F3FB›‹U+FE0F›"),
    ] {
        assert_eq!(visible(text), shown, "{text:?}");
    }
}

#[test]
fn a_voicing_mark_stays_only_right_after_a_kana() {
    for (first, last) in [
        ('\u{3041}', '\u{3096}'),
        ('\u{309d}', '\u{309f}'),
        ('\u{30a1}', '\u{30ff}'),
        ('\u{31f0}', '\u{31ff}'),
        ('\u{ff66}', '\u{ff9d}'),
    ] {
        for mark in ['\u{3099}', '\u{309a}', '\u{ff9e}', '\u{ff9f}'] {
            let kept = |letter: char| {
                let text = format!("{letter}{mark}");
                visible(&text) == text
            };
            let beside = |code: Option<u32>| code.and_then(char::from_u32).unwrap();
            assert!(kept(first) && kept(last), "{first:?} to {last:?}");
            let before = beside(u32::from(first).checked_sub(1));
            let after = beside(u32::from(last).checked_add(1));
            assert!(!kept(before), "before {first:?}");
            assert!(!kept(after), "after {last:?}");
        }
    }
    for (text, shown) in [
        ("か\u{3099}き\u{3099}", "か\u{3099}き\u{3099}"),
        ("か\u{3099}\u{3099}", "か\u{3099}‹U+3099›"),
        ("get1\u{3099}.example", "get1‹U+3099›.example"),
        ("漢\u{309a}", "漢‹U+309A›"),
        ("get1\u{ff9e}.example", "get1‹U+FF9E›.example"),
        ("ｶ\u{ff9e}ﾊ\u{ff9f}", "ｶ\u{ff9e}ﾊ\u{ff9f}"),
        ("ｶ\u{ff9e}\u{ff9e}", "ｶ\u{ff9e}‹U+FF9E›"),
        ("か\u{3099}\u{ff9e}", "か\u{3099}‹U+FF9E›"),
        ("漢\u{ff9f}", "漢‹U+FF9F›"),
        ("か\u{fe0f}", "か‹U+FE0F›"),
        ("か\u{1f3fb}", "か‹U+1F3FB›"),
        ("👍\u{3099}", "👍‹U+3099›"),
    ] {
        assert_eq!(visible(text), shown, "{text:?}");
    }
}

#[test]
fn a_text_cut_anywhere_is_written_out_the_same_way_twice() {
    let text =
        "a\u{1f3fb}👍\u{1f3fb}\u{1f3fc}⚠\u{fe0f}\u{1f3fd}\u{fe0f}か\u{3099}\u{3099}1\u{20e3}";
    let once = visible(text);
    assert_eq!(visible_again(&once), once);
    for whole in [text, &once] {
        for (cut, _) in whole.char_indices() {
            for part in [&whole[..cut], &whole[cut..]] {
                let once = visible(part);
                assert_eq!(visible_again(&once), once, "{part:?}");
            }
        }
    }
}
