use eframe::egui;
use pacha_core::brain::Action;
use pacha_puppet::texts::Texts;
use serde_json::json;

use super::waiting;
use crate::stage::board::{quota_line, table, tile_tips};
use crate::stage::panel::PANEL_WIDTH;
use crate::stage::widgets::panel_icons;

fn board(
    language: &str,
    yarn_allowed: bool,
    moved: bool,
    sessions: &serde_json::Value,
    click: Option<&str>,
) -> (Vec<(String, egui::Rect)>, Vec<Action>) {
    let texts = Texts::new(language);
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let state = serde_json::json!({"sessions": sessions});
    let mut controls = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls = table(
            ui,
            &state,
            150.0,
            moved,
            yarn_allowed,
            &texts,
            &icons,
            &mut None,
        )
        .controls;
    });
    output.textures_delta.clear();
    let mut actions = Vec::new();
    if let Some(label) = click {
        let center = controls
            .iter()
            .find(|(known, _)| known == label)
            .unwrap_or_else(|| panic!("{label} in {controls:?}"))
            .1
            .center();
        for pressed in [true, false] {
            let events = vec![
                egui::Event::PointerMoved(center),
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ];
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    actions.extend(
                        table(
                            ui,
                            &state,
                            150.0,
                            moved,
                            yarn_allowed,
                            &texts,
                            &icons,
                            &mut None,
                        )
                        .actions,
                    );
                },
            );
            output.textures_delta.clear();
        }
    }
    (controls, actions)
}

fn board_shapes(
    state: &serde_json::Value,
    yarn_allowed: bool,
    moved: bool,
) -> (Vec<(String, egui::Rect)>, f32, Vec<egui::epaint::TextShape>) {
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut controls = Vec::new();
    let mut height = 0.0;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let outcome = table(
            ui,
            state,
            150.0,
            moved,
            yarn_allowed,
            &texts,
            &icons,
            &mut None,
        );
        controls = outcome.controls;
        height = outcome.height;
    });
    output.textures_delta.clear();
    let texts = output
        .shapes
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            egui::epaint::Shape::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    (controls, height, texts)
}

fn text_color(shapes: &[egui::epaint::TextShape], text: &str) -> egui::Color32 {
    let shape = shapes
        .iter()
        .find(|shape| shape.galley.text() == text)
        .unwrap_or_else(|| panic!("{text} drawn"));
    shape.galley.job.sections[0].format.color
}

#[test]
fn a_faded_tile_fades_its_label_too() {
    let (_, _, shapes) = board_shapes(&json!({"sessions": []}), false, false);
    for label in ["Pelote", "Son coin"] {
        assert!(
            text_color(&shapes, label).a() < 128,
            "{label}: {:?}",
            text_color(&shapes, label)
        );
    }
    assert_eq!(text_color(&shapes, "Laser").a(), 255);
}

#[test]
fn the_health_line_never_runs_under_the_round_buttons() {
    let state = json!({"sessions": [], "health": "des événements ont été perdus pendant l'arrêt · aucune erreur"});
    let (controls, _, shapes) = board_shapes(&state, true, true);
    let settings = controls
        .iter()
        .find(|(label, _)| label == "Réglages")
        .expect("settings")
        .1;
    for shape in shapes.iter().filter(|shape| {
        shape.galley.text().contains("perdus") || shape.galley.text().contains("arrêt")
    }) {
        assert!(
            shape.visual_bounding_rect().right() <= settings.left() - 4.0,
            "{:?} runs under {settings:?}",
            shape.visual_bounding_rect()
        );
    }
}

#[test]
fn seeing_a_session_does_not_change_the_board_height() {
    let seen = json!({"sessions": [{"id": "s1", "name": "Billing API", "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"}]});
    let unseen = json!({"sessions": [{"id": "s1", "name": "Billing API", "state": "done", "seen": false, "label": "Fini", "sinceText": "12 s"}]});
    let (_, quiet, _) = board_shapes(&seen, true, true);
    let (_, waiting, _) = board_shapes(&unseen, true, true);
    assert!(
        (quiet - waiting).abs() < 0.5,
        "{quiet} without « Tout vu », {waiting} with it"
    );
}

#[test]
fn the_tiles_say_what_they_do_or_why_they_cannot() {
    let texts = Texts::new("fr");
    assert_eq!(
        tile_tips(&texts, true, true),
        [
            "Jouer au laser · clic molette",
            "Jouer à la pelote",
            "Ramener dans son coin"
        ]
    );
    assert_eq!(
        tile_tips(&texts, false, false),
        [
            "Jouer au laser · clic molette",
            "Une bulle attend",
            "Il est déjà dans son coin"
        ]
    );
}

