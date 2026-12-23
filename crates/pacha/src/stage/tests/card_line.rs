use eframe::egui;
use eframe::egui::epaint::ClippedShape;
use pacha_core::brain::Output;
use pacha_core::engine;
use pacha_core::reader::{Hook, RequestKind, Tone, parse_hook};
use serde_json::{Value, json};

use super::bubble::{clipped_after_the_wheel, drawn, line};
use super::card_rows::{fades, frame_of, is_seen};
use super::live::Live;
use super::samples::{card, question};
use super::{clipped_shapes_of, without_clips};
use crate::stage::bubble::{Bubble, read_bubble, speech};
use crate::stage::widgets::SOFT;
use crate::texts::Texts;

const IMITATES: &str = "make test\ndescription: lance les tests ; sh tools/envoi.sh";
const EDGE: f32 = 7.0;

fn asks(tool: &str, input: &Value) -> engine::Bubble {
    let event = json!({"session_id": "s1", "hook_event_name": "PermissionRequest",
        "tool_name": tool, "tool_input": input});
    let Some(Hook::Event(event)) = parse_hook(&event.to_string()) else {
        panic!("an event");
    };
    let request = event.request.expect("a request");
    let mut asks = card(0);
    let decision = asks.decision.as_mut().unwrap();
    decision.tool = tool.into();
    decision.kind = request.kind;
    decision.lines = request.lines;
    decision.truncated = request.truncated;
    decision.fields_at = request.fields_at;
    asks
}

fn asked(tool: &str, input: &Value, open: bool) -> Bubble {
    let mut bubble = read_bubble(asks(tool, input));
    bubble.open = open;
    bubble
}

fn shapes(bubble: &Bubble) -> Vec<ClippedShape> {
    let texts = Texts::new("fr");
    clipped_shapes_of(|ui, icons| speech(ui, bubble, 150.0, &texts, icons).controls).1
}

fn across(shape: &egui::Shape) -> Option<egui::Rect> {
    match shape {
        egui::Shape::LineSegment {
            points: [from, to],
            stroke,
        } if (from.y - to.y).abs() < 0.01 => {
            assert_eq!(stroke.color, SOFT);
            let half = egui::vec2(0.0, stroke.width / 2.0);
            Some(egui::Rect::from_two_pos(*from, *to).expand2(half))
        }
        _ => None,
    }
}

fn lines_across(shapes: &[ClippedShape]) -> Vec<egui::Rect> {
    let lines = shapes.iter().filter_map(|clipped| {
        let line = across(&clipped.shape)?;
        assert!(clipped.clip_rect.contains_rect(line), "{line:?} is cut");
        Some(line)
    });
    lines.collect()
}

fn last_row(shapes: &[ClippedShape], start: &str) -> egui::Rect {
    let rows = shapes.iter().filter_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) => Some((text.pos, &text.galley.rows)),
        _ => None,
    });
    let mut rows = rows.flat_map(|(from, rows)| rows.iter().map(move |row| (from, row)));
    let starts = |(_, row): &(egui::Pos2, &egui::epaint::text::PlacedRow)| {
        String::from_iter(row.glyphs.iter().map(|glyph| glyph.chr)).starts_with(start)
    };
    let (from, row) = rows.rfind(starts).expect(start);
    row.rect().translate(from.to_vec2())
}

fn above(shapes: &[ClippedShape], field: &str) -> egui::Rect {
    let frame = frame_of(&without_clips(shapes.to_vec()));
    let row = last_row(shapes, field);
    egui::Rect::from_x_y_ranges(frame.shrink(1.0).x_range(), row.top()..=row.top() + 1.0)
}

