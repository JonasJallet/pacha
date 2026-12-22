use eframe::egui;
use pacha_core::brain::{Board, Output};
use pacha_core::engine::{Badge, BadgeTone};

use super::live::Live;
use super::samples::board;
use crate::stage::cat::badge_square;
use crate::stage::widgets::{INFO, URGENT};
use crate::stage::window::{RIGHT, TOP};

#[test]
fn the_badge_takes_clicks_where_it_is_drawn() {
    let model =
        pacha_puppet::skin::Model::parse(pacha_puppet::builtin::RIG, pacha_puppet::builtin::MOVES)
            .unwrap();
    let values = model.pose("stand").unwrap();
    let head = model.part("head").unwrap();
    let (x, y) = pacha_puppet::paint::locate(&model, values, head, pacha_puppet::paint::BADGE_AT);
    for flip in [false, true] {
        let drawn = pacha_puppet::paint::View::framed(0.38, TOP, RIGHT, flip);
        let pixels = pacha_puppet::paint::View::framed(0.38 * 2.0, TOP, RIGHT, flip);
        let spot = (drawn.x(&model, x) * 2.0, (drawn.dy + y * drawn.scale) * 2.0);
        let (left, top, width, height) = badge_square(&model, values, &pixels, 20.0).unwrap();
        assert!(
            (left + width / 2.0 - spot.0).abs() < 1.0 && (top + height / 2.0 - spot.1).abs() < 1.0,
            "flipped {flip}: square at {:?}, badge drawn at {spot:?}",
            (left + width / 2.0, top + height / 2.0)
        );
    }
}

fn badge_of(shown: Option<Board>) -> (Option<egui::Color32>, Option<String>) {
    let mut live = Live::new();
    if let Some(shown) = shown {
        live.show(Output::View(shown));
    }
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(170.0, 170.0));
    let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
        live.stage.badge(ui, rect, 0.5);
    });
    output.textures_delta.clear();
    let mut color = None;
    let mut count = None;
    for clipped in output.shapes {
        match clipped.shape {
            egui::Shape::Circle(circle) => color = Some(circle.fill),
            egui::Shape::Text(text) => count = Some(text.galley.text().to_string()),
            _ => {}
        }
    }
    (color, count)
}

#[test]
fn the_badge_shows_its_count_in_the_colour_of_its_tone() {
    let counting = |count, tone| {
        let mut shown = board();
        shown.view.badge = Some(Badge { count, tone });
        Some(shown)
    };
    assert_eq!(badge_of(None), (None, None), "before the first board");
    assert_eq!(badge_of(Some(board())), (None, None), "no badge");
    assert_eq!(badge_of(counting(0, BadgeTone::Urgent)), (None, None));
    for (count, tone, color, said) in [
        (1, BadgeTone::Urgent, URGENT, "1"),
        (2, BadgeTone::Info, INFO, "2"),
        (9, BadgeTone::Info, INFO, "9"),
        (10, BadgeTone::Urgent, URGENT, "9+"),
    ] {
        assert_eq!(
            badge_of(counting(count, tone)),
            (Some(color), Some(said.to_string())),
            "{count} {tone:?}"
        );
    }
}
