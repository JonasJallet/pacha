use std::collections::{HashMap, HashSet};

use eframe::egui;
use pacha_core::text::{is_symbol, written_out};

use super::bubble::CARD_EDGE_ROOM;

const EMOJI_MARK: char = '\u{fe0f}';
const LETTER: char = 'a';
const WIDE_LETTER: char = '漢';
const BLANKS: [char; 3] = ['\u{a0}', '\u{202f}', '\u{3000}'];
const DRAWN_APART: [char; 4] = ['ʼ', 'ˉ', 'ℓ', 'ℵ'];
const SECOND_NUMBERS: [char; 4] = ['\u{340}', '\u{341}', '\u{343}', '\u{344}'];
const NEVER_DRAWN: char = '\u{1ab0}';
const MOST_MARKS: usize = 4;
const MOST_GROUPS: usize = 2_000;
const ORDINARY: &str = "n";
const CUT: char = '…';
const CODE: &str = "‹U+";
const CODE_END: char = '›';

type Ink = ([u16; 2], [u16; 2], f32);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Drawn,
    Missing,
    Mark,
}

fn code_length(text: &str) -> usize {
    let digits = text.strip_prefix(CODE).and_then(|after| {
        let (digits, _) = after.split_once(CODE_END)?;
        let is_code = (4..=6).contains(&digits.len());
        (is_code && digits.bytes().all(|digit| digit.is_ascii_hexdigit())).then_some(digits)
    });
    digits.map_or(0, |digits| CODE.len() + digits.len() + CODE_END.len_utf8())
}

pub(super) struct Letters<'a> {
    ctx: &'a egui::Context,
    font: egui::FontId,
    kinds: HashMap<char, Kind>,
    groups: HashMap<String, bool>,
}