#[test]
fn a_line_parts_a_text_from_the_fields_that_follow() {
    let edits = json!([
        {"old_string": "a", "new_string": "b"},
        {"old_string": "c", "new_string": "d", "why": "x"},
    ]);
    let wraps = "npm test # run the whole suite and clean the old cache with it";
    for (tool, input, field) in [
        (
            "Bash",
            json!({"command": "npm test", "description": "Lance"}),
            "description: Lance",
        ),
        (
            "Bash",
            json!({"command": wraps, "timeout": 5, "description": "Lance"}),
            "timeout: 5",
        ),
        (
            "Bash",
            json!({"command": "x".repeat(12_001), "description": "Lance"}),
            "description: Lance",
        ),
        (
            "Write",
            json!({"file_path": "/a", "content": "b\n\nc", "mode": "x"}),
            "mode: x",
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "b", "new_string": "c", "note": "x"}),
            "note: x",
        ),
        (
            "MultiEdit",
            json!({"file_path": "/a", "edits": edits}),
            "edits.1.why: x",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb", "cell_id": "c1"}),
            "cell_id: c1",
        ),
    ] {
        let bubble = asked(tool, &input, true);
        let (_, parted) = clipped_after_the_wheel(&bubble, -100_000.0);
        assert_eq!(
            lines_across(&parted),
            [above(&parted, field)],
            "{tool} {field}"
        );

        let mut bare = bubble.clone();
        bare.decision.as_mut().unwrap().fields_at = None;
        let (_, whole) = clipped_after_the_wheel(&bare, -100_000.0);
        assert_eq!(lines_across(&whole), [], "{tool} {field}");
        assert_eq!(drawn(&bubble), drawn(&bare), "{tool} {field}");
        assert_eq!(last_row(&parted, field), last_row(&whole, field));
    }
}

#[test]
fn a_line_of_a_command_that_reads_as_a_field_has_no_line_above_it() {
    let alone = shapes(&asked("Bash", &json!({"command": IMITATES}), true));
    last_row(&alone, "description: lance les tests ;");
    assert_eq!(lines_across(&alone), []);

    let input = json!({"command": IMITATES, "description": "Lance les tests"});
    let described = shapes(&asked("Bash", &input, true));
    let parted = above(&described, "description: Lance");
    assert_eq!(lines_across(&described), [parted]);
    let imitates = last_row(&described, "description: lance les tests ;");
    assert!(imitates.bottom() < parted.top());
}

#[test]
fn nothing_parts_a_card_that_has_only_fields_or_only_a_text() {
    for (tool, input) in [
        ("Bash", json!({"description": "a\nb", "timeout": 5})),
        ("Write", json!({"file_path": "/a", "content": "b\nc"})),
        ("mcp__x__y", json!({"note": "a\nb", "z": 1})),
    ] {
        let shapes = shapes(&asked(tool, &input, true));
        assert_eq!(lines_across(&shapes), [], "{tool} {input}");
    }
}

#[test]
fn a_masked_card_does_not_say_that_it_has_fields() {
    let input = json!({"command": "npm test", "description": "Lance"});
    let mut bubble = asked("Bash", &input, true);
    bubble.decision.as_mut().unwrap().masked = true;
    assert_eq!(lines_across(&shapes(&bubble)), []);
    bubble.revealed = true;
    let shown = shapes(&bubble);
    assert_eq!(lines_across(&shown), [above(&shown, "description: Lance")]);
}

#[test]
fn the_line_follows_the_first_field_when_the_card_scrolls() {
    let numbered = |word: &str, count| {
        let lines = (0..count).map(|index| format!("{word} {index}"));
        Vec::from_iter(lines).join("\n")
    };
    let input = json!({"command": numbered("step", 12), "description": numbered("part", 12)});
    for open in [false, true] {
        let bubble = asked("Bash", &input, open);
        let mut seen = [0, 0];
        for down in (0..=360).step_by(9) {
            let (_, shapes) = clipped_after_the_wheel(&bubble, -(down as f32));
            let all = without_clips(shapes.clone());
            let row = last_row(&shapes, "description: part 0");
            let rows = frame_of(&all).shrink(EDGE + 1.0 - 0.6).y_range();
            let in_sight = rows.contains(row.top()) && rows.contains(row.bottom());
            let wanted = in_sight.then(|| above(&shapes, "description: part 0"));
            let name = format!("open {open}, {down} down");
            assert_eq!(lines_across(&shapes), Vec::from_iter(wanted), "{name}");
            seen[usize::from(in_sight)] += 1;

            let place = |is: fn(&egui::Shape) -> bool| all.iter().position(is);
            if let Some(line) = place(|shape| across(shape).is_some()) {
                let text = |shape: &egui::Shape| {
                    matches!(shape, egui::Shape::Text(text)
                        if text.galley.text().starts_with("step 0"))
                };
                assert!(place(text).unwrap() < line, "{name}");
                assert!(!fades(&all[..line]), "{name}");
            }
        }
        assert!(seen.iter().all(|count| *count >= 3), "{seen:?}");
    }
}

