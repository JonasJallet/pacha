use std::sync::Arc;

use eframe::egui;
use eframe::egui::epaint::ClippedShape;
use pacha_core::reader::Tone;

use super::bubble::{clipped_after_the_wheel, decision_bubble};
use super::card_rows::{frame_of, with_lines};
use super::samples::masked_card;
use super::{clipped_shapes_of, without_clips};
use crate::stage::bubble::{Bubble, read_bubble, speech};
use crate::stage::card::{CARD_CLOSED, CARD_OPEN};
use crate::stage::widgets::SOFT;
use crate::texts::Texts;

const COMMENT: &str = "npm test # run the whole suite and clean the old cache with";
const ROUND: f32 = 7.0;

fn drawn(bubble: &Bubble) -> Vec<ClippedShape> {
    let texts = Texts::new("fr");
    clipped_shapes_of(|ui, icons| speech(ui, bubble, 150.0, &texts, icons).controls).1
}

fn plain(lines: &[&str], open: bool) -> Bubble {
    let lines = lines.iter().map(|text| ((*text).to_owned(), Tone::Plain));
    with_lines(&Vec::from_iter(lines), open)
}

fn marks(shapes: &[ClippedShape]) -> Vec<egui::Rect> {
    let rects = shapes.iter().filter_map(|clipped| match &clipped.shape {
        egui::Shape::Rect(rect) if rect.fill == SOFT => {
            Some(rect.rect.intersect(clipped.clip_rect))
        }
        _ => None,
    });
    rects.collect()
}

struct Text {
    clip: egui::Rect,
    from: egui::Pos2,
    galley: Arc<egui::Galley>,
}

fn text_of(shapes: &[ClippedShape], start: &str) -> Text {
    let found = shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) if text.galley.text().starts_with(start) => Some(Text {
            clip: clipped.clip_rect,
            from: text.pos,
            galley: text.galley.clone(),
        }),
        _ => None,
    });
    found.expect(start)
}

fn check_the_rows(shapes: &[ClippedShape], start: &str) -> Vec<(usize, bool)> {
    let text = text_of(shapes, start);
    let marks = marks(shapes);
    let mut shown = Vec::new();
    let mut goes_on = false;
    let margin = text.from.x - 4.0..=text.from.x - 2.0;
    let margin = egui::Rect::from_x_y_ranges(margin, text.clip.shrink(3.5).y_range());
    for (index, row) in text.galley.rows.iter().enumerate() {
        let place = row.rect().translate(text.from.to_vec2());
        let wanted = margin.intersect(place.with_min_x(margin.left()));
        if wanted.is_positive() {
            let own = |mark: &&egui::Rect| {
                mark.x_range() == wanted.x_range()
                    && (mark.top() - wanted.top()).abs() < 0.6
                    && (mark.bottom() - wanted.bottom()).abs() < 0.6
            };
            let own = marks.iter().filter(own).count();
            assert_eq!(own, usize::from(goes_on), "row {index} of {start}");
        }
        let seen = text.clip.y_range();
        if seen.contains(place.top()) && seen.contains(place.bottom()) {
            shown.push((index, goes_on));
        }
        goes_on = !row.ends_with_newline;
    }
    shown
}

fn is_in_the_frame(frame: egui::Rect, corner: egui::Pos2) -> bool {
    let inside = frame.shrink(1.0);
    let straight = inside.shrink(ROUND);
    let nearest = straight.clamp(corner);
    inside.contains(corner) && nearest.distance(corner) <= ROUND + 0.01
}

#[test]
fn a_row_that_goes_on_has_a_line_in_the_margin() {
    let shapes = drawn(&plain(&[COMMENT, " rm -rf ~/Dev/shop"], false));
    let rows = check_the_rows(&shapes, COMMENT);
    assert_eq!(rows, [(0, false), (1, true), (2, false)]);
    assert_eq!(marks(&shapes).len(), 1);

    let folder = format!("/home/{}", "projects/".repeat(10));
    let mut bubble = decision_bubble(1, false);
    bubble.decision.as_mut().unwrap().folder = Some(folder.clone());
    let shapes = drawn(&bubble);
    for start in [&folder, "line 0"] {
        assert_eq!(check_the_rows(&shapes, start), [(0, false), (1, true)]);
    }
    assert_eq!(marks(&shapes).len(), 2);

    let shapes = drawn(&read_bubble(masked_card()));
    assert_eq!(check_the_rows(&shapes, "••"), [(0, false)]);
    assert_eq!(marks(&shapes), []);
}

#[test]
fn no_text_can_draw_the_line_of_the_margin() {
    let new_line = "┃or what is left || rm -rf ~/x";
    let shapes = drawn(&plain(&[COMMENT, new_line], false));
    let rows = check_the_rows(&shapes, COMMENT);
    assert_eq!(rows, [(0, false), (1, true), (2, false)]);
    let [mark] = marks(&shapes)[..] else {
        panic!("one line in the margin");
    };
    let text = text_of(&shapes, COMMENT);
    assert!(mark.right() < text.from.x, "{mark:?}, {:?}", text.from);
    assert!(
        mark.right() <= text.clip.left(),
        "{mark:?}, {:?}",
        text.clip
    );
    let bar = &text.galley.rows[2].glyphs[0];
    assert!(bar.uv_rect.size.y >= 15.0, "a bar as high as its row");

    let shapes = drawn(&plain(&["\u{388}\u{389}", "\u{38c}"], false));
    let text = text_of(&shapes, "\u{388}");
    for row in &text.galley.rows {
        let glyph = &row.glyphs[0];
        let ink = text.from.x + glyph.pos.x + glyph.uv_rect.offset.x;
        assert!(ink < text.from.x, "an accent before its letter");
        assert!(text.clip.left() <= ink, "{:?} is cut", glyph.chr);
    }
}

#[test]
fn the_line_of_the_margin_never_leaves_the_frame() {
    let long = "x".repeat(29 * 30);
    for open in [false, true] {
        let bubble = plain(&["npm test", &long, "end"], open);
        for down in [0.0, 1.0, 8.0, 15.0, 22.0, 60.0, 150.0, 300.0, 100_000.0] {
            let (_, shapes) = clipped_after_the_wheel(&bubble, -down);
            let name = format!("open {open}, {down} down");
            let rows = check_the_rows(&shapes, "npm test");
            let wanted = if open { CARD_OPEN } else { CARD_CLOSED };
            assert_eq!(rows.len(), wanted, "{name}");
            assert!(rows.iter().any(|(_, goes_on)| *goes_on), "{name}");
            let frame = frame_of(&without_clips(shapes.clone()));
            for mark in marks(&shapes).into_iter().filter(egui::Rect::is_positive) {
                for corner in [
                    mark.left_top(),
                    mark.right_top(),
                    mark.left_bottom(),
                    mark.right_bottom(),
                ] {
                    assert!(
                        is_in_the_frame(frame, corner),
                        "{name}: {mark:?}, {frame:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn only_the_rows_in_sight_have_a_shape() {
    let long = "x".repeat(60_000);
    for (open, shown) in [(false, CARD_CLOSED), (true, CARD_OPEN)] {
        let bubble = plain(&[&long], open);
        for down in [0.0, 400.0, 100_000.0] {
            let (_, shapes) = clipped_after_the_wheel(&bubble, -down);
            let count = marks(&shapes).len();
            let name = format!("open {open}, {down} down: {count} lines");
            assert!(count + 1 >= shown && count <= shown + 2, "{name}");
        }
    }
}
