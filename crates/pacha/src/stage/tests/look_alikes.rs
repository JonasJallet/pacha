use eframe::egui;
use eframe::epaint::text::Fonts;
use pacha_core::text::{exact, visible};

use super::letters::{is_noto, on_a_screen, with_japanese};

const WINDOW: i32 = 2;
const WIDER: f32 = 1.5;
const MORE_INK: f32 = 1.4;
const HALF_A_PIXEL: f32 = 0.5;
const ONE_PIXEL: f32 = 1.0;
const DENSITIES: [f32; 2] = [1.0, 2.0];
const PAIRS: [&str; 11] = [
    "||", "..", "::", "!!", "??", ">>", "<<", "--", "&&", "fi", "fl",
];
const SPACINGS: [f32; 10] = [0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.2, 1.4, 1.6];
const BAR: &str = "|";
const NOT_AN_ACCENTED_LETTER: &str = "×÷ÆæÐðØøÞþßĐđĦħıĲĳĸŁłŉŊŋŒœŦŧſ";

#[derive(Clone)]
struct Drawn {
    text: String,
    advance: f32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    ink: Vec<f32>,
    total: f32,
}

impl Drawn {
    fn has_ink(&self) -> bool {
        !self.ink.is_empty()
    }

    fn is_clearly_wider_than(&self, other: &Drawn) -> bool {
        self.advance > other.advance + WIDER
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        let (x, y) = (x - self.left, y - self.top);
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        if inside {
            self.ink[(y * self.width + x) as usize]
        } else {
            0.0
        }
    }

    fn beside(&self, other: &Drawn, step: i32) -> Drawn {
        let left = self.left.min(other.left + step);
        let top = self.top.min(other.top);
        let right = (self.left + self.width).max(other.left + step + other.width);
        let bottom = (self.top + self.height).max(other.top + other.height);
        let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        let ink = places.map(|(x, y)| self.at(x, y).max(other.at(x - step, y)));
        let ink = Vec::from_iter(ink);
        Drawn {
            text: format!("{}{}", self.text, other.text),
            advance: self.advance + other.advance,
            left,
            top,
            width: right - left,
            height: bottom - top,
            total: ink.iter().sum(),
            ink,
        }
    }

    fn centred_on(&self, other: &Drawn) -> Drawn {
        Drawn {
            left: other.left + (other.width - self.width) / 2,
            ..self.clone()
        }
    }

    fn widened_to(&self, other: &Drawn) -> Drawn {
        let part = self.width as f32 / other.width as f32;
        let columns = (0..other.width).map(|x| (x as f32 * part, (x + 1) as f32 * part));
        let columns = Vec::from_iter(columns);
        let ink = (self.top..self.top + self.height).flat_map(|y| {
            columns.iter().map(move |(from, to)| {
                let pixels = from.floor() as i32..to.ceil() as i32;
                let shared = |x: i32| (to.min((x + 1) as f32) - from.max(x as f32)).max(0.0);
                let ink = pixels.map(|x| shared(x) * self.at(self.left + x, y));
                ink.sum::<f32>() / part
            })
        });
        let ink = Vec::from_iter(ink);
        Drawn {
            left: other.left,
            width: other.width,
            total: ink.iter().sum(),
            ink,
            ..self.clone()
        }
    }

