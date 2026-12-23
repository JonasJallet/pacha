use eframe::egui;
use pacha_core::reader::{RequestKind, Tone};

use super::bubble::{decision_bubble, drawn, line};
use super::shapes_of;
use crate::stage::bubble::{Bubble, CARD_FILL, CARD_MOST, card_view, red_lines, speech};
use crate::texts::Texts;

const FRAME: f32 = 14.0;
const FLAG: &str = "dangerouslyDisableSandbox: true";

fn shapes(bubble: &Bubble) -> Vec<egui::Shape> {
    let texts = Texts::new("fr");
    shapes_of(|ui, icons| speech(ui, bubble, 150.0, &texts, icons).controls).1
}

fn rows_shown(bubble: &Bubble) -> usize {
    let shapes = shapes(bubble);
    let frame = shapes.iter().position(|shape| {
        matches!(shape, egui::Shape::Rect(rect) if rect.fill == CARD_FILL && rect.stroke.width > 0.0)
    });
    let after = &shapes[frame.expect("the frame of the card")..];
    let text = after.iter().find_map(|shape| match shape {
        egui::Shape::Text(text) => Some(&text.galley),
        _ => None,
    });
    let egui::Shape::Rect(frame) = &after[0] else {
        unreachable!("found as a rectangle")
    };
    let row = text.expect("the text of the card").rows[0].size.y;
    ((frame.rect.height() - FRAME) / row).round() as usize
}

fn offers_the_rest(bubble: &Bubble) -> bool {
    let (labels, _) = drawn(bubble);
    labels
        .iter()
        .any(|label| label == "Tout voir" || label == "Réduire")
}

fn with_lines(lines: &[(String, Tone)], open: bool) -> Bubble {
    let mut bubble = decision_bubble(0, open);
    let lines = lines.iter().map(|(text, tone)| line(text, *tone));
    bubble.decision.as_mut().unwrap().lines = lines.collect();
    bubble
}

fn long(name: &str, length: usize) -> String {
    format!("{name}{}", "x".repeat(length - name.len()))
}

fn ten_lines() -> Vec<(String, Tone)> {
    let text = |index| format!("line {index}");
    (0..10).map(|index| (text(index), Tone::Plain)).collect()
}

fn under_four_red(length: usize) -> Vec<(String, Tone)> {
    let red = |index| (long(&format!("flag{index}: "), length), Tone::Removed);
    (0..4).map(red).chain(ten_lines()).collect()
}

#[test]
fn a_card_shows_its_red_rows_and_two_more() {
    for (rows, open, red, wanted) in [
        (4, false, 2, (4, false)),
        (5, false, 2, (4, true)),
        (40, false, 3, (5, true)),
        (40, true, 3, (11, true)),
        (40, false, 8, (10, true)),
        (40, true, 8, (16, true)),
        (40, false, 14, (16, false)),
        (40, true, 14, (16, false)),
    ] {
        let name = format!("{rows} rows, {red} red, open {open}");
        assert_eq!(card_view(rows, open, red), wanted, "{name}");
    }
}

#[test]
fn the_command_is_seen_under_every_way_out_of_the_sandbox() {
    let owned = |lines: &[(&str, Tone)]| {
        Vec::from_iter(
            lines
                .iter()
                .map(|(text, tone)| (String::from(*text), *tone)),
        )
    };
    let two_flags = |description: &str| {
        owned(&[
            (FLAG, Tone::Removed),
            ("wantsUnfiltered: true", Tone::Removed),
            ("npm test", Tone::Plain),
            (description, Tone::Muted),
        ])
    };
    let mut four_flags = owned(&[
        (FLAG, Tone::Removed),
        ("wantsUnfiltered: true", Tone::Removed),
        ("wantsLocalPorts: true", Tone::Removed),
    ]);
    four_flags.extend([
        (long("allowed_domains: ", 58), Tone::Removed),
        ("npm test".into(), Tone::Plain),
        (long("allowed_domains: ", 90), Tone::Muted),
    ]);
    for (name, lines, closed, open, more) in [
        (
            "two flags",
            two_flags("description: Run the tests"),
            4,
            4,
            false,
        ),
        (
            "two flags and a long description",
            two_flags("description: Run the tests of the whole workspace"),
            5,
            5,
            true,
        ),
        ("four flags", four_flags, 8, 9, true),
        ("four long flags", under_four_red(58), 10, 16, true),
        ("no flag", ten_lines(), 3, 8, true),
    ] {
        for (is_open, rows) in [(false, closed), (true, open)] {
            let bubble = with_lines(&lines, is_open);
            assert_eq!(rows_shown(&bubble), rows, "{name}, open {is_open}");
            assert_eq!(offers_the_rest(&bubble), more, "{name}, open {is_open}");
        }
    }
}

#[test]
fn only_the_red_rows_of_a_command_count() {
    let mut bubble = with_lines(&under_four_red(10), false);
    for (kind, masked, revealed, red, rows) in [
        (RequestKind::Command, false, false, 4, 6),
        (RequestKind::Command, true, false, 0, 1),
        (RequestKind::Command, true, true, 4, 6),
        (RequestKind::Edit, false, false, 0, 3),
        (RequestKind::Write, false, false, 0, 3),
        (RequestKind::Other, false, false, 0, 3),
    ] {
        let decision = bubble.decision.as_mut().unwrap();
        (decision.kind, decision.masked) = (kind, masked);
        bubble.revealed = revealed;
        let name = format!("{kind:?}, masked {masked}, revealed {revealed}");
        let decision = bubble.decision.as_ref().unwrap();
        assert_eq!(red_lines(decision, masked && !revealed), red, "{name}");
        assert_eq!(rows_shown(&bubble), rows, "{name}");
    }
    let red = ("flag: true".to_owned(), Tone::Removed);
    let below = [vec![red.clone()], ten_lines(), vec![red.clone(), red]].concat();
    let bubble = with_lines(&below, false);
    assert_eq!(red_lines(bubble.decision.as_ref().unwrap(), false), 1);
}

fn fades(bubble: &Bubble) -> bool {
    shapes(bubble).iter().any(|shape| {
        matches!(shape, egui::Shape::Rect(rect)
            if rect.fill == CARD_FILL && rect.corner_radius.sw == 7 && rect.corner_radius.nw == 0)
    })
}

#[test]
fn a_card_fades_as_long_as_lines_remain_below() {
    for (lines, open, wanted) in [
        (40, false, true),
        (40, true, true),
        (3, false, true),
        (3, true, false),
        (1, false, false),
        (1, true, false),
    ] {
        let name = format!("{lines} lines, open {open}");
        assert_eq!(fades(&decision_bubble(lines, open)), wanted, "{name}");
    }
    let red = |index| (format!("flag{index}: true"), Tone::Removed);
    let at_the_most = Vec::from_iter((0..14).map(red).chain(ten_lines()));
    for open in [false, true] {
        let bubble = with_lines(&at_the_most, open);
        assert_eq!(rows_shown(&bubble), CARD_MOST, "open {open}");
        assert!(!offers_the_rest(&bubble), "open {open}");
        assert!(fades(&bubble), "nothing more to open, open {open}");
    }
}
