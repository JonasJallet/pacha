use eframe::egui;
use eframe::epaint::text::{Fonts, TextOptions};
use pacha_core::text::{exact, visible};

use super::letters::{is_noto, on_a_screen, with_japanese};

const WINDOW: i32 = 2;
const WIDER: f32 = 1.5;
const HALF_A_PIXEL: f32 = 0.5;
const ONE_PIXEL: f32 = 1.0;
const DENSITIES: [f32; 2] = [1.0, 2.0];
const NOT_AN_ACCENTED_LETTER: &str = "×÷ÆæÐðØøÞþßĐđĦħıĲĳĸŁłŉŊŋŒœŦŧſ";

struct Drawn {
    letter: char,
    advance: f32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    ink: Vec<f32>,
    total: f32,
}

impl Drawn {
    fn at(&self, x: i32, y: i32) -> f32 {
        let (x, y) = (x - self.left, y - self.top);
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        if inside {
            self.ink[(y * self.width + x) as usize]
        } else {
            0.0
        }
    }
}

struct Page<'a> {
    fonts: &'a egui::FontDefinitions,
    family: egui::FontFamily,
    density: f32,
}

impl Page<'_> {
    fn draw(&self, letters: &[char]) -> Vec<Drawn> {
        let mut fonts = Fonts::new(TextOptions::default(), self.fonts.clone());
        let font = egui::FontId::new(13.0, self.family.clone());
        let mut glyphs = Vec::new();
        for letter in letters {
            if !fonts.has_glyph(&font, *letter) {
                continue;
            }
            let galley = fonts.with_pixels_per_point(self.density).layout_no_wrap(
                letter.to_string(),
                font.clone(),
                egui::Color32::WHITE,
            );
            if let [glyph] = galley.rows[0].glyphs.as_slice() {
                glyphs.push(*glyph);
            }
        }
        let page = fonts.image();
        let drawn = glyphs.into_iter().map(|glyph| {
            let ([left, top], [right, bottom]) = (glyph.uv_rect.min, glyph.uv_rect.max);
            let row = |y: u16| usize::from(y) * page.size[0];
            let ink = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
            let ink = ink.map(|(x, y)| page.pixels[row(y) + usize::from(x)].a());
            let ink = Vec::from_iter(ink.map(|alpha| f32::from(alpha) / 255.0));
            let place = (glyph.pos + glyph.uv_rect.offset) * self.density;
            Drawn {
                letter: glyph.chr,
                advance: glyph.advance_width,
                left: place.x.round() as i32,
                top: place.y.round() as i32,
                width: i32::from(right - left),
                height: i32::from(bottom - top),
                total: ink.iter().sum(),
                ink,
            }
        });
        drawn.filter(|drawn| !drawn.ink.is_empty()).collect()
    }

    fn difference(&self, one: &Drawn, other: &Drawn, limit: f32) -> f32 {
        let density = self.density as i32;
        let side = WINDOW * density;
        let windows = |one: i32, other: i32| (one.max(other) + side - 1) / side + 1;
        let windows = windows(one.width, other.width) * windows(one.height, other.height);
        if (one.total - other.total).abs() / (density * density * windows) as f32 >= limit {
            return f32::INFINITY;
        }
        let sizes = (one.width - other.width)
            .abs()
            .max((one.height - other.height).abs());
        if sizes > 2 * side || one.advance > other.advance + WIDER {
            return f32::INFINITY;
        }
        let moves = (-density..=density)
            .flat_map(|down| (-2 * density..=2 * density).map(move |right| (right, down)));
        moves.fold(limit, |best, by| {
            best.min(largest_difference(one, other, by, side, best))
        })
    }
}

fn largest_difference(
    one: &Drawn,
    other: &Drawn,
    (right, down): (i32, i32),
    side: i32,
    limit: f32,
) -> f32 {
    let columns = one.left.min(other.left + right)
        ..(one.left + one.width).max(other.left + right + other.width);
    let rows =
        one.top.min(other.top + down)..(one.top + one.height).max(other.top + down + other.height);
    let pixel = (side * side) as f32 / (WINDOW * WINDOW) as f32;
    let width = columns.len();
    let mut apart: Vec<f32> = Vec::new();
    let mut sums = vec![0.0; width];
    let mut largest = 0.0_f32;
    for y in rows {
        let row = columns.clone();
        apart.extend(row.map(|x| (one.at(x, y) - other.at(x - right, y - down)).abs()));
        let new = apart.len() - width;
        for (x, sum) in sums.iter_mut().enumerate() {
            let old = (new + x).checked_sub(side as usize * width);
            *sum += apart[new + x] - old.map_or(0.0, |old| apart[old]);
        }
        let windows = (0..width).map(|x| {
            let window = sums[x..].iter().take(side as usize);
            window.sum::<f32>() / pixel
        });
        largest = windows.fold(largest, f32::max);
        if largest >= limit {
            return f32::INFINITY;
        }
    }
    largest
}

fn is_ascii_sign(c: char) -> bool {
    c.is_ascii_punctuation()
}

fn is_sign(c: char) -> bool {
    !c.is_alphabetic() || !(c.is_lowercase() || c.is_uppercase())
}

