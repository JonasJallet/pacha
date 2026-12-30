use eframe::egui;
use eframe::egui::epaint::ClippedShape;
use pacha_core::reader::{RequestKind, Tone};

use super::bubble::{clipped_after_the_wheel, decision_bubble, line};
use super::card_rows::{fades, signs_of_more};
use super::samples::label;
use super::{PAPER, SOFT};
use super::{clipped_shapes_of, without_clips};
use crate::stage::bubble::{Bubble, speech};
use crate::stage::card::{CARD_CLOSED, CARD_OPEN, ROW};
use crate::texts::Texts;

pub(super) const ACCENTS: &str = "\u{c9}\u{300} g\u{323}";

type Row = (egui::Rect, Vec<egui::Rect>);

fn rows_of(text: &egui::epaint::TextShape) -> Vec<Row> {
    let row = |row: &egui::epaint::text::PlacedRow| {
        let from = text.pos + row.pos.to_vec2();
        let painted = row.glyphs.iter().map(|glyph| {
            let start = from + glyph.pos.to_vec2() + glyph.uv_rect.offset;
            egui::Rect::from_min_size(start, glyph.uv_rect.size)
        });
        let painted = painted.filter(egui::Rect::is_positive);
        (row.rect().translate(text.pos.to_vec2()), painted.collect())
    };
    text.galley.rows.iter().map(row).collect()
}

fn with_accents(count: usize, open: bool) -> Bubble {
    let mut bubble = decision_bubble(0, open);
    let text = |index: usize| line(&format!("{index:02} {ACCENTS}"), Tone::Plain);
    bubble.decision.as_mut().unwrap().lines = (0..count).map(text).collect();
    bubble
}

fn whole_rows(shapes: &[ClippedShape]) -> (egui::Rect, Vec<(usize, Row)>) {
    let card = shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) if text.galley.text().starts_with("00 ") => {
            let rows = rows_of(text).into_iter().enumerate();
            Some((clipped.clip_rect, Vec::from_iter(rows)))
        }
        _ => None,
    });
    let (clip, mut rows) = card.expect("the text of the card");
    let seen = clip.y_range().expand(0.01);
    rows.retain(|(_, (row, _))| seen.contains(row.top()) && seen.contains(row.bottom()));
    (clip, rows)
}