    fn rows(&self, from: i32, to: i32) -> Drawn {
        let row = |y: i32| ((y - self.top) * self.width) as usize;
        let ink = self.ink[row(from)..row(to)].to_vec();
        Drawn {
            top: from,
            height: to - from,
            total: ink.iter().sum(),
            ink,
            ..self.clone()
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
        let mut fonts = Fonts::new(egui::Visuals::light().text_options, self.fonts.clone());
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
        assert!(fonts.font_atlas_fill_ratio() < 1.0, "the page is full");
        let page = fonts.image();
        let drawn = glyphs.into_iter().map(|glyph| {
            let ([left, top], [right, bottom]) = (glyph.uv_rect.min, glyph.uv_rect.max);
            let row = |y: u16| usize::from(y) * page.size[0];
            let ink = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
            let ink = ink.map(|(x, y)| page.pixels[row(y) + usize::from(x)].a());
            let ink = Vec::from_iter(ink.map(|alpha| f32::from(alpha) / 255.0));
            let place = (glyph.pos + glyph.uv_rect.offset) * self.density;
            Drawn {
                text: glyph.chr.to_string(),
                advance: glyph.advance_width,
                left: place.x.round() as i32,
                top: place.y.round() as i32,
                width: i32::from(right - left),
                height: i32::from(bottom - top),
                total: ink.iter().sum(),
                ink,
            }
        });
        drawn.filter(Drawn::has_ink).collect()
    }

    fn pairs(&self) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        for pair in PAIRS {
            let letters = Vec::from_iter(pair.chars());
            let [one, other] = &self.draw(&letters)[..] else {
                continue;
            };
            let steps = SPACINGS.map(|part| (one.advance * self.density * part).round() as i32);
            drawn.extend(steps.map(|step| one.beside(other, step)));
        }
        drawn
    }

    fn difference_of_a_bar(&self, one: &Drawn, bar: &Drawn, limit: f32) -> f32 {
        let from = one.top.max(bar.top);
        let to = (one.top + one.height).min(bar.top + bar.height);
        if 2 * (to - from) < bar.height {
            return f32::INFINITY;
        }
        self.difference(&one.rows(from, to), &bar.rows(from, to), limit)
    }

    fn difference_of_a_wide_one(&self, one: &Drawn, other: &Drawn, limit: f32) -> f32 {
        let taller = (one.height - other.height).abs();
        let is_too_tall = taller > 2 * WINDOW * self.density as i32;
        if is_too_tall || !one.is_clearly_wider_than(other) || other.width >= one.width {
            return f32::INFINITY;
        }
        let as_heavy = |ink: f32| ink.max(one.total) <= MORE_INK * ink.min(one.total);
        let mut closest = f32::INFINITY;
        if as_heavy(other.total) {
            closest = self.difference_within(1, one, &other.centred_on(one), limit);
        }
        let ink = other.total * one.width as f32 / other.width as f32;
        if other.text.chars().count() == 1 && as_heavy(ink) {
            closest = closest.min(self.difference_within(1, one, &other.widened_to(one), limit));
        }
        closest
    }

    fn difference(&self, one: &Drawn, other: &Drawn, limit: f32) -> f32 {
        if one.is_clearly_wider_than(other) {
            return f32::INFINITY;
        }
        self.difference_within(2, one, other, limit)
    }

