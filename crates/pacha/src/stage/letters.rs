use std::collections::{HashMap, HashSet};

use eframe::egui;
use pacha_core::text::{is_symbol, written_out};

const EMOJI_MARK: char = '\u{fe0f}';
const LETTER: char = 'a';
const NEVER_DRAWN: char = '\u{1ab0}';
const MOST_MARKS: usize = 4;
const MOST_GROUPS: usize = 2_000;

type Ink = ([u16; 2], [u16; 2], f32);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Drawn,
    Missing,
    Mark,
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
            .map(|glyph| {
                let place = (glyph.uv_rect.min, glyph.uv_rect.max, glyph.advance_width);
                (glyph.chr, place)
            })
            .filter(|(_, (min, max, advance))| min != max || *advance > 0.0)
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
        let drawn = self.inked(whole.clone());
        let trace = drawn != self.inked(group.to_owned())
            && drawn != self.inked(format!("{group}{NEVER_DRAWN}"));
        self.groups.insert(whole, trace);
        trace
    }

    fn stays(&mut self, group: &str, mark: char) -> bool {
        if mark == EMOJI_MARK {
            return group.chars().next_back().is_some_and(is_symbol);
        }
        (1..=MOST_MARKS).contains(&group.chars().count()) && self.leaves_a_trace(group, mark)
    }

    pub(super) fn written(&mut self, text: &str) -> String {
        self.learn(text);
        let mut out = String::with_capacity(text.len());
        let mut group = String::new();
        for c in text.chars() {
            let stays = match self.kinds.get(&c) {
                Some(Kind::Missing) => false,
                Some(Kind::Mark) => self.stays(&group, c),
                Some(Kind::Drawn) | None => {
                    group.clear();
                    true
                }
            };
            if stays {
                group.push(c);
                out.push(c);
            } else {
                group.clear();
                out.push_str(&written_out(c));
            }
            if c == '\n' {
                group.clear();
            }
        }
        out
    }
}
