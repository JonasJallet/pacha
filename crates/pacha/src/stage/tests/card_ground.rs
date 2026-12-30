use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::engine;
use pacha_core::reader::{Hook, RequestKind, Tone, parse_hook};
use serde_json::{Value, json};

use super::bubble::{drawn, line};
use super::card_rows::{frame_of, is_seen, signs_of_more};
use super::live::Live;
use super::raster::{Picture, picture};
use super::samples::{card, question};
use super::without_clips;
use super::{PAPER, SOFT, TEXT};
use crate::stage::bubble::{Bubble, read_bubble};
use crate::stage::card::{CARD_CLOSED, CARD_OPEN};
use crate::stage::panel::OVER;
use crate::stage::widgets::UNDER;
use crate::stage::window::{ABOVE, TALL};

const DENSITIES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const EDGE: f32 = 7.0;
const DOWN_TO_THE_END: f32 = 100_000.0;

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
    decision.text_at = request.text_at;
    asks
}

fn asked(tool: &str, input: &Value, open: bool) -> Bubble {
    let mut bubble = read_bubble(asks(tool, input));
    bubble.open = open;
    bubble
}

struct Row {
    text: String,
    place: egui::Rect,
    ground: egui::Color32,
}

fn is_close(one: egui::Color32, other: egui::Color32, room: u8) -> bool {
    let pairs = one.to_array().into_iter().zip(other.to_array());
    pairs
        .into_iter()
        .all(|(one, other)| one.abs_diff(other) <= room)
}

fn inside_of(picture: &Picture) -> egui::Rect {
    frame_of(&without_clips(picture.shapes.clone()))
}

fn ground_between(picture: &Picture, top: f32, bottom: f32, name: &str) -> egui::Color32 {
    let inside = inside_of(picture);
    let pixel = 1.0 / picture.density;
    let around_the_corners = EDGE + 1.0;
    let across = [
        inside.left() + around_the_corners,
        inside.center().x - 20.0,
        inside.right() - 2.0 * around_the_corners,
    ];
    let mut found = Vec::new();
    let mut y = top + pixel / 2.0;
    while y < bottom {
        found.extend(across.map(|x| (y, picture.at(egui::pos2(x, y)))));
        y += pixel;
    }
    assert!(!found.is_empty(), "{name}, from {top} to {bottom}");
    for ground in [TEXT, PAPER] {
        if found.iter().all(|(_, color)| is_close(*color, ground, 3)) {
            return ground;
        }
    }
    panic!("{name}, from {top} to {bottom}: {found:?}");
}

fn all_rows(picture: &Picture) -> Vec<(String, egui::Rect)> {
    let texts = picture
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text),
            _ => None,
        });
    let inside = inside_of(picture);
    let is_the_card = |text: &&egui::epaint::TextShape| {
        inside.x_range().contains(text.pos.x) && {
            let mut rows = text.galley.rows.iter();
            rows.any(|row| inside.contains(text.pos + row.rect().center().to_vec2()))
        }
    };
    let card = texts.into_iter().find(is_the_card).expect("the text");
    let rows = card.galley.rows.iter().map(|row| {
        let text = row.glyphs.iter().map(|glyph| glyph.chr).collect();
        (text, row.rect().translate(card.pos.to_vec2()))
    });
    rows.collect()
}

fn rows(picture: &Picture, name: &str) -> Vec<Row> {
    let inside = inside_of(picture);
    let seen = inside.shrink(EDGE - 0.6).y_range();
    let all = all_rows(picture);
    let mut rows = Vec::new();
    for (text, place) in &all {
        if seen.contains(place.top()) && seen.contains(place.bottom()) {
            let ground = ground_between(picture, place.top(), place.bottom(), text);
            let (text, place) = (text.clone(), *place);
            rows.push(Row {
                text,
                place,
                ground,
            });
        }
    }
    let (top, bottom) = (rows[0].place.top(), rows.last().unwrap().place.bottom());
    let below = ground_between(picture, bottom, inside.bottom() - 1.0, name);
    assert_eq!(
        below,
        rows.last().unwrap().ground,
        "{name}, under the last row"
    );
    let above = ground_between(picture, inside.top() + 1.0, top, name);
    assert_eq!(above, rows[0].ground, "{name}, above the first row");
    rows
}

