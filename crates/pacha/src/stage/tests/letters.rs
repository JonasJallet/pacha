use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui;
use pacha_core::text::visible;

use super::card_accents::ACCENTS;
use crate::stage::bubble::CARD_EDGE_ROOM;
use crate::stage::letters::Letters;

pub(super) fn on_a_screen<T>(ctx: &egui::Context, read: impl Fn(&egui::Context) -> T) -> T {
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

pub(super) fn with_japanese() -> Option<(egui::Context, PathBuf)> {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx).map(|path| (ctx, path))
}

pub(super) fn is_noto(path: &Path) -> bool {
    path.ends_with("NotoSansCJK-Regular.ttc")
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
        ("k\u{301}", "k\u{301}", "k‹U+0301›"),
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
    let [card, _] = both("a\u{300}\u{301}\u{303}\u{309}\u{323}\u{300}");
    let shown = "a\u{300}\u{301}\u{303}\u{309}‹U+0323›‹U+0300›";
    assert_eq!(card, shown);
}

#[test]
fn a_mark_said_twice_on_a_letter_is_written_out_the_second_time() {
    let pile = format!("a{}", "\u{301}".repeat(10));
    let codes = format!("a\u{301}{}", "‹U+0301›".repeat(9));
    assert_eq!(both(&pile), alike(&codes));
    assert_eq!(both("n\u{311}\u{311}")[1], "n\u{311}‹U+0311›");
    let apart = both("n\u{311}\u{327}\u{311}");
    assert_eq!(apart[1], "n\u{311}\u{327}‹U+0311›");
}

#[test]
fn a_mark_after_anything_but_a_letter_is_written_out() {
    for (text, shown) in [
        ("get1\u{17c1}.example", "get1‹U+17C1›.example"),
        ("~/\u{17b7}", "~/‹U+17B7›"),
        ("old_\u{17c1}backup", "old_‹U+17C1›backup"),
        ("1\u{300}\u{e31}", "1‹U+0300›‹U+0E31›"),
        ("1\u{301}", "1‹U+0301›"),
        ("a \u{301}", "a ‹U+0301›"),
        ("\u{26a0}\u{301}", "\u{26a0}‹U+0301›"),
        ("\u{26a0}\u{fe0f}\u{301}", "\u{26a0}\u{fe0f}‹U+0301›"),
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(shown), "{text:?}");
        }
    }
}

#[test]
fn a_mark_that_erases_the_one_before_it_is_written_out() {
    for (text, shown) in [
        ("lec\u{30c}\u{327}on", "lec\u{30c}‹U+0327›on"),
        ("a\u{302}\u{328}", "a\u{302}‹U+0328›"),
        ("o\u{304}\u{31b}", "o\u{304}‹U+031B›"),
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(shown), "{text:?}");
        }
    }
}

#[test]
fn a_mark_drawn_only_after_some_letters_is_written_out() {
    for read in everywhere("getˆ\u{17b6}x") {
        assert_eq!(read, alike("getˆ‹U+17B6›x"));
    }
    if let Some((ctx, _)) = with_japanese() {
        let shown = "データー‹U+17BE›漢";
        assert_eq!(both_with(&ctx, "データー\u{17be}漢"), alike(shown));
    }
}

#[test]
fn a_mark_after_a_letter_drawn_apart_is_written_out() {
    for letter in ['ʼ', 'ˉ', 'ℓ', 'ℵ'] {
        for mark in ['\u{300}', '\u{311}', '\u{17b7}', '\u{dd9}'] {
            let shown = format!("x{letter}‹U+{:04X}›x", u32::from(mark));
            for read in everywhere(&format!("x{letter}{mark}x")) {
                assert_eq!(read, alike(&shown), "{letter} {mark:?}");
            }
        }
    }
    for (text, shown) in [
        ("Ａℵ\u{dd9}", "Ａℵ‹U+0DD9›"),
        ("ƀʼ\u{311}\u{17b7}x", "ƀʼ‹U+0311›‹U+17B7›x"),
    ] {
        assert_eq!(both(text)[0], shown);
    }
}