impl Letters<'_> {
    pub(super) fn new(ctx: &egui::Context, font: egui::FontId) -> Letters<'_> {
        Letters {
            ctx,
            font,
            kinds: HashMap::new(),
            groups: HashMap::new(),
        }
    }

    fn inked(&self, text: String) -> Vec<(char, Ink)> {
        let galley = self
            .ctx
            .fonts_mut(|fonts| fonts.layout_no_wrap(text, self.font.clone(), egui::Color32::BLACK));
        let glyphs = galley.rows.iter().flat_map(|row| &row.glyphs);
        glyphs
            .filter(|glyph| {
                let middle = glyph.pos.y + glyph.uv_rect.offset.y + glyph.uv_rect.size.y / 2.0;
                let painted = glyph.uv_rect.min != glyph.uv_rect.max;
                glyph.advance_width > 0.0 || (painted && middle > -CARD_EDGE_ROOM)
            })
            .map(|glyph| {
                let place = (glyph.uv_rect.min, glyph.uv_rect.max, glyph.advance_width);
                (glyph.chr, place)
            })
            .collect()
    }

    fn learn(&mut self, text: &str) {
        let unknown = |c: &char| !c.is_ascii() && !self.kinds.contains_key(c);
        let new: HashSet<char> = text.chars().filter(unknown).collect();
        let apart = new.iter().flat_map(|c| [LETTER, *c]).collect();
        let first_of_a_group: HashSet<char> =
            self.inked(apart).into_iter().map(|(c, _)| c).collect();
        for c in new {
            let has = self.ctx.fonts_mut(|fonts| fonts.has_glyph(&self.font, c));
            let kind = match (first_of_a_group.contains(&c), has) {
                (false, _) => Kind::Mark,
                (true, true) => Kind::Drawn,
                (true, false) => Kind::Missing,
            };
            self.kinds.insert(c, kind);
        }
    }

    fn leaves_a_trace(&mut self, group: &str, mark: char) -> bool {
        let whole = format!("{group}{mark}");
        if let Some(known) = self.groups.get(&whole) {
            return *known;
        }
        if self.groups.len() >= MOST_GROUPS {
            return false;
        }
        let trace = [LETTER, WIDE_LETTER].into_iter().all(|before| {
            let ink = |text: &str| self.inked(format!("{before}{text}"));
            let drawn = ink(&whole);
            drawn != ink(group)
                && drawn != ink(&format!("{group}{NEVER_DRAWN}"))
                && group.char_indices().skip(1).all(|(at, _)| {
                    let mut without = whole.clone();
                    without.remove(at);
                    drawn != ink(&without)
                })
        });
        self.groups.insert(whole, trace);
        trace
    }

    fn stays(&mut self, group: &str, mark: char) -> bool {
        if mark == EMOJI_MARK {
            return group.chars().next_back().is_some_and(is_symbol);
        }
        group.starts_with(char::is_alphabetic)
            && !group.starts_with(DRAWN_APART)
            && !SECOND_NUMBERS.contains(&mark)
            && !group.contains(mark)
            && group.chars().count() <= MOST_MARKS
            && self.leaves_a_trace(group, mark)
    }

    fn write(&mut self, line: &str, out: &mut String) {
        let end = line.trim_end().len();
        let mut group = String::new();
        for (at, c) in line.char_indices() {
            let stays = match self.kinds.get(&c) {
                Some(Kind::Missing) => false,
                Some(Kind::Mark) => self.stays(&group, c),
                Some(Kind::Drawn) | None => {
                    group.clear();
                    at < end || !BLANKS.contains(&c)
                }
            };
            if stays {
                group.push(c);
                out.push(c);
            } else {
                group.clear();
                out.push_str(&written_out(c));
            }
        }
    }

    pub(super) fn written(&mut self, text: &str) -> String {
        self.learn(text);
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            self.write(line, &mut out);
        }
        out
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        let font = egui::FontId::new(size, self.font.family.clone());
        let color = egui::Color32::BLACK;
        let galley = self
            .ctx
            .fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, color));
        galley.rows.iter().map(|row| row.size.x).sum()
    }

    fn room(&self, letters: usize, size: f32) -> f32 {
        self.width(&ORDINARY.repeat(letters), size)
    }

    fn places_to_cut(&self, text: &str) -> Vec<usize> {
        let mut free_from = 0;
        let mut places = Vec::new();
        for (at, c) in text.char_indices() {
            if at < free_from {
                continue;
            }
            if self.kinds.get(&c) != Some(&Kind::Mark) {
                places.push(at);
            }
            free_from = at + code_length(text.get(at..).unwrap_or_default());
        }
        places.push(text.len());
        places
    }

    pub(super) fn start_of(&self, text: &str, size: f32, letters: usize) -> Option<String> {
        let room = self.room(letters, size);
        if self.width(text, size) <= room {
            return None;
        }
        let places = self.places_to_cut(text);
        let cut = |at: usize| {
            let start = text.get(..at).unwrap_or_default().trim_end();
            format!("{start}{CUT}")
        };
        let fits = places.partition_point(|at| self.width(&cut(*at), size) <= room);
        let last = places.get(fits.saturating_sub(1))?;
        Some(cut(*last))
    }

    pub(super) fn ends_of(
        &self,
        text: &str,
        size: f32,
        letters: (usize, usize),
        already_cut: bool,
    ) -> Option<String> {
        let (first, last) = letters;
        let room = self.room(first + 1 + last, size);
        if self.width(text, size) <= room {
            return None;
        }
        let places = self.places_to_cut(text);
        let start = |at: usize| text.get(..at).unwrap_or_default();
        let end = |at: usize| text.get(at..).unwrap_or_default();
        let part = (room - self.width(&CUT.to_string(), size)) / (first + last) as f32;
        let (left, right) = (part * first as f32, part * last as f32);
        let kept = places.partition_point(|at| self.width(start(*at), size) <= left);
        let skipped = places.partition_point(|at| self.width(end(*at), size) > right);
        let start = start(*places.get(kept.saturating_sub(1))?);
        let end = end(*places.get(skipped)?);
        let (start, end) = if already_cut {
            (
                start.split_once(CUT).map_or(start, |(start, _)| start),
                end.split_once(CUT).map_or(end, |(_, end)| end),
            )
        } else {
            (start, end)
        };
        Some(format!("{start}{CUT}{end}"))
    }
}
