use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::{Action, Board};
use pacha_core::engine::{QuotaLine, QuotaView, SessionLine, SessionState};
use pacha_core::languages;
use pacha_core::time::Millis;

use super::renaming::drive;
use super::samples::{board_of, line};
use super::{CALM, INFO, INK, MUTED, URGENT};
use super::{press, shapes_of, texts_in, waiting, written};
use crate::stage::board::{TableView, quota_line, table, tile_tips};
use crate::stage::panel::PANEL_WIDTH;
use crate::stage::theme::LIGHT;
use crate::stage::widgets::{ROUND, SIDE, panel_icons};

fn board(
    language: &str,
    yarn_allowed: bool,
    moved: bool,
    sessions: &[SessionLine],
    click: Option<&str>,
) -> (Vec<(String, egui::Rect)>, Vec<Action>) {
    let texts = Texts::new(language);
    let ctx = super::context();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let state = board_of(sessions.to_vec());
    let view = TableView {
        board: Some(&state),
        tail_x: 150.0,
        moved,
        yarn_allowed,
        texts: &texts,
        icons: &icons,
    };
    let mut controls = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls = table(ui, &view, &mut None).controls;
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
                    actions.extend(table(ui, &view, &mut None).actions);
                },
            );
            output.textures_delta.clear();
        }
    }
    (controls, actions)
}

fn board_shapes(
    state: &Board,
    yarn_allowed: bool,
    moved: bool,
) -> (Vec<(String, egui::Rect)>, f32, Vec<egui::epaint::TextShape>) {
    let texts = Texts::new("fr");
    let ctx = super::context();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let view = TableView {
        board: Some(state),
        tail_x: 150.0,
        moved,
        yarn_allowed,
        texts: &texts,
        icons: &icons,
    };
    let mut controls = Vec::new();
    let mut height = 0.0;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let outcome = table(ui, &view, &mut None);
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
    let (_, _, shapes) = board_shapes(&board_of(Vec::new()), false, false);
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
    let state = Board {
        health: "des événements ont été perdus pendant l'arrêt · aucune erreur".into(),
        ..board_of(Vec::new())
    };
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
    let row = |seen| {
        board_of(vec![SessionLine {
            label: "Fini".into(),
            ..line("s1", "Billing API", SessionState::Done, seen)
        }])
    };
    let (seen, unseen) = (row(true), row(false));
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
    let (controls, _) = board("fr", true, true, &[], None);
    for label in ["Laser", "Pelote"] {
        assert!(
            controls.iter().any(|(known, _)| known == label),
            "{label} in {controls:?}"
        );
    }
}

#[test]
fn the_yarn_entry_does_nothing_while_a_bubble_waits() {
    let (_, allowed) = board("fr", true, true, &[], Some("Pelote"));
    assert!(allowed.contains(&Action::Yarn), "{allowed:?}");
    let (_, refused) = board("fr", false, true, &[], Some("Pelote"));
    assert!(!refused.contains(&Action::Yarn), "{refused:?}");
}

#[test]
fn every_tile_does_what_it_says() {
    let (_, laser) = board("fr", true, true, &[], Some("Laser"));
    assert!(laser.contains(&Action::Play), "{laser:?}");
    let (_, corner) = board("fr", true, true, &[], Some("Son coin"));
    assert!(corner.contains(&Action::ResetHome), "{corner:?}");
}

#[test]
fn its_corner_does_nothing_when_the_cat_is_home() {
    let (controls, home) = board("fr", true, false, &[], Some("Son coin"));
    assert!(
        controls.iter().any(|(known, _)| known == "Son coin"),
        "the tile stays: {controls:?}"
    );
    assert!(!home.contains(&Action::ResetHome), "{home:?}");
}