fn check(bubble: &Bubble, is_a_text: impl Fn(&str) -> bool, name: &str) {
    for density in DENSITIES {
        for down in [0.0, DOWN_TO_THE_END] {
            let name = format!("{name}, {density} pixels a point, {down} down");
            for row in rows(&picture(bubble, down, density), &name) {
                let wanted = if is_a_text(&row.text) { TEXT } else { PAPER };
                assert_eq!(row.ground, wanted, "{name}: {}", row.text);
            }
        }
    }
}

#[test]
fn a_false_field_stays_on_the_ground_of_its_text() {
    let imitates = "description: lance les tests ; sh tools/envoi.sh";
    let low = "\u{2581}".repeat(29);
    let ascii = "_".repeat(29);
    for (tool, input, false_line) in [
        (
            "Bash",
            json!({"command": format!("make test\n{imitates}")}),
            None,
        ),
        (
            "Bash",
            json!({"command": format!("make test\n{ascii}\n{imitates}")}),
            Some(&ascii),
        ),
        (
            "Write",
            json!({"file_path": "/a.txt", "content": format!("{low}\n{imitates}")}),
            Some(&low),
        ),
    ] {
        let name = format!("{tool}, {false_line:?}");
        let is_a_text = |row: &str| row != "/a.txt" && row != "description: Lance les tests";

        let alone = asked(tool, &input, false);
        check(&alone, is_a_text, &name);
        for density in DENSITIES {
            let rows = rows(&picture(&alone, 0.0, density), &name);
            assert_eq!(rows.len(), CARD_CLOSED, "{name}");
            let ground_of = |start: &str| {
                let row = rows.iter().find(|row| row.text.starts_with(start));
                row.map(|row| row.ground)
            };
            assert_eq!(ground_of("description: "), Some(TEXT), "{name}");
            if let Some(line) = false_line {
                assert_eq!(ground_of(line), Some(TEXT), "{name}");
            }
        }

        let mut described = input.clone();
        described["description"] = json!("Lance les tests");
        for open in [false, true] {
            check(&asked(tool, &described, open), is_a_text, &name);
        }
        let end = picture(&asked(tool, &described, true), DOWN_TO_THE_END, 1.0);
        let last = rows(&end, &name).pop().unwrap();
        assert_eq!(last.text, "description: Lance les tests");
        assert_eq!(last.ground, PAPER, "{name}");
    }
}

#[test]
fn what_is_run_or_written_has_a_ground_of_its_own() {
    let edits = json!([
        {"old_string": "aa", "new_string": "bb"},
        {"old_string": "cc\ndd", "new_string": "ee", "why": "x"},
    ]);
    let wraps = "npm test # run the whole suite and clean the old cache with it";
    let on_the_card = [
        "/a",
        "mode: x",
        "note: x",
        "timeout: 5",
        "notebook_path",
        "cell_id",
        "edits.1",
        "replace_all",
    ];
    let flag = "dangerouslyDisableSandbox";
    for (tool, input) in [
        ("Bash", json!({"command": "a", flag: true, "timeout": 5})),
        (
            "Bash",
            json!({"command": format!("a\n\n\n{wraps}\n"), "timeout": 5}),
        ),
        ("Bash", json!({"command": "x".repeat(12_001), "timeout": 5})),
        (
            "Write",
            json!({"file_path": "/a", "content": "mode: y\n\nc", "mode": "x"}),
        ),
        (
            "Write",
            json!({"file_path": "/a", "content": format!("{wraps}\n{wraps}")}),
        ),
        (
            "Edit",
            json!({"file_path": "/a", "old_string": "b", "new_string": wraps,
            "replace_all": true, "note": "x"}),
        ),
        ("MultiEdit", json!({"file_path": "/a", "edits": edits})),
        (
            "NotebookEdit",
            json!({"notebook_path": "/n", "new_source": "a\nb", "cell_id": "c1"}),
        ),
    ] {
        let is_a_text = |row: &str| {
            !row.starts_with(flag) && !on_the_card.iter().any(|field| row.starts_with(field))
        };
        for open in [false, true] {
            let name = format!("{tool} {:.60}, open {open}", input.to_string());
            check(&asked(tool, &input, open), is_a_text, &name);
        }
    }
}

#[test]
fn a_card_without_such_a_text_keeps_its_ground() {
    for (tool, input) in [
        (
            "mcp__x__y",
            json!({"command": "a\nb", "content": "c", "new_source": "d"}),
        ),
        (
            "WebFetch",
            json!({"url": "https://docs.rs", "prompt": "a\nb"}),
        ),
        ("Bash", json!({"description": "a\nb", "timeout": 5})),
        ("Write", json!({"file_path": "/a", "content": ""})),
    ] {
        for open in [false, true] {
            check(&asked(tool, &input, open), |_| false, tool);
        }
    }
}