#[test]
fn a_card_shows_whole_rows_with_all_their_accents() {
    for (count, open, wanted) in [
        (1, false, 1),
        (CARD_CLOSED, false, CARD_CLOSED),
        (12, false, CARD_CLOSED),
        (12, true, CARD_OPEN),
    ] {
        for down in [0.0, 1.0, 15.0, 20.0, 50.0, 100.0, 100_000.0] {
            let bubble = with_accents(count, open);
            let (_, shapes) = clipped_after_the_wheel(&bubble, -down);
            let (clip, rows) = whole_rows(&shapes);
            let name = format!("{count} rows, open {open}, {down} down");
            let first = (down / ROW).round() as usize;
            let first = first.min(count - wanted);
            let shown = Vec::from_iter(rows.iter().map(|(index, _)| *index));
            assert_eq!(shown, Vec::from_iter(first..first + wanted), "{name}");
            for (_, (row, painted)) in rows {
                assert_eq!(painted.len(), 6, "{name}");
                for glyph in painted {
                    assert!(
                        clip.contains_rect(glyph),
                        "{name}: {glyph:?} of the row {row:?} in {clip:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn nothing_covers_the_last_row_once_it_is_in_its_place() {
    for (open, shown) in [(false, CARD_CLOSED), (true, CARD_OPEN)] {
        let end = ROW * (12 - shown) as f32;
        for (before, goes_on) in [
            (0.0, false),
            (3.0, false),
            (7.0, false),
            (8.0, false),
            (10.0, true),
            (18.0, true),
        ] {
            let name = format!("open {open}, {before} before the end");
            let (scroll, shapes) = clipped_after_the_wheel(&with_accents(12, open), before - end);
            let offset = scroll.unwrap().offset;
            assert!((offset - (end - before)).abs() < 0.1, "{name}: {offset}");
            let (_, rows) = whole_rows(&shapes);
            let last = rows.last().map(|(index, _)| *index);
            assert_eq!(last == Some(11), !goes_on, "{name}: {last:?}");
            let shapes = without_clips(shapes);
            let told = (fades(&shapes), signs_of_more(&shapes));
            assert_eq!(told, (goes_on, usize::from(goes_on)), "{name}");
        }
    }
}

#[test]
fn the_room_for_the_accents_moves_nothing_around_them() {
    let mut bubble = with_accents(12, true);
    let long = line(&"x".repeat(200), Tone::Plain);
    let lines = &mut bubble.decision.as_mut().unwrap().lines;
    lines.insert(0, long.clone());
    lines.push(long);
    for down in [0.0, 100_000.0] {
        let (scroll, shapes) = clipped_after_the_wheel(&bubble, -down);
        let frame = scroll.unwrap().area;
        let rows = frame.shrink2(egui::vec2(0.0, 7.0));
        assert_eq!(rows.height(), ROW * CARD_OPEN as f32);
        let rects = shapes.iter().filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        });
        let (mut lines, mut bars) = (0, 0);
        for (rect, fill) in rects {
            if fill == SOFT {
                lines += 1;
                assert_eq!(
                    rect.min,
                    rect.min.round(),
                    "a line at the left, {down} down"
                );
            } else if rect.left() > frame.right() - 12.0 && rect.right() < frame.right() {
                bars += 1;
                assert!(
                    rows.expand(0.01).contains_rect(rect),
                    "{rect:?}, {down} down"
                );
            }
        }
        assert!(lines > 0 && bars > 0, "{lines} lines and {bars} bars");
    }
}

#[test]
fn no_accent_is_cut_or_covered_around_a_card() {
    let texts = Texts::new("fr");
    for kind in [
        RequestKind::Command,
        RequestKind::Other,
        RequestKind::Question,
    ] {
        let mut bubble = with_accents(1, false);
        bubble.lines = vec![ACCENTS.into()];
        let decision = bubble.decision.as_mut().unwrap();
        decision.kind = kind;
        (decision.tool, decision.name) = (ACCENTS.into(), ACCENTS.into());
        decision.folder = Some(ACCENTS.into());
        decision.choices = vec![label(ACCENTS), label(ACCENTS)];
        let (_, shapes, _) =
            clipped_shapes_of(|ui, icons| speech(ui, &bubble, None, 150.0, &texts, icons).controls);
        let filled = |shape: &egui::Shape| match shape {
            egui::Shape::Rect(rect) if rect.fill.is_opaque() => Some((rect.rect, rect.fill)),
            _ => None,
        };
        let mut balloons = shapes.iter().filter_map(|clipped| filled(&clipped.shape));
        let (balloon, _) = balloons.find(|(_, fill)| *fill == PAPER).unwrap();
        let mut read = 0;
        for (index, clipped) in shapes.iter().enumerate() {
            let egui::Shape::Text(text) = &clipped.shape else {
                continue;
            };
            read += text.galley.text().matches(ACCENTS).count();
            let inside = clipped.clip_rect.intersect(balloon);
            let after = shapes.iter().skip(index);
            let covers = Vec::from_iter(after.filter_map(|clipped| filled(&clipped.shape)));
            for glyph in rows_of(text).into_iter().flat_map(|(_, painted)| painted) {
                let name = format!("{kind:?}, {:?}, {glyph:?}", text.galley.text());
                assert!(inside.contains_rect(glyph), "{name} in {inside:?}");
                for (cover, _) in &covers {
                    assert!(!cover.intersects(glyph), "{name} under {cover:?}");
                }
            }
        }
        let wanted = if kind == RequestKind::Question { 6 } else { 5 };
        assert_eq!(read, wanted, "{kind:?}");
    }
}