#[test]
fn all_seen_sits_in_the_header_only_when_something_is_unseen() {
    let (quiet, _) = board("fr", true, true, &[], None);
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
            (rect.width() - ROUND).abs() < 0.5 && (rect.height() - ROUND).abs() < 0.5,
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
    for language in languages::ALL.map(|language| language.code) {
        let (controls, _) = board(language, true, true, &waiting(), None);
        assert!(controls.len() >= 7, "{language}: {controls:?}");
        for (label, rect) in &controls {
            assert!(
                rect.right() <= SIDE + PANEL_WIDTH,
                "{language}: {label} ends at {}",
                rect.right()
            );
        }
    }
}

fn quota_view(five_hour: Option<f64>, seven_day: Option<f64>) -> QuotaView {
    let read = |pct: Option<f64>| {
        pct.map(|pct| QuotaLine {
            pct,
            resets_at: None,
            stale: false,
            at: Millis(0),
        })
    };
    QuotaView {
        five_hour: read(five_hour),
        seven_day: read(seven_day),
    }
}

#[test]
fn the_quota_line_takes_a_plain_dash() {
    let said = |language, five_hour, seven_day| {
        quota_line(&Texts::new(language), &quota_view(five_hour, seven_day))
    };
    assert_eq!(
        said("fr", Some(8.0), Some(78.0)).as_deref(),
        Some("Quota - 5 h : 8 % · 7 j : 78 %")
    );
    assert_eq!(
        said("en", Some(8.0), None).as_deref(),
        Some("Quota - 5h: 8%")
    );
    assert_eq!(
        said("ja", None, Some(78.4)).as_deref(),
        Some("利用枠 - 7日：78%")
    );
    assert_eq!(said("fr", None, None), None);
}

#[test]
fn a_quota_that_is_not_a_number_is_left_out() {
    let said =
        |five_hour, seven_day| quota_line(&Texts::new("en"), &quota_view(five_hour, seven_day));
    for wrong in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            said(Some(wrong), Some(78.0)).as_deref(),
            Some("Quota - 7d: 78%"),
            "{wrong}"
        );
        assert_eq!(
            said(Some(8.0), Some(wrong)).as_deref(),
            Some("Quota - 5h: 8%"),
            "{wrong}"
        );
        assert_eq!(said(Some(wrong), Some(wrong)), None, "{wrong}");
    }
    assert_eq!(
        said(Some(-0.0), None).as_deref(),
        Some("Quota - 5h: 0%"),
        "no minus sign on nothing"
    );
}

fn session(id: &str, state: SessionState, seen: bool) -> SessionLine {
    line(id, id, state, seen)
}

fn board_drawn(state: Option<&Board>) -> (Vec<(String, egui::Rect)>, Vec<egui::Shape>) {
    let texts = Texts::new("fr");
    let (controls, shapes, _) = shapes_of(|ui, icons| {
        let view = TableView {
            board: state,
            tail_x: 150.0,
            moved: true,
            yarn_allowed: true,
            texts: &texts,
            icons,
        };
        table(ui, &view, &mut None).controls
    });
    (controls, shapes)
}

#[test]
fn a_long_board_shows_eight_rows_and_counts_the_others() {
    for (count, others) in [
        (8, Vec::new()),
        (9, vec![written("… et 1 autre", 12.0, MUTED)]),
        (10, vec![written("… et 2 autres", 12.0, MUTED)]),
    ] {
        let sessions =
            (0..count).map(|index| session(&format!("s{index}"), SessionState::Done, true));
        let state = board_of(Vec::from_iter(sessions));
        let (controls, shapes) = board_drawn(Some(&state));
        let mut rows: Vec<_> = controls.into_iter().map(|(label, _)| label).collect();
        rows.retain(|label| label.starts_with("row "));
        let first = Vec::from_iter((0..8).map(|index| format!("row s{index}")));
        assert_eq!(rows, first, "{count} sessions");
        let mut told = texts_in(&shapes);
        told.retain(|line| line.text.starts_with('…'));
        assert_eq!(told, others, "{count} sessions");
    }
}