    fn difference_within(&self, across: i32, one: &Drawn, other: &Drawn, limit: f32) -> f32 {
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
        if sizes > 2 * side {
            return f32::INFINITY;
        }
        let moves = (-density..=density).flat_map(|down| {
            (-across * density..=across * density).map(move |right| (right, down))
        });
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

fn is_kanji_or_hangul(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{20000}'..)
}

fn is_a_mark_that_needs_a_letter(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

fn beyond_ascii() -> impl Iterator<Item = char> {
    ('\u{a1}'..=char::MAX).filter(|c| !is_a_mark_that_needs_a_letter(*c) && !is_kanji_or_hangul(*c))
}

fn stays(show: fn(&str) -> String, c: char) -> bool {
    let text = format!("a{c}b");
    show(&text) == text
}

fn default_fonts_and_the_measured_japanese_one() -> Vec<egui::FontDefinitions> {
    let mut sets = vec![egui::FontDefinitions::default()];
    if let Some((ctx, _)) = with_japanese().filter(|(_, path)| is_noto(path)) {
        sets.push(on_a_screen(&ctx, |ctx| {
            ctx.fonts(|fonts| fonts.definitions().clone())
        }));
    }
    sets
}

struct Others<'a> {
    letters: &'a [char],
    pairs: bool,
}

fn alone(letters: &[char]) -> Others<'_> {
    Others {
        letters,
        pairs: false,
    }
}

fn assert_apart(
    families: &[egui::FontFamily],
    letters: &[char],
    others: &Others<'_>,
    limit: impl Fn(&Page<'_>) -> f32,
) {
    let mut close = Vec::new();
    for fonts in &default_fonts_and_the_measured_japanese_one() {
        for family in families {
            for density in DENSITIES {
                let page = Page {
                    fonts,
                    family: family.clone(),
                    density,
                };
                let limit = limit(&page);
                let mut others_drawn = page.draw(others.letters);
                if others.pairs {
                    others_drawn.extend(page.pairs());
                }
                let near = |drawn: &Drawn, other: &Drawn| {
                    let is_a_bar = others.pairs && other.text == BAR;
                    page.difference(drawn, other, limit) < limit
                        || (others.pairs
                            && page.difference_of_a_wide_one(drawn, other, limit) < limit)
                        || (is_a_bar && page.difference_of_a_bar(drawn, other, limit) < limit)
                };
                close.extend(page.draw(letters).into_iter().filter_map(|drawn| {
                    let other = others_drawn.iter().find(|other| near(&drawn, other))?;
                    let place = format!("{family:?} at {density}");
                    let letter = drawn.text.escape_unicode();
                    Some(format!("{place}: {letter} {}", other.text))
                }));
            }
        }
    }
    assert!(close.is_empty(), "{close:#?}");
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
const BUTTONS: [egui::FontFamily; 1] = [egui::FontFamily::Proportional];
const BOTH: [egui::FontFamily; 2] = [egui::FontFamily::Monospace, egui::FontFamily::Proportional];

#[test]
fn no_sign_that_stays_in_a_text_to_run_is_near_an_ascii_sign_or_two_of_them() {
    let ascii = Vec::from_iter('!'..='~');
    let signs = Vec::from_iter(beyond_ascii().filter(|c| is_sign(*c) && stays(exact, *c)));
    assert!(signs.contains(&'«') && signs.contains(&'「') && signs.contains(&'🚀'));
    let others = Others {
        letters: &ascii,
        pairs: true,
    };
    assert_apart(&BOTH, &signs, &others, between_the_closest_ascii_signs);
}

#[test]
fn no_sign_of_a_text_to_read_is_drawn_like_an_ascii_one_on_the_card() {
    let ascii = Vec::from_iter('!'..='~');
    let signs = Vec::from_iter(beyond_ascii().filter(|c| is_sign(*c) && stays(visible, *c)));
    assert_apart(&CARD, &signs, &alone(&ascii), |_| HALF_A_PIXEL);
}

fn letters(show: fn(&str) -> String, latin: bool) -> Vec<char> {
    let letters = beyond_ascii().filter(|c| !is_sign(*c) && is_latin(*c) == latin);
    letters.filter(|c| stays(show, *c)).collect()
}

fn latin() -> Vec<char> {
    let accented = ('À'..='ž').filter(|c| !NOT_AN_ACCENTED_LETTER.contains(*c));
    let ascii = ('0'..='z').filter(char::is_ascii_alphanumeric);
    ascii.chain(accented).collect()
}

fn latin_without_accents() -> Vec<char> {
    let mut letters = latin();
    letters.retain(char::is_ascii);
    letters
}

#[test]
fn no_letter_beside_a_latin_one_is_drawn_like_a_latin_one_in_a_text_to_run() {
    let letters = letters(exact, false);
    assert_apart(&BOTH, &letters, &alone(&latin()), |_| ONE_PIXEL);
    let ascii = latin_without_accents();
    let limit = between_the_closest_ascii_signs;
    assert_apart(&BOTH, &letters, &alone(&ascii), limit);
}

#[test]
fn no_letter_beside_a_latin_one_is_drawn_like_a_latin_one_on_the_card() {
    let letters = letters(visible, false);
    assert_apart(&CARD, &letters, &alone(&latin()), |_| ONE_PIXEL);
}

#[test]
fn no_latin_letter_of_a_text_to_run_is_drawn_like_an_ascii_one_on_the_card() {
    let ascii = latin_without_accents();
    let letters = letters(exact, true);
    assert_apart(&CARD, &letters, &alone(&ascii), |_| ONE_PIXEL);
}

#[test]
fn no_latin_letter_of_a_text_to_run_is_the_same_drawing_as_an_ascii_one_in_a_button() {
    let ascii = latin_without_accents();
    let letters = letters(exact, true);
    assert_apart(&BUTTONS, &letters, &alone(&ascii), |_| HALF_A_PIXEL);
}