#[test]
fn a_mark_that_is_another_one_under_a_second_number_is_written_out() {
    for (mark, code) in [
        ('\u{340}', "‹U+0340›"),
        ('\u{341}', "‹U+0341›"),
        ('\u{343}', "‹U+0343›"),
        ('\u{344}', "‹U+0344›"),
    ] {
        for letter in ['a', 'e', 'α', 'ι'] {
            for read in everywhere(&format!("{letter}{mark}")) {
                assert_eq!(read, alike(&format!("{letter}{code}")), "{letter}");
            }
        }
        if let Some((ctx, _)) = with_japanese().filter(|(_, path)| is_noto(path)) {
            let shown = format!("か\u{300}{code}");
            assert_eq!(both_with(&ctx, &format!("か\u{300}{mark}")), alike(&shown));
        }
    }
}

#[test]
fn a_mark_too_high_for_the_card_is_written_out() {
    for (text, shown) in [
        (ACCENTS, ACCENTS),
        (
            "A\u{300}\u{301}\u{303}\u{309}",
            "A\u{300}\u{301}\u{303}‹U+0309›",
        ),
        ("TIE\u{302}\u{301}NG", "TIE\u{302}\u{301}NG"),
    ] {
        assert_eq!(both(text)[0], shown);
    }
}

#[test]
fn a_blank_at_the_end_of_a_line_is_written_out() {
    for (text, shown) in [
        ("deploy.sh\u{a0}", "deploy.sh‹U+00A0›"),
        ("deploy.sh\u{202f}", "deploy.sh‹U+202F›"),
        ("a\u{a0} \u{202f}\t ", "a‹U+00A0› ‹U+202F›\t "),
        ("a\u{a0}\nb\u{202f}\n", "a‹U+00A0›\nb‹U+202F›\n"),
        ("\u{a0}", "‹U+00A0›"),
        ("Oui\u{202f}?\n\u{a0}b", "Oui\u{202f}?\n\u{a0}b"),
    ] {
        for read in everywhere(text) {
            assert_eq!(read, alike(shown), "{text:?}");
        }
    }
    if let Some((ctx, _)) = with_japanese() {
        let shown = "漢\u{3000}字‹U+3000›";
        assert_eq!(both_with(&ctx, "漢\u{3000}字\u{3000}"), alike(shown));
    }
}