#[test]
fn each_state_of_a_session_has_its_colour_and_its_pill() {
    let read = LIGHT.edge;
    for (state, color, waits) in [
        (SessionState::Permission, URGENT, true),
        (SessionState::Question, URGENT, true),
        (SessionState::Failed, URGENT, true),
        (SessionState::Done, INFO, true),
        (SessionState::Busy, CALM, false),
        (SessionState::Idle, MUTED, false),
    ] {
        for seen in [false, true] {
            let name = format!("{state:?}, seen {seen}");
            let (_, shapes) = board_drawn(Some(&board_of(vec![session("s1", state, seen)])));
            let dots = shapes.iter().filter_map(|shape| match shape {
                egui::Shape::Circle(dot) if dot.radius < 5.0 => Some(dot.fill),
                _ => None,
            });
            assert_eq!(
                Vec::from_iter(dots),
                [if seen { read } else { color }],
                "{name}"
            );
            let texts = texts_in(&shapes);
            for pill in ["Vu", "Tout vu"] {
                let drawn = texts.iter().any(|line| line.text == pill);
                assert_eq!(drawn, waits && !seen, "« {pill} », {name}");
            }
        }
    }
}

#[test]
fn each_seen_pill_is_that_of_its_row() {
    let ids = ["s1", "s2", "s3"];
    let rows = ids.map(|id| session(id, SessionState::Done, id == "s2"));
    let state = board_of(Vec::from(rows));
    let (_, shapes) = board_drawn(Some(&state));
    let pills = shapes.iter().filter_map(|shape| match shape {
        egui::Shape::Text(text) if text.galley.text() == "Vu" => {
            Some(text.visual_bounding_rect().center())
        }
        _ => None,
    });
    let pills = Vec::from_iter(pills);
    assert_eq!(pills.len(), 2, "two rows are not seen");
    for (spot, id) in pills.into_iter().zip(["s1", "s3"]) {
        let click = [true, false].map(|down| press(egui::PointerButton::Primary, spot, down));
        let frames = drive("fr", &state, &mut None, click.into());
        let told = Vec::from_iter(frames.into_iter().flat_map(|frame| frame.actions));
        let session_id = id.into();
        assert_eq!(told, [Action::Seen { session_id }], "« Vu » of {id}");
    }
}

#[test]
fn the_board_says_all_it_knows() {
    let texts = Texts::new("fr");
    let said = |key: &str, size, color| written(&texts.get(key), size, color);
    let two_windows = quota_view(Some(8.0), Some(78.0));
    let quota = quota_line(&texts, &two_windows).unwrap();
    let title = said("table.title", 12.5, MUTED);
    let tiles = ["table.laser", "table.ball", "table.corner"].map(|key| said(key, 12.0, INK));
    let mut full = board_of(vec![session("shop", SessionState::Busy, false)]);
    full.view.quota = two_windows;
    full.health = "deux événements perdus · aucune erreur".into();
    let mut wanted = vec![
        title.clone(),
        written("shop", 13.5, INK),
        written("busy · 12 s", 12.0, MUTED),
        written(&quota, 12.0, MUTED),
    ];
    wanted.extend(tiles.clone());
    wanted.push(written("deux événements perdus", 10.5, MUTED));
    wanted.push(written("aucune erreur", 10.5, MUTED));
    assert_eq!(
        texts_in(&board_drawn(Some(&full)).1),
        wanted,
        "a full board"
    );

    let mut wanted = vec![title, said("table.empty", 14.0, INK)];
    wanted.extend(tiles);
    let empty = board_of(Vec::new());
    assert_eq!(
        texts_in(&board_drawn(Some(&empty)).1),
        wanted,
        "an empty board"
    );
    assert_eq!(
        texts_in(&board_drawn(None).1),
        wanted,
        "before the first board"
    );
}