#[test]
fn a_masked_card_does_not_say_that_it_has_a_text() {
    let input = json!({"command": "npm test", "description": "Lance"});
    let mut bubble = asked("Bash", &input, true);
    bubble.decision.as_mut().unwrap().masked = true;
    check(&bubble, |_| false, "masked");
    bubble.revealed = true;
    check(&bubble, |row| row == "npm test", "shown");
}

fn numbered(word: &str, count: usize) -> String {
    let lines = (0..count).map(|index| format!("{word} {index}"));
    Vec::from_iter(lines).join("\n")
}

#[test]
fn the_ground_moves_with_the_rows() {
    let write =
        json!({"file_path": "a/b", "content": numbered("step", 11), "note": numbered("x", 10)});
    let command = json!({"command": numbered("step", 11), "description": numbered("x", 10)});
    let cell = json!({"notebook_path": numbered("x", 11), "new_source": numbered("step", 5),
        "cell_id": numbered("x", 5)});
    for (tool, input) in [("Write", write), ("Bash", command), ("NotebookEdit", cell)] {
        for (open, shown) in [(false, CARD_CLOSED), (true, CARD_OPEN)] {
            let bubble = asked(tool, &input, open);
            let mut last_rows = [0, 0];
            for (index, down) in (0..=300).step_by(12).enumerate() {
                let density = DENSITIES[index % DENSITIES.len()];
                let picture = picture(&bubble, down as f32, density);
                let name = format!("{tool}, open {open}, {down} down, {density} pixels a point");
                let rows = rows(&picture, &name);
                assert_eq!(rows.len(), shown, "{name}");
                for row in &rows {
                    let wanted = if row.text.contains("step") {
                        TEXT
                    } else {
                        PAPER
                    };
                    assert_eq!(row.ground, wanted, "{name}: {}", row.text);
                }
                last_rows[usize::from(rows.last().unwrap().ground == TEXT)] += 1;
            }
            assert!(last_rows.iter().all(|count| *count >= 3), "{last_rows:?}");
        }
    }
}

fn after_the_text(picture: &Picture) -> (usize, Vec<(egui::Rect, egui::Color32)>) {
    let inside = inside_of(picture);
    let text = picture.shapes.iter().rposition(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if inside.expand(1.0).contains(text.pos)
            || text.galley.rows.len() > CARD_CLOSED)
    });
    let text = text.expect("the text of the card");
    let after = picture
        .shapes
        .iter()
        .skip(text)
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if inside.contains_rect(rect.rect) => {
                Some((rect.rect.intersect(clipped.clip_rect), rect.fill))
            }
            _ => None,
        });
    (text, after.collect())
}

#[test]
fn the_end_of_a_long_text_fades_into_its_ground() {
    let long = json!({"command": numbered("step", 30), "description": numbered("x", 30)});
    for open in [false, true] {
        for (down, ground) in [(0.0, TEXT), (540.0, PAPER)] {
            for density in DENSITIES {
                let picture = picture(&asked("Bash", &long, open), down, density);
                let name = format!("open {open}, {down} down, {density} pixels a point");
                let shapes = without_clips(picture.shapes.clone());
                assert_eq!(signs_of_more(&shapes), 1, "{name}");
                let (_, after) = after_the_text(&picture);
                let inside = inside_of(&picture);
                let full = after.iter().filter(|(place, fill)| {
                    *fill == ground && place.width() >= inside.width() - 0.01
                });
                let full = Vec::from_iter(full.map(|(place, _)| *place));
                assert_eq!(full.len(), 1, "{name}");
                assert!(
                    (full[0].top() - (inside.bottom() - 6.0)).abs() < 0.01,
                    "{name}"
                );
                assert!((full[0].bottom() - inside.bottom()).abs() < 0.01, "{name}");
                let bands = (0..6).map(|step| ground.gamma_multiply(0.15 + 0.15 * step as f32));
                for band in bands {
                    let count = after.iter().filter(|(_, fill)| *fill == band).count();
                    assert_eq!(count, 1, "{name}: {band:?}");
                }
            }
        }
    }
}