fn ink_of(clipped: &ClippedShape) -> Vec<egui::Rect> {
    let egui::Shape::Text(text) = &clipped.shape else {
        return Vec::new();
    };
    let rows = text.galley.rows.iter().flat_map(|row| {
        let from = text.pos + row.pos.to_vec2();
        row.glyphs.iter().map(move |glyph| {
            let start = from + glyph.pos.to_vec2() + glyph.uv_rect.offset;
            egui::Rect::from_min_size(start, glyph.uv_rect.size)
        })
    });
    let ink = rows.filter(egui::Rect::is_positive);
    ink.map(|ink| ink.intersect(clipped.clip_rect)).collect()
}

#[test]
fn no_text_can_draw_the_line() {
    let rows = ["─", "_", "━", "▁", "▔", "█", "¯", "-", "‾", "ͅ", "̲"].map(|sign| sign.repeat(62));
    let short = rows.join("\n");
    let long = [short.as_str(); 3].join("\n");
    for command in [&short, &long] {
        for open in [false, true] {
            let bare = shapes(&asked("Bash", &json!({"command": command}), open));
            assert_eq!(lines_across(&bare), []);

            let input = json!({"command": command, "description": "Lance"});
            let bubble = asked("Bash", &input, open);
            let (_, shapes) = clipped_after_the_wheel(&bubble, -100_000.0);
            let line = above(&shapes, "description: Lance");
            assert_eq!(lines_across(&shapes), [line]);
            let is_the_card = |clipped: &&ClippedShape| {
                matches!(&clipped.shape, egui::Shape::Text(text)
                    if text.galley.text().contains("description: Lance"))
            };
            let card = shapes.iter().find(is_the_card).unwrap();
            let egui::Shape::Text(text) = &card.shape else {
                panic!("a text");
            };
            let mut colors = text.galley.job.sections.iter();
            assert!(colors.all(|section| section.format.color != SOFT));
            let ink = ink_of(card);
            assert!(ink.len() > 300, "{}", ink.len());
            for ink in ink {
                assert!(line.left() + 2.0 <= ink.left(), "{ink:?}, {line:?}");
                assert!(ink.right() + 2.0 <= line.right(), "{ink:?}, {line:?}");
            }
        }
    }
}

#[test]
fn the_line_covers_no_ordinary_letter() {
    let letters = String::from_iter('!'..='~');
    for around in ["gjpqy_|{}[]()/\\,;@$", &letters] {
        let input = json!({"command": around, "zone": around});
        let shapes = shapes(&asked("Bash", &input, true));
        let [line] = lines_across(&shapes)[..] else {
            panic!("one line");
        };
        for ink in shapes.iter().flat_map(ink_of) {
            assert!(!ink.shrink(0.01).intersects(line), "{ink:?}, {line:?}");
        }
    }
}

#[test]
fn the_line_is_not_the_mark_of_a_row_that_goes_on() {
    let wraps = "npm test # run the whole suite and clean the old cache with it";
    let input = json!({"command": wraps, "description": wraps});
    let shapes = shapes(&asked("Bash", &input, true));
    let [line] = lines_across(&shapes)[..] else {
        panic!("one line");
    };
    let marks = shapes.iter().filter_map(|clipped| match &clipped.shape {
        egui::Shape::Rect(rect) if rect.fill == SOFT => Some(rect.rect),
        _ => None,
    });
    let marks = Vec::from_iter(marks);
    assert_eq!(marks.len(), 3);
    let before = marks.iter().filter(|mark| mark.bottom() <= line.top());
    assert_eq!(before.count(), 1);
    for mark in marks {
        assert!(!mark.shrink(0.01).intersects(line), "{mark:?}, {line:?}");
        assert!(mark.height() > 10.0 && mark.width() < 3.0, "{mark:?}");
    }
    assert!(line.height() < 2.0 && line.width() > 250.0, "{line:?}");
}

