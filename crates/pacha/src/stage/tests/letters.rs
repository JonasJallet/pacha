use std::path::PathBuf;

use eframe::egui;

use crate::stage::letters::Letters;

fn on_a_screen<T>(ctx: &egui::Context, read: impl Fn(&egui::Context) -> T) -> T {
    let mut answer = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        answer = Some(read(ui.ctx()));
    });
    output.textures_delta.clear();
    answer.unwrap()
}

fn both_with(ctx: &egui::Context, text: &str) -> [String; 2] {
    on_a_screen(ctx, |ctx| {
        [
            egui::FontId::monospace(13.0),
            egui::FontId::proportional(13.0),
        ]
        .map(|font| Letters::new(ctx, font).written(text))
    })
}

fn both(text: &str) -> [String; 2] {
    both_with(&egui::Context::default(), text)
}

fn with_japanese() -> Option<(egui::Context, PathBuf)> {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx).map(|path| (ctx, path))
}

fn everywhere(text: &str) -> Vec<[String; 2]> {
    let mut all = vec![both(text)];
    all.extend(with_japanese().map(|(ctx, _)| both_with(&ctx, text)));
    all
}

fn alike(text: &str) -> [String; 2] {
    [text.to_owned(), text.to_owned()]
}

#[test]
fn a_mark_that_leaves_no_trace_is_written_out() {
    for (text, shown) in [
        ("deplo\u{335}y.sh", "deplo‹U+0335›y.sh"),
        ("e\u{302}\u{335}", "e\u{302}‹U+0335›"),
        ("\u{e9}\u{335}", "\u{e9}‹U+0335›"),
        ("a\u{93e}", "a‹U+093E›"),
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(shown), "{text:?}");
        }
    }
}

#[test]
fn a_mark_that_composes_with_its_letter_is_left_alone() {
    for text in [
        "e\u{302}te\u{301}",
        "c\u{327}a",
        "u\u{308}ber",
        "z\u{307}",
        "été ça über ‹U+061C›",
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(text), "{text:?}");
        }
    }
}

#[test]
fn a_mark_with_a_width_of_its_own_is_written_out_where_it_is_not_drawn() {
    for (text, card, button) in [
        ("1\u{301}", "1\u{301}", "1‹U+0301›"),
        ("a\u{307}", "a‹U+0307›", "a\u{307}"),
    ] {
        assert_eq!(both(text), [card, button], "{text:?}");
    }
}

#[test]
fn a_mark_is_not_kept_for_a_change_in_the_letter_under_it() {
    for text in ["\u{2126}\u{335}", "\u{1f79}\u{335}"] {
        let shown = text.replace('\u{335}', "‹U+0335›");
        for read in everywhere(text) {
            assert_eq!(read, alike(&shown), "{text:?}");
        }
    }
}

#[test]
fn a_character_without_a_drawing_is_written_out() {
    for (text, shown) in [
        ("a\u{2800}b", "a‹U+2800›b"),
        ("a\u{2028}b", "a‹U+2028›b"),
        ("\u{e01}", "‹U+0E01›"),
        ("👍\u{1f3fb}", "👍‹U+1F3FB›"),
        ("👨\u{200d}💻", "👨‹U+200D›💻"),
        ("\u{1face}\u{fe0f}", "‹U+1FACE›‹U+FE0F›"),
    ] {
        assert_eq!(both(text), alike(shown), "{text:?}");
    }
    assert_eq!(both("a\u{a0}b"), alike("a\u{a0}b"));
}

#[test]
fn a_mark_with_no_letter_before_it_is_written_out() {
    let missing = "\u{e01}\u{302}";
    assert_eq!(both(missing), alike("‹U+0E01›‹U+0302›"));
    for (text, shown) in [
        ("\u{302}a", "‹U+0302›a"),
        ("e\n\u{302}a", "e\n‹U+0302›a"),
        ("e\u{335}\u{302}", "e‹U+0335›‹U+0302›"),
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(shown), "{text:?}");
        }
    }
}

#[test]
fn an_emoji_keeps_the_mark_that_belongs_to_it() {
    for text in [
        "\u{26a0}\u{fe0f} Forcer",
        "\u{2764}\u{fe0f} Garder",
        "\u{2705} Oui",
        "🇫🇷",
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(text), "{text:?}");
        }
    }
    for (text, shown) in [
        ("a\u{fe0f}", "a‹U+FE0F›"),
        ("\u{26a0}\u{fe0f}\u{fe0f}", "\u{26a0}\u{fe0f}‹U+FE0F›"),
        ("\u{26a0} \u{fe0f}", "\u{26a0} ‹U+FE0F›"),
    ] {
        assert_eq!(both(text), alike(shown), "{text:?}");
    }
}

#[test]
fn a_pile_of_marks_is_written_out_after_the_fourth() {
    let [card, _] = both(&format!("a{}", "\u{301}".repeat(10)));
    let shown = format!("a{}{}", "\u{301}".repeat(4), "‹U+0301›".repeat(6));
    assert_eq!(card, shown);
}

#[test]
fn a_text_with_too_many_accented_letters_keeps_the_first_ones() {
    let ctx = egui::Context::default();
    let kept = |text: &str| both_with(&ctx, text)[0] == *text;
    let letters = ('!'..='\u{24ff}').flat_map(|c| ['\u{300}', '\u{301}'].map(|mark| [c, mark]));
    let drawn = Vec::from_iter(letters.map(String::from_iter).filter(|letter| kept(letter)));
    assert!(drawn.len() > 2_100, "{} letters", drawn.len());
    let known = drawn[..2_000].concat();
    let [card, _] = both_with(&ctx, &format!("{}{known}", drawn.concat()));
    assert!(card.starts_with(&known), "the first ones");
    assert!(card.ends_with(&known), "the ones already seen");
    assert_eq!(card.matches("‹U+").count(), drawn.len() - 2_000);
}

#[test]
fn a_japanese_text_is_left_alone_when_a_font_draws_it() {
    let text = "漢字\u{3000}か\u{3099}は\u{309a}ｶ\u{ff9e}";
    if let Some((ctx, path)) = with_japanese() {
        assert_eq!(both_with(&ctx, text), alike(text));
        if path.ends_with("NotoSansCJK-Regular.ttc") {
            assert_eq!(both_with(&ctx, "漢\u{323}"), alike("漢‹U+0323›"));
        }
    }
    let codes = "‹U+6F22›‹U+5B57›‹U+3000›‹U+304B›‹U+3099›‹U+306F›‹U+309A›‹U+FF76›‹U+FF9E›";
    assert_eq!(both(text), alike(codes));
}

#[test]
fn a_font_of_the_card_is_asked_again_for_a_new_text() {
    let ctx = egui::Context::default();
    let read = on_a_screen(&ctx, |ctx| {
        let mut letters = Letters::new(ctx, egui::FontId::monospace(13.0));
        ["\u{e01}a", "\u{e01}\u{e02}", "e\u{302}", "o\u{302}\u{335}"]
            .map(|text| letters.written(text))
    });
    let shown = [
        "‹U+0E01›a",
        "‹U+0E01›‹U+0E02›",
        "e\u{302}",
        "o\u{302}‹U+0335›",
    ];
    assert_eq!(read, shown);
}