#[test]
fn the_board_offers_both_games() {
    let (controls, _) = board("fr", true, true, &json!([]), None);
    for label in ["Laser", "Pelote"] {
        assert!(
            controls.iter().any(|(known, _)| known == label),
            "{label} in {controls:?}"
        );
    }
}

#[test]
fn the_yarn_entry_does_nothing_while_a_bubble_waits() {
    let (_, allowed) = board("fr", true, true, &json!([]), Some("Pelote"));
    assert!(allowed.contains(&Action::Yarn), "{allowed:?}");
    let (_, refused) = board("fr", false, true, &json!([]), Some("Pelote"));
    assert!(!refused.contains(&Action::Yarn), "{refused:?}");
}

#[test]
fn every_tile_does_what_it_says() {
    let (_, laser) = board("fr", true, true, &json!([]), Some("Laser"));
    assert!(laser.contains(&Action::Play), "{laser:?}");
    let (_, corner) = board("fr", true, true, &json!([]), Some("Son coin"));
    assert!(corner.contains(&Action::ResetHome), "{corner:?}");
}

#[test]
fn its_corner_does_nothing_when_the_cat_is_home() {
    let (controls, home) = board("fr", true, false, &json!([]), Some("Son coin"));
    assert!(
        controls.iter().any(|(known, _)| known == "Son coin"),
        "the tile stays: {controls:?}"
    );
    assert!(!home.contains(&Action::ResetHome), "{home:?}");
}

#[test]
fn all_seen_sits_in_the_header_only_when_something_is_unseen() {
    let (quiet, _) = board("fr", true, true, &json!([]), None);
    assert!(
        !quiet.iter().any(|(known, _)| known == "Tout vu"),
        "{quiet:?}"
    );
    let (controls, actions) = board("fr", true, true, &waiting(), Some("Tout vu"));
    let find = |label: &str| {
        controls
            .iter()
            .find(|(known, _)| known == label)
            .map_or_else(|| panic!("{label} in {controls:?}"), |(_, rect)| *rect)
    };
    let (pill, close) = (find("Tout vu"), find("Fermer"));
    assert!(pill.right() < close.left(), "{pill:?} left of {close:?}");
    assert!(
        (pill.center().y - close.center().y).abs() < 1.0,
        "{pill:?} on the line of {close:?}"
    );
    assert!(actions.contains(&Action::SeenAll), "{actions:?}");
}

#[test]
fn settings_and_quit_close_the_board_row() {
    let (controls, _) = board("fr", true, true, &waiting(), None);
    let tail: Vec<&str> = controls
        .iter()
        .rev()
        .take(3)
        .map(|(label, _)| label.as_str())
        .collect();
    assert_eq!(tail, ["Fermer", "Quitter", "Réglages"], "{controls:?}");
    let (settings, quit) = (
        controls[controls.len() - 3].1,
        controls[controls.len() - 2].1,
    );
    for rect in [settings, quit] {
        assert!(
            (rect.width() - 28.0).abs() < 0.5 && (rect.height() - 28.0).abs() < 0.5,
            "{rect:?}"
        );
    }
    assert!(
        (settings.center().y - quit.center().y).abs() < 0.5 && settings.right() < quit.left(),
        "{settings:?} {quit:?}"
    );
}

#[test]
fn the_board_fits_its_width_in_every_language() {
    for language in ["fr", "en", "ja"] {
        let (controls, _) = board(language, true, true, &waiting(), None);
        assert!(controls.len() >= 7, "{language}: {controls:?}");
        for (label, rect) in &controls {
            assert!(
                rect.right() <= PANEL_WIDTH,
                "{language}: {label} ends at {}",
                rect.right()
            );
        }
    }
}

#[test]
fn the_quota_line_takes_a_plain_dash() {
    assert_eq!(
        quota_line(&Texts::new("fr"), Some(8.0), Some(78.0)).as_deref(),
        Some("Quota - 5 h : 8 % · 7 j : 78 %")
    );
    assert_eq!(
        quota_line(&Texts::new("en"), Some(8.0), None).as_deref(),
        Some("Quota - 5h: 8%")
    );
    assert_eq!(
        quota_line(&Texts::new("ja"), None, Some(78.4)).as_deref(),
        Some("利用枠 - 7日：78%")
    );
    assert_eq!(quota_line(&Texts::new("fr"), None, None), None);
}
