use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::conductor::ViewPrefs;

use super::live::Live;
use super::panel::open;
use super::samples::{card, prefs, waiting_board};
use super::texts_in;
use crate::stage::theme::{DARK, LIGHT, Palette, SEEN_DARK, SEEN_LIGHT, Theme, UNKNOWN};

fn light_of(color: egui::Color32) -> f32 {
    let [red, green, blue, _] = egui::Rgba::from(color).to_array();
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn contrast(one: egui::Color32, other: egui::Color32) -> f32 {
    let (one, other) = (light_of(one), light_of(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[test]
fn every_text_stands_out_on_its_ground_in_both_themes() {
    for (palette, theme) in [(&LIGHT, "light"), (&DARK, "dark")] {
        for (text, ground, name) in [
            (palette.ink, palette.paper, "a text"),
            (palette.ink, palette.field, "a text in a field"),
            (palette.ink, palette.field_over, "a text under the pointer"),
            (palette.ink, palette.row, "a row under the pointer"),
            (palette.muted, palette.paper, "a note"),
            (palette.muted, palette.field, "a note in a field"),
            (palette.on_go, palette.go, "the first button"),
            (palette.on_go, palette.go_over, "the first button, pointed"),
            (palette.removed, palette.field, "a removed line"),
            (palette.removed, palette.removed_fill, "a refusal"),
            (palette.added, palette.field, "an added line"),
            (palette.added, palette.added_fill, "a success"),
        ] {
            let found = contrast(text, ground);
            assert!(found >= 4.5, "{name}, {theme}: {found:.2}");
        }
        for (mark, name) in [
            (palette.urgent, "what is urgent"),
            (palette.info, "what is done"),
            (palette.calm, "what goes on"),
        ] {
            let found = contrast(mark, palette.paper);
            assert!(found >= 3.0, "{name}, {theme}: {found:.2}");
        }
    }
    let white = egui::Color32::WHITE;
    for color in [LIGHT.urgent, LIGHT.info] {
        assert!(contrast(white, color) >= 3.0, "the number of the badge");
    }
}

#[test]
fn a_theme_is_kept_by_its_name() {
    for theme in Theme::ALL {
        assert_eq!(Theme::named(theme.id()), Some(theme));
    }
    assert_eq!(Theme::named("sepia"), None);
    for (theme, system, dark) in [
        (Theme::Light, Some(true), false),
        (Theme::Dark, Some(false), true),
        (Theme::System, Some(true), true),
        (Theme::System, Some(false), false),
        (Theme::System, None, false),
    ] {
        assert_eq!(theme.is_dark(system), dark, "{theme:?}, {system:?}");
    }
}

fn grounds(shapes: &[egui::Shape], found: &mut Vec<egui::Color32>) {
    for shape in shapes {
        match shape {
            egui::Shape::Rect(rect) => found.push(rect.fill),
            egui::Shape::Vec(shapes) => grounds(shapes, found),
            _ => {}
        }
    }
}

fn is_dressed_in(live: &Live, palette: &Palette, other: &Palette, name: &str) {
    let mut fills = Vec::new();
    grounds(&live.panel_drawn, &mut fills);
    assert!(fills.contains(&palette.paper), "{name}: {fills:?}");
    for wrong in [other.paper, other.field] {
        assert!(!fills.contains(&wrong), "{name}: {wrong:?}");
    }
    let texts = texts_in(&live.panel_drawn);
    assert!(!texts.is_empty(), "{name}");
    let own = [
        palette.ink,
        palette.muted,
        palette.on_go,
        palette.soft,
        palette.added,
    ];
    for text in texts.iter().filter(|text| text.color.is_opaque()) {
        assert!(own.contains(&text.color), "{name}: {text:?}");
    }
}

#[test]
fn the_bubble_the_board_and_the_page_take_the_chosen_theme() {
    let mut live = Live::new();
    live.show(Output::View(waiting_board()));
    live.show(Output::ShowBubble(card(1)));
    for (chosen, palette, other) in [
        ("dark", &DARK, &LIGHT),
        ("light", &LIGHT, &DARK),
        ("dark", &DARK, &LIGHT),
    ] {
        live.show(Output::Prefs(ViewPrefs {
            theme: Some(chosen.into()),
            ..prefs("taupe")
        }));
        for what in ["bubble", "board", "page"] {
            open(&mut live, what);
            is_dressed_in(&live, palette, other, &format!("{what}, {chosen}"));
        }
    }
}

#[test]
fn the_theme_of_the_system_is_followed_when_asked() {
    let mut live = Live::new();
    let ctx = live.ctx.clone();
    live.stage.prefs.theme = Theme::System;
    for (seen, wanted) in [
        (UNKNOWN, egui::Theme::Light),
        (SEEN_DARK, egui::Theme::Dark),
        (SEEN_LIGHT, egui::Theme::Light),
    ] {
        live.stage.system.seen.store(seen, Ordering::Relaxed);
        live.stage.dress_the_panel(&ctx, false);
        assert_eq!(ctx.theme(), wanted, "{seen}");
    }
    live.stage.system.seen.store(SEEN_DARK, Ordering::Relaxed);
    live.stage.prefs.theme = Theme::Light;
    live.stage.dress_the_panel(&ctx, false);
    assert_eq!(ctx.theme(), egui::Theme::Light, "chosen by hand");
}

#[test]
fn the_system_is_asked_as_soon_as_its_theme_is_chosen() {
    let mut live = Live::new();
    live.stage.system.prefers_dark = || Some(true);
    let wearing = |theme: &str| {
        Output::Prefs(ViewPrefs {
            theme: Some(theme.into()),
            ..prefs("en")
        })
    };
    let seen = |live: &Live| live.stage.system.seen.load(Ordering::Relaxed);
    live.show(wearing("light"));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(seen(&live), UNKNOWN, "nobody needs it");
    live.show(wearing("auto"));
    let started = Instant::now();
    while seen(&live) != SEEN_DARK {
        assert!(started.elapsed().as_secs() < 5, "the system is not asked");
        std::thread::sleep(Duration::from_millis(5));
    }
}