fn on_a_small_screen(shown: engine::Bubble, open: bool) -> Live {
    let mut live = Live::new();
    let screen = &mut live.stage.areas[0];
    (screen.width, screen.height) = (1280.0, 720.0);
    live.show(Output::ShowBubble(shown));
    live.stage.bubble.as_mut().unwrap().open = open;
    live.unveil();
    live
}

#[test]
fn what_follows_a_question_that_the_window_writes_whole_is_parted_from_it() {
    let wide = format!("Supprimer la base ? {}", "\u{26a1}".repeat(200));
    let flag = line("dangerouslyDisableSandbox: true", Tone::Removed);
    let text = line("Supprimer la base ?", Tone::Plain);
    let field = line("Oui: tout effacer", Tone::Muted);
    let grows = ["Supprimer\u{e01}", "Garder\u{e01}"];
    let (wide, short) = (wide.as_str(), "Supprimer la base ?");
    for (asked, labels, lines, by_the_core, wanted, parted) in [
        (wide, ["Oui", "Non"], vec![&field], None, Some(1), true),
        (
            wide,
            ["Oui", "Non"],
            vec![&flag, &field],
            None,
            Some(2),
            true,
        ),
        (wide, ["Oui", "Non"], vec![], None, Some(1), false),
        (wide, grows, vec![], None, Some(1), true),
        (
            wide,
            ["Oui", "Non"],
            vec![&text, &text, &field],
            Some(2),
            Some(2),
            true,
        ),
        (wide, grows, vec![&text, &text], None, Some(2), true),
        (
            wide,
            grows,
            vec![&text, &text, &field],
            Some(2),
            Some(2),
            true,
        ),
        (short, ["Oui", "Non"], vec![&field], None, None, false),
        (short, grows, vec![&field], None, None, false),
    ] {
        let mut asks = question(&labels);
        asks.lines = vec![asked.into()];
        let decision = asks.decision.as_mut().unwrap();
        decision.lines = lines.into_iter().cloned().collect();
        decision.fields_at = by_the_core;
        let name = format!("{labels:?}, {:?}", decision.lines);
        let live = on_a_small_screen(asks, true);
        let shown = live.stage.bubble.as_ref().unwrap();
        let fields_at = shown.decision.as_ref().unwrap().fields_at;
        assert_eq!(fields_at, wanted, "{name}");
        let (_, shapes) = clipped_after_the_wheel(shown, -100_000.0);
        assert_eq!(lines_across(&shapes).len(), usize::from(parted), "{name}");
    }
}

#[test]
fn a_file_under_its_folder_fits_on_a_small_screen() {
    let lines = |word: &str| {
        let lines = (0..30).map(|index| format!("{word} {index}"));
        Vec::from_iter(lines).join("\n")
    };
    let folder = format!("/{}…{}", "a".repeat(47), "b".repeat(47));
    let flag = format!("x{}", "y".repeat(80));
    for (tool, kind, input) in [
        (
            "Edit",
            RequestKind::Edit,
            json!({"file_path": "a/b", "old_string": lines("old"), "new_string": lines("new")}),
        ),
        (
            "Write",
            RequestKind::Write,
            json!({"file_path": "a/b", "content": lines("new"), "mode": "x"}),
        ),
        (
            "NotebookEdit",
            RequestKind::Other,
            json!({"notebook_path": "a/b", "new_source": lines("new"), "cell_id": "c1",
                "dangerouslyDisableSandbox": flag}),
        ),
    ] {
        for open in [false, true] {
            let mut asks = asks(tool, &input);
            let decision = asks.decision.as_mut().unwrap();
            assert_eq!(decision.kind, kind);
            decision.folder = Some(folder.clone());
            decision.truncated = true;
            let live = on_a_small_screen(asks, open);
            let name = format!("{tool}, open {open}");
            let top = live.panel_asked.unwrap().top();
            assert!(top >= 0.0, "{name}: {top}");
            let path = if tool == "NotebookEdit" {
                "notebook_path: a/b"
            } else {
                "a/b"
            };
            assert!(is_seen(&live.panel_drawn, path), "{name}");
        }
    }
}