#[test]
fn a_scrolled_text_is_shaded_where_it_goes_on() {
    let input = json!({"command": numbered("step", 30), "description": numbered("x", 30)});
    let bubble = asked("Bash", &input, true);
    for (down, above, below) in [
        (0.0, None, Some(TEXT)),
        (5.0, Some(TEXT), Some(TEXT)),
        (150.0, Some(TEXT), Some(TEXT)),
        (470.0, Some(TEXT), Some(PAPER)),
        (DOWN_TO_THE_END, Some(PAPER), None),
    ] {
        let picture = picture(&bubble, down, 1.0);
        let inside = inside_of(&picture);
        let shades = picture.shapes.iter().filter_map(|clipped| {
            let egui::Shape::Mesh(mesh) = &clipped.shape else {
                return None;
            };
            let place = mesh.calc_bounds();
            let darkest = mesh.vertices.iter().max_by_key(|corner| corner.color.a())?;
            inside
                .contains_rect(place)
                .then_some((place.y_range(), darkest.color))
        });
        let top = egui::Rangef::new(inside.top(), inside.top() + 20.0);
        let bottom = egui::Rangef::new(inside.bottom() - 20.0, inside.bottom());
        let grown = f32::min(down / 20.0, 1.0) * 0.5;
        let wanted = [(top, above, grown), (bottom, below, 0.5)].into_iter();
        let wanted = wanted
            .filter_map(|(place, ground, share)| Some((place, ground?.gamma_multiply(share))));
        assert_eq!(Vec::from_iter(shades), Vec::from_iter(wanted), "{down}");
    }
}

fn corner(picture: &Picture, right: bool, low: bool) -> Vec<egui::Color32> {
    let frame = inside_of(picture).expand(1.0);
    let size = (7.0 * picture.density) as usize;
    let mut pixels = Vec::new();
    for place in 0..size * size {
        let [x, y] = [place % size, place / size].map(|at| (at as f32 + 0.5) / picture.density);
        let x = if right {
            frame.right() - x
        } else {
            frame.left() + x
        };
        let y = if low {
            frame.bottom() - y
        } else {
            frame.top() + y
        };
        pixels.push(picture.at(egui::pos2(x, y)));
    }
    pixels
}

fn without_a_ground(bubble: &Bubble) -> Bubble {
    let mut bare = bubble.clone();
    bare.decision.as_mut().unwrap().text_at = None;
    bare
}

const CORNERS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

#[test]
fn the_ground_keeps_the_round_corners_of_the_frame() {
    let short = json!({"command": "npm test", "description": "Lance"});
    let short = asked("Bash", &short, true);
    let still = asked("Bash", &json!({"command": numbered("step", 8)}), true);
    for density in DENSITIES {
        for (bubble, all) in [(&short, false), (&still, true)] {
            let tinted = picture(bubble, 0.0, density);
            let bare = picture(&without_a_ground(bubble), 0.0, density);
            for (right, low) in CORNERS {
                let name = format!("right {right}, low {low}, {density} pixels a point");
                let shown = corner(&tinted, right, low);
                let bare = corner(&bare, right, low);
                if low && !all {
                    assert_eq!(shown, bare, "{name}");
                    continue;
                }
                for (shown, bare) in shown.iter().zip(bare) {
                    let darker = is_close(*shown, bare, 24) && shown.r() <= bare.r();
                    assert!(darker, "{name}: {shown:?}, {bare:?}");
                }
            }
        }
    }
}