const SIGNS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@[\\]^_`{|}~\
    \u{a0}«»‹›…–—·•°²½§€£×÷‘’“”→←\u{26a0}\u{2705}🇫、。「」〜０！";
const LETTERS: &str = "acnogÉẾABßøıŋªʒʼˆαώΩᾳбйяաևაẁℓ\u{2126}Ⓜﬁａ🅰かハー々ｶㇰㄅㄱ漢豈〇Ⅳᄀ가각";

fn drawing(ctx: &egui::Context, font: &egui::FontId, text: &str) -> Vec<(char, [u16; 4], f32)> {
    let ink = egui::Color32::BLACK;
    let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.into(), font.clone(), ink));
    let glyphs = galley.rows.iter().flat_map(|row| &row.glyphs);
    let drawn = glyphs.map(|glyph| {
        let ([left, top], [right, bottom]) = (glyph.uv_rect.min, glyph.uv_rect.max);
        (glyph.chr, [left, top, right, bottom], glyph.advance_width)
    });
    drawn
        .filter(|(_, [left, top, right, bottom], advance)| {
            (left, top) != (right, bottom) || *advance > 0.0
        })
        .collect()
}

fn marks(ctx: &egui::Context, font: &egui::FontId) -> Vec<char> {
    let all = Vec::from_iter('\u{300}'..='\u{1ffff}');
    let apart = String::from_iter(all.iter().flat_map(|c| ['a', *c]));
    let drawn = drawing(ctx, font, &apart);
    let alone: HashSet<char> = drawn.into_iter().map(|(c, ..)| c).collect();
    let own = |c: &char| alone.contains(c) || *c == '\u{fe0f}';
    all.into_iter().filter(|c| !own(c)).collect()
}

fn is_badly_placed(ctx: &egui::Context, font: &egui::FontId, text: &str) -> bool {
    let ink = egui::Color32::BLACK;
    let galley = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.into(), font.clone(), ink));
    let row = &galley.rows[0];
    let room = -CARD_EDGE_ROOM..=row.size.y + CARD_EDGE_ROOM;
    let mut places = HashSet::new();
    let painted = row.glyphs.iter().filter(|glyph| glyph.uv_rect.size.y > 0.0);
    painted.into_iter().any(|glyph| {
        let place = glyph.pos + glyph.uv_rect.offset;
        let seen = room.contains(&(place.y + glyph.uv_rect.size.y / 2.0));
        let same = (place.x.to_bits(), place.y.to_bits(), glyph.uv_rect.min);
        !seen || !places.insert(same)
    })
}

fn badly_placed(ctx: &egui::Context, font: &egui::FontId) -> Vec<String> {
    let marks = marks(ctx, font);
    let after = |base: char| {
        let mut letters = Letters::new(ctx, font.clone());
        let mut kept = |text: &String| visible(text) == *text && letters.written(text) == *text;
        let mut ones = Vec::from_iter(marks.iter().map(|mark| format!("{base}{mark}")));
        ones.retain(&mut kept);
        let two = |one: &String| {
            let seconds = ones.iter().filter_map(|other| other.chars().last());
            Vec::from_iter(seconds.map(|mark| format!("{one}{mark}")))
        };
        let mut twos = Vec::from_iter(ones.iter().flat_map(two));
        twos.retain(&mut kept);
        twos.append(&mut ones);
        twos.retain(|text| is_badly_placed(ctx, font, text));
        twos
    };
    LETTERS.chars().flat_map(after).collect()
}

fn hidden(ctx: &egui::Context, font: &egui::FontId) -> Vec<String> {
    let marks = marks(ctx, font);
    assert!(marks.len() > 1_500, "{} marks", marks.len());
    let after = |base: char| {
        let with = |mark: &char| format!("get{base}{mark}x");
        let texts = marks.iter().map(with).filter(|text| visible(text) == *text);
        let texts = Vec::from_iter(texts);
        let shown = Letters::new(ctx, font.clone()).written(&texts.join("\n"));
        let without = drawing(ctx, font, &format!("get{base}x"));
        let kept = shown.lines().filter(|line| !line.contains("‹U+"));
        let hidden = kept.filter(|line| drawing(ctx, font, line) == without);
        Vec::from_iter(hidden.map(str::to_owned))
    };
    SIGNS
        .chars()
        .chain(LETTERS.chars())
        .flat_map(after)
        .collect()
}

fn nothing_is_hidden(ctx: &egui::Context, known: bool) {
    for font in [
        egui::FontId::monospace(13.0),
        egui::FontId::proportional(13.0),
    ] {
        let hidden = on_a_screen(ctx, |ctx| {
            let mut hidden = hidden(ctx, &font);
            if known && hidden.is_empty() {
                hidden.append(&mut badly_placed(ctx, &font));
            }
            hidden
        });
        let few = &hidden[..hidden.len().min(5)];
        assert!(hidden.is_empty(), "{} in {font:?}: {few:?}", hidden.len());
    }
}

#[test]
fn no_mark_is_hidden_in_a_text() {
    nothing_is_hidden(&egui::Context::default(), true);
}

#[test]
fn no_mark_is_hidden_in_a_text_with_a_japanese_font() {
    if let Some((ctx, path)) = with_japanese() {
        nothing_is_hidden(&ctx, is_noto(&path));
    }
}

#[test]
fn a_text_with_too_many_accented_letters_keeps_the_first_ones() {
    let ctx = egui::Context::default();
    let kept = |text: &str| both_with(&ctx, text)[0] == *text;
    let marks = Vec::from_iter('\u{300}'..='\u{30f}');
    let letters = ('A'..='\u{58f}').flat_map(|c| marks.iter().map(move |mark| [c, *mark]));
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
        if is_noto(&path) {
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

fn cuts(text: &str, letters: usize) -> [Option<String>; 2] {
    let [start, ends, _] = all_cuts(text, letters);
    [start, ends]
}

fn all_cuts(text: &str, letters: usize) -> [Option<String>; 3] {
    on_a_screen(&egui::Context::default(), |ctx| {
        let mut around = Letters::new(ctx, egui::FontId::proportional(13.0));
        let text = around.written(text);
        let ends = (letters / 2, letters / 2 - 1);
        [
            around.start_of(&text, 13.0, letters),
            around.ends_of(&text, 13.0, ends, false),
            around.ends_of(&text, 13.0, ends, true),
        ]
    })
}

#[test]
fn a_text_is_cut_by_its_width_and_never_inside_a_letter() {
    let thai = "‹U+0E01›";
    for (letter, start, end, shown) in [
        ("n", 18, (9, 8), "n"),
        ("i", 43, (23, 20), "i"),
        ("W", 11, (5, 5), "W"),
        ("W\u{302}", 11, (5, 5), "W\u{302}"),
        ("\u{26a0}\u{fe0f}", 10, (5, 4), "\u{26a0}\u{fe0f}"),
        ("\u{e01}", 2, (1, 1), thai),
        ("\u{1face}", 2, (1, 1), "‹U+1FACE›"),
    ] {
        let cut = [
            format!("{}…", shown.repeat(start)),
            format!("{}…{}", shown.repeat(end.0), shown.repeat(end.1)),
        ];
        assert_eq!(cuts(&letter.repeat(60), 20), cut.map(Some), "{letter:?}");
    }
    for text in ["‹U+0E01", "‹U+0E0Z›", "‹U+E01›", "‹U+0E01E01›"] {
        let [start, _] = cuts(&format!("{text}{}", "n".repeat(60)), 6);
        let is_open = |start: String| start.starts_with("‹U+") && !start.contains('›');
        assert!(start.is_some_and(is_open), "{text} is not a code");
    }
}

#[test]
fn a_text_that_fits_is_never_cut() {
    for text in [
        "n".repeat(20),
        "W".repeat(12),
        "\u{e01}".repeat(2),
        "a … b".into(),
    ] {
        assert_eq!(cuts(&text, 20), [None, None], "{text}");
    }
    let wider = "n".repeat(21);
    assert!(cuts(&wider, 20).iter().all(Option::is_some));
}

#[test]
fn a_text_already_cut_by_the_core_has_one_mark() {
    let wide = "W".repeat(12);
    for (text, start, ends, once) in [
        (
            format!("nnn…{wide}"),
            "nnn…WWWWWWWW…",
            "nnn…WWW…WWWWW",
            "nnn…WWWWW",
        ),
        (
            format!("{wide}…nnn"),
            "WWWWWWWWWWW…",
            "WWWWW…WW…nnn",
            "WWWWW…nnn",
        ),
        (
            format!("nnn    {wide}{wide}"),
            "nnn    WWWWWWWW…",
            "nnn    WWW…WWWWW",
            "nnn    WWW…WWWWW",
        ),
    ] {
        let cut = [start, ends, once].map(|text| Some(text.to_owned()));
        assert_eq!(all_cuts(&text, 20), cut, "{text}");
    }
    let [start, _] = cuts(&format!("nnn{}", " ".repeat(80)), 20);
    assert_eq!(start.as_deref(), Some("nnn…"), "no blank before the mark");
}