fn is_latin(c: char) -> bool {
    matches!(c, 'A'..='\u{2af}' | '\u{1e00}'..='\u{1eff}')
}

fn beyond_ascii() -> impl Iterator<Item = char> {
    ('\u{a1}'..='\u{1ffff}')
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}'))
        .filter(|c| !matches!(c, '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}'))
}

fn stays(show: fn(&str) -> String, c: char) -> bool {
    let text = format!("a{c}b");
    show(&text) == text
}

fn font_sets() -> Vec<egui::FontDefinitions> {
    let mut sets = vec![egui::FontDefinitions::default()];
    if let Some((ctx, _)) = with_japanese().filter(|(_, path)| is_noto(path)) {
        sets.push(on_a_screen(&ctx, |ctx| {
            ctx.fonts(|fonts| fonts.definitions().clone())
        }));
    }
    sets
}

fn assert_apart(
    families: &[egui::FontFamily],
    letters: &[char],
    ascii: &[char],
    limit: impl Fn(&Page<'_>) -> f32,
) {
    for fonts in &font_sets() {
        for family in families {
            for density in DENSITIES {
                let page = Page {
                    fonts,
                    family: family.clone(),
                    density,
                };
                let limit = limit(&page);
                let ascii = page.draw(ascii);
                let close = page.draw(letters).into_iter().filter_map(|drawn| {
                    let near = |other: &&Drawn| page.difference(&drawn, other, limit) < limit;
                    let other = ascii.iter().find(near)?;
                    Some(format!("{:?} {}", drawn.letter, other.letter))
                });
                let close = Vec::from_iter(close);
                assert!(close.is_empty(), "{family:?} at {density}: {close:?}");
            }
        }
    }
}

fn between_the_closest_ascii_signs(page: &Page<'_>) -> f32 {
    let signs = Vec::from_iter(('!'..='~').filter(|c| is_ascii_sign(*c)));
    let signs = page.draw(&signs);
    let pairs = signs
        .iter()
        .enumerate()
        .flat_map(|(at, one)| signs[..at].iter().map(move |other| (one, other)));
    pairs.fold(WINDOW as f32, |closest, (one, other)| {
        closest.min(page.difference(one, other, closest))
    })
}

const CARD: [egui::FontFamily; 1] = [egui::FontFamily::Monospace];
const BOTH: [egui::FontFamily; 2] = [egui::FontFamily::Monospace, egui::FontFamily::Proportional];

#[test]
fn no_sign_of_a_text_to_run_is_as_close_to_ascii_as_two_ascii_signs() {
    let ascii = Vec::from_iter('!'..='~');
    let signs = beyond_ascii().filter(|c| !c.is_alphabetic() && stays(exact, *c));
    assert_apart(
        &BOTH,
        &Vec::from_iter(signs),
        &ascii,
        between_the_closest_ascii_signs,
    );
    let ascii = Vec::from_iter(ascii.into_iter().filter(|c| is_ascii_sign(*c)));
    let marks = beyond_ascii().filter(|c| c.is_alphabetic() && is_sign(*c) && stays(exact, *c));
    assert_apart(
        &BOTH,
        &Vec::from_iter(marks),
        &ascii,
        between_the_closest_ascii_signs,
    );
}

#[test]
fn no_sign_of_a_text_to_read_is_drawn_like_an_ascii_one_on_the_card() {
    let ascii = Vec::from_iter('!'..='~');
    let signs = beyond_ascii().filter(|c| is_sign(*c) && stays(visible, *c));
    assert_apart(&CARD, &Vec::from_iter(signs), &ascii, |_| HALF_A_PIXEL);
}

fn letters(show: fn(&str) -> String, latin: bool) -> Vec<char> {
    let letters = beyond_ascii().filter(|c| c.is_alphabetic() && is_latin(*c) == latin);
    letters.filter(|c| stays(show, *c)).collect()
}

fn latin() -> Vec<char> {
    let accented = ('À'..='ž').filter(|c| !NOT_AN_ACCENTED_LETTER.contains(*c));
    let ascii = ('0'..='z').filter(char::is_ascii_alphanumeric);
    ascii.chain(accented).collect()
}

#[test]
fn no_letter_beside_a_latin_one_is_drawn_like_a_latin_one_in_a_text_to_run() {
    let letters = letters(exact, false);
    assert_apart(&BOTH, &letters, &latin(), |_| ONE_PIXEL);
    let mut ascii = latin();
    ascii.retain(char::is_ascii);
    assert_apart(&BOTH, &letters, &ascii, between_the_closest_ascii_signs);
}

#[test]
fn no_letter_beside_a_latin_one_is_drawn_like_a_latin_one_on_the_card() {
    assert_apart(&CARD, &letters(visible, false), &latin(), |_| ONE_PIXEL);
}

#[test]
fn no_latin_letter_of_a_text_to_run_is_drawn_like_an_ascii_one() {
    let mut ascii = latin();
    ascii.retain(char::is_ascii);
    assert_apart(&BOTH, &letters(exact, true), &ascii, |_| ONE_PIXEL);
}
