use super::look_alikes::{assert_exact_only, assert_shown, assert_written_out};
use pacha_core::text::{visible, visible_again};

fn assert_unchanged(texts: &[&str]) {
    for text in texts {
        assert_eq!(visible(text), *text);
    }
}

#[test]
fn an_ordinary_text_stays_as_it_is_in_a_text_to_read() {
    assert_unchanged(&[
        "L’outil « Pacha » : déjà prêt — 5 % de moins, n’est-ce pas ?",
        "« L’été »\u{a0}: 10\u{a0}km, 1\u{202f}000\u{a0}€, 14\u{202f}h ; œuvre…",
        "設定ファイルを開く（例：config.toml）。サーバー「開発」は、一覧で確認！",
        "\u{3000}日本語の段落、次の行。",
        "Tiếng Việt: Xin chào thế giới, đường dẫn tới tệp",
        "Sınıf ışığı açık, İstanbul’da ılık",
        "# Projet\n\n├── src\n│   └── main.rs\n└── README.md",
        "✅ fait 🎉 ❤\u{fe0f} ⚠\u{fe0f} → voir",
        "let ν_max = c / λ; // σ² ≤ π·r², Δx ≈ 0,5 ± 0,1",
        "f(ν) = 2πr, χ_max ∈ ℝ",
        "Все счета в хосте, Το όνομα του αρχείου",
    ]);
}

#[test]
fn a_word_between_the_signs_of_a_page_is_not_tied_to_a_latin_one() {
    assert_unchanged(&[
        "<h1>МОСКВА</h1>",
        "<td>Все</td>",
        "{\"title\":\"Все\"}",
        "[Все](https://x.y)",
        "<label>ΟΝΟΜΑ</label>",
        "title(\u{441}\u{43e})",
        "a,\u{445}",
        "a=\u{445}",
        "a\u{a0}:\u{445}",
    ]);
}

#[test]
fn an_armenian_or_a_german_mark_stays_where_its_language_puts_it() {
    assert_unchanged(&[
        "Ինչո\u{55d}ւ",
        "Բարեւ\u{55d} բոլորին",
        "Er sagt \u{201a}ja\u{2018}.",
        "\u{201a}ja\u{2018}",
        "(\u{201a}ja\u{2018})",
        "„\u{201a}ja\u{2018}“",
    ]);
    assert_shown(&[
        ("a\u{55d}b", "a‹U+055D›b", "a‹U+055D›b"),
        (
            "echo \u{55d}ls\u{55d}",
            "echo ‹U+055D›ls‹U+055D›",
            "echo ‹U+055D›ls‹U+055D›",
        ),
        ("{a\u{201a}b}", "{a‹U+201A›b}", "{a‹U+201A›b}"),
        ("a\u{201a} b", "a‹U+201A› b", "a‹U+201A› b"),
        ("a \u{201a} b", "a ‹U+201A› b", "a ‹U+201A› b"),
        ("x \u{201a}ja", "x ‹U+201A›ja", "x \u{201a}ja"),
    ]);
}

#[test]
fn a_word_is_tied_to_a_latin_one_by_what_ties_an_address_or_a_path() {
    assert_written_out(&[
        ("docs.\u{445}", "docs.‹U+0445›"),
        ("docs/\u{445}", "docs/‹U+0445›"),
        ("docs:\u{445}", "docs:‹U+0445›"),
        ("docs@\u{445}", "docs@‹U+0445›"),
        ("docs_\u{445}", "docs_‹U+0445›"),
        ("\u{445}-docs", "‹U+0445›-docs"),
        ("v2.0/\u{445}", "v2.0/‹U+0445›"),
        ("docs\u{2024}\u{445}", "docs‹U+2024›‹U+0445›"),
        ("docs.\u{202e}\u{445}", "docs.‹U+202E›‹U+0445›"),
        ("\u{445}.\u{43e}.docs", "‹U+0445›.‹U+043E›.docs"),
        ("docs.\u{445}.\u{43e}", "docs.‹U+0445›.‹U+043E›"),
        (
            "my-\u{455}\u{4bb}\u{43e}\u{440}.x",
            "my-‹U+0455›‹U+04BB›‹U+043E›‹U+0440›.x",
        ),
        (
            "get-\u{440}\u{430}\u{441}\u{435}",
            "get-‹U+0440›‹U+0430›‹U+0441›‹U+0435›",
        ),
        (
            "www.\u{430}\u{440}\u{440}\u{4cf}\u{435}.com",
            "www.‹U+0430›‹U+0440›‹U+0440›‹U+04CF›‹U+0435›.com",
        ),
        ("\u{4cf}s", "‹U+04CF›s"),
        ("\u{261}it", "‹U+0261›it"),
        ("m\u{1f79}n", "m‹U+1F79›n"),
    ]);
}

#[test]
fn an_ending_after_a_hyphen_stays_in_a_text_to_read() {
    assert_exact_only(&[
        ("Docker-\u{430}", "Docker-‹U+0430›"),
        ("Docker-\u{430}\u{445}", "Docker-‹U+0430›‹U+0445›"),
        ("Docker-\u{430}.", "Docker-‹U+0430›."),
        ("(Docker-\u{430}),", "(Docker-‹U+0430›),"),
    ]);
    assert_written_out(&[
        (
            "Docker-\u{430}\u{445}\u{440}",
            "Docker-‹U+0430›‹U+0445›‹U+0440›",
        ),
        ("Docker-\u{430}.com", "Docker-‹U+0430›.com"),
        ("Docker-\u{430}/1", "Docker-‹U+0430›/1"),
        ("Docker--\u{430}", "Docker--‹U+0430›"),
        ("a.\u{445}-\u{430}", "a.‹U+0445›-‹U+0430›"),
    ]);
}

#[test]
fn a_private_character_or_a_minus_below_the_line_is_always_written_out() {
    assert_written_out(&[
        ("a\u{e000}b", "a‹U+E000›b"),
        ("a\u{f001}b", "a‹U+F001›b"),
        ("a\u{f8ff}b", "a‹U+F8FF›b"),
        ("a\u{f0000}b", "a‹U+F0000›b"),
        ("a\u{10ffff}b", "a‹U+10FFFF›b"),
        ("a \u{208b}b", "a ‹U+208B›b"),
        ("./x \u{ff70}n", "./x ‹U+FF70›n"),
    ]);
    assert_unchanged(&["a\u{d7ff}b", "a\u{f900}b", "x\u{207b}\u{b9}", "ｻｰﾊﾞｰ"]);
}

#[test]
fn a_code_that_was_typed_does_not_pass_for_one_of_ours_in_a_text_to_read() {
    let typed = "a ‹U+2223› b";
    let shown = "a ‹U+2039›U+2223› b";
    assert_eq!(visible(typed), shown);
    assert_eq!(visible_again(shown), shown);
    assert_unchanged(&["‹a›", "a ‹–› b", "‹ U+2223›"]);
}

#[test]
fn a_blank_before_a_sign_of_french_stays_in_a_text_to_read() {
    assert_unchanged(&["prêt\u{a0};", "prêt\u{202f}!", "5\u{202f}km"]);
}