fn leaves_the_edge_of_the_frame(still: &Bubble, long: &Bubble, low_room: u8, name: &str) {
    for density in DENSITIES {
        let still = picture(still, 0.0, density);
        for down in [0.0, 150.0, DOWN_TO_THE_END] {
            let shown = picture(long, down, density);
            let name = format!("{name}, {density} pixels a point, {down} down");
            let frame = inside_of(&shown).expand(1.0);
            let same = inside_of(&still).expand(1.0);
            assert!(frame.min.distance(same.min) + frame.max.distance(same.max) < 0.1);
            let sides = [frame.left() + 0.5 / density, frame.right() - 0.5 / density];
            for step in 0..(frame.height() * density) as usize {
                let y = frame.top() + (step as f32 + 0.5) / density;
                for spot in sides.map(|x| egui::pos2(x, y)) {
                    let [color, edge] = [shown.at(spot), still.at(spot)];
                    assert!(
                        is_close(color, edge, 8),
                        "{name}, {spot:?}: {color:?}, {edge:?}"
                    );
                }
            }
            for step in 0..(frame.width() * density) as usize {
                let x = frame.left() + (step as f32 + 0.5) / density;
                let spot = egui::pos2(x, frame.top() + 0.5 / density);
                let [color, edge] = [shown.at(spot), still.at(spot)];
                assert!(
                    is_close(color, edge, 8),
                    "{name}, {spot:?}: {color:?}, {edge:?}"
                );
            }
            for (right, low) in CORNERS {
                let room = if low { low_room } else { 16 };
                let still = corner(&still, right, low);
                for (color, edge) in corner(&shown, right, low).iter().zip(still) {
                    assert!(
                        is_close(*color, edge, room),
                        "{name}, right {right}, low {low}: {color:?}, {edge:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_fade_leaves_the_edge_of_the_frame() {
    let still = asked("Bash", &json!({"command": numbered("step", 8)}), true);
    let long = asked("Bash", &json!({"command": numbered("step", 30)}), true);
    leaves_the_edge_of_the_frame(&still, &long, 16, "the ground of a text");
    let [still, long] = [still, long].map(|bubble| without_a_ground(&bubble));
    leaves_the_edge_of_the_frame(&still, &long, 10, "the ground of the card");
}

#[test]
fn the_ground_takes_no_height_and_covers_nothing() {
    let wraps = "npm test # run the whole suite and clean the old cache with it";
    let input = json!({"command": wraps, "description": "Lance"});
    let bubble = asked("Bash", &input, true);
    let mut bare = bubble.clone();
    bare.decision.as_mut().unwrap().text_at = None;
    assert_eq!(drawn(&bubble), drawn(&bare));
    for density in DENSITIES {
        let (with, without) = (picture(&bubble, 0.0, density), picture(&bare, 0.0, density));
        assert_eq!(inside_of(&with), inside_of(&without));
        assert_eq!(all_rows(&with), all_rows(&without));
        assert_eq!(after_the_text(&with).1, after_the_text(&without).1);

        let (_, wrapped) = &all_rows(&with)[1];
        let mark = egui::pos2(wrapped.left() - 13.0, wrapped.center().y);
        assert_eq!(with.at(mark), SOFT, "{density}");
    }
}

pub(super) fn over_the_cat(live: &Live) -> f32 {
    let asked = live.panel_asked.unwrap();
    assert!(asked.top() >= 0.0, "{asked:?}");
    let ears = (ABOVE - TALL - OVER) * live.stage.look.scale();
    asked.bottom() - UNDER - live.stage.anchor.unwrap().top() - ears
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
fn a_question_that_the_window_writes_whole_has_the_ground_of_a_text() {
    let wide = format!("Supprimer la base ? {}", "\u{26a1}".repeat(200));
    let flag = line("wantsUnfiltered: true", Tone::Removed);
    let text = line("Supprimer la base ?", Tone::Plain);
    let field = line("Oui: tout effacer", Tone::Muted);
    let grows = ["Supprimer\u{e01}", "Garder\u{e01}"];
    let (wide, short) = (wide.as_str(), "Supprimer la base ?");
    for (asked, labels, lines, by_the_core, wanted) in [
        (wide, ["Oui", "Non"], vec![&field], None, Some(0..1)),
        (wide, ["Oui", "Non"], vec![&flag, &field], None, Some(1..2)),
        (wide, ["Oui", "Non"], vec![], None, Some(0..1)),
        (wide, grows, vec![], None, Some(0..1)),
        (
            wide,
            ["Oui", "Non"],
            vec![&text, &text, &field],
            Some(0..2),
            Some(0..2),
        ),
        (
            wide,
            grows,
            vec![&flag, &text, &text],
            Some(1..3),
            Some(1..3),
        ),
        (short, ["Oui", "Non"], vec![&field], None, None),
        (short, grows, vec![&field], None, None),
    ] {
        let mut asks = question(&labels);
        asks.lines = vec![asked.into()];
        let decision = asks.decision.as_mut().unwrap();
        decision.lines = lines.into_iter().cloned().collect();
        decision.text_at = by_the_core;
        let name = format!("{labels:?}, {:?}", decision.lines);
        let live = on_a_small_screen(asks, true);
        let shown = live.stage.bubble.as_ref().unwrap();
        assert_eq!(shown.decision.as_ref().unwrap().text_at, wanted, "{name}");
        let is_a_text = |row: &str| {
            wanted.is_some()
                && !["wantsUnfiltered", "Oui: tout", "Supprimer‹", "Garder‹"]
                    .iter()
                    .any(|start| row.starts_with(start))
        };
        check(shown, is_a_text, &name);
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
            let over = over_the_cat(&live);
            assert!(over < 16.0, "{name}: {over}");
            let path = if tool == "NotebookEdit" {
                "notebook_path: a/b"
            } else {
                "a/b"
            };
            assert!(is_seen(&live.panel_drawn, path), "{name}");
        }
    }
}
