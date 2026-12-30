use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::conductor::ViewPrefs;
use pacha_core::languages;
use pacha_desk::error::DeskError;
use pacha_puppet::builtin;
use pacha_puppet::cat::Pattern;
use pacha_puppet::coat::Coats;

use super::prefs::prefs;
use super::press;
use crate::stage::panel::{PANEL_WIDTH, startup_note};
use crate::stage::prefs::Prefs;
use crate::stage::settings::{
    CLAUDE_MASCOT, CLOSE_CHOICES, PageView, close_index, close_label, close_step, mascot_pixmap,
    settings,
};
use crate::stage::theme::Theme;
use crate::stage::widgets::{SIDE, icon_scale, panel_icons};

fn hooked() -> ViewPrefs {
    ViewPrefs {
        hooked: Some(true),
        ..prefs()
    }
}

fn outdated() -> ViewPrefs {
    ViewPrefs {
        outdated: true,
        ..hooked()
    }
}

fn page(prefs: &ViewPrefs) -> PageView {
    let coats = Coats::parse(builtin::COATS).unwrap();
    PageView {
        coats: Vec::new(),
        prefs: Prefs::from(prefs, &coats),
        volume: 50,
        startup_on: false,
        startup_note: None,
        version: "0.7.0",
        flags: Vec::new(),
        mascot: None,
    }
}

fn page_controls(view: &PageView) -> Vec<String> {
    page_rects(view)
        .into_iter()
        .map(|(label, _)| label)
        .collect()
}

fn page_rects(view: &PageView) -> Vec<(String, egui::Rect)> {
    let texts = Texts::new("fr");
    let ctx = super::context();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut rects = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        rects = settings(ui, view, 150.0, &texts, &icons).controls;
    });
    output.textures_delta.clear();
    rects
}

fn page_clicked(view: &PageView, label: &str) -> (Vec<bool>, Vec<Action>) {
    let texts = Texts::new("fr");
    let ctx = super::context();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut spot = egui::Pos2::ZERO;
    let (mut startup, mut actions) = (Vec::new(), Vec::new());
    for step in [None, Some(true), Some(false)] {
        let events = step.map_or_default(|down| press(egui::PointerButton::Primary, spot, down));
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let outcome = settings(ui, view, 150.0, &texts, &icons);
            let known = outcome.controls.iter().find(|(known, _)| known == label);
            spot = known.unwrap_or_else(|| panic!("no « {label} »")).1.center();
            startup.extend(outcome.startup);
            actions.extend(outcome.actions);
        });
        output.textures_delta.clear();
    }
    (startup, actions)
}

#[test]
fn the_startup_switch_asks_for_the_other_state() {
    for on in [false, true] {
        let mut view = page(&hooked());
        view.startup_on = on;
        let asked = page_clicked(&view, "Lancer à l'ouverture de session");
        assert_eq!(asked, (vec![!on], Vec::new()), "the switch, on: {on}");
    }
}

#[test]
fn claude_code_is_wired_by_the_only_button_of_its_state() {
    let texts = Texts::new("fr");
    let [hookup, update, hooked_label] =
        ["hookup", "update", "hooked"].map(|key| texts.get(&format!("settings.{key}")));
    for (hooked, outdated, label, wires) in [
        (Some(false), false, Some(&hookup), true),
        (Some(true), true, Some(&update), true),
        (Some(true), false, Some(&hooked_label), false),
        (None, false, None, false),
        (None, true, None, false),
    ] {
        let prefs = ViewPrefs {
            hooked,
            outdated,
            ..prefs()
        };
        let view = page(&prefs);
        let mut drawn = page_controls(&view);
        drawn.retain(|label| [&hookup, &update, &hooked_label].contains(&label));
        assert_eq!(drawn, Vec::from_iter(label.cloned()), "{prefs:?}");
        if let Some(label) = label {
            let wanted = if wires {
                vec![Action::Hookup]
            } else {
                Vec::new()
            };
            let told = page_clicked(&view, label);
            assert_eq!(told, (Vec::new(), wanted), "« {label} »");
        }
    }
}

#[test]
fn the_close_step_stays_within_the_choices() {
    assert_eq!(close_step(0, -1), 0);
    assert_eq!(close_step(0, 1), 1);
    assert_eq!(close_step(3, -1), 2);
    assert_eq!(
        close_step(CLOSE_CHOICES.len() - 1, 1),
        CLOSE_CHOICES.len() - 1
    );
}

#[test]
fn the_panel_icons_are_rendered_at_twice_their_drawn_size() {
    let ctx = super::context();
    let (mut handles, _) = panel_icons(&ctx, icon_scale(1.0)).expect("panel icons");
    let tail = Vec::from_iter(handles.drain(9..).map(|handle| handle.size()));
    assert_eq!(tail, [[80, 56]; 2], "the tail and its rim");
    assert!(
        handles.iter().all(|handle| handle.size() == [36, 36]),
        "{:?}",
        handles
            .iter()
            .map(eframe::egui::TextureHandle::size)
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_version_sits_at_the_bottom_right() {
    let rects = page_rects(&page(&hooked()));
    let version = rects
        .iter()
        .find(|(label, _)| label == "version 0.7.0")
        .map(|(_, rect)| *rect)
        .expect("version");
    let lowest = rects
        .iter()
        .filter(|(label, _)| label != "version 0.7.0")
        .map(|(_, rect)| rect.bottom())
        .fold(0.0, f32::max);
    assert!(
        version.top() >= lowest - 1.0,
        "{version:?} below every control ({lowest})"
    );
    assert!(
        version.right() > PANEL_WIDTH - 30.0 && version.left() > PANEL_WIDTH / 2.0,
        "{version:?} on the right"
    );
}

#[test]
fn the_back_button_mirrors_the_cross() {
    let rects = page_rects(&page(&hooked()));
    let find = |label: &str| {
        rects
            .iter()
            .find(|(known, _)| known == label)
            .map_or_else(|| panic!("{label} in {rects:?}"), |(_, rect)| *rect)
    };
    let (back, close) = (find("Retour"), find("Fermer"));
    assert!(
        (back.width() - 30.0).abs() < 0.5 && (back.height() - 30.0).abs() < 0.5,
        "{back:?}"
    );
    assert!((back.center().x - SIDE - 23.0).abs() < 0.5, "{back:?}");
    assert!(
        (back.center().y - close.center().y).abs() < 0.5,
        "{back:?} on the line of {close:?}"
    );
}

#[test]
fn the_settings_register_every_control() {
    let labels = page_controls(&page(&hooked()));
    for label in [
        "Lancer à l'ouverture de session",
        "Mode discret",
        "Sons",
        "Volume",
        "Plus court",
        "Plus long",
        "Branché sur Claude Code",
        "Retour",
    ] {
        assert!(
            labels.iter().any(|known| known == label),
            "{label} in {labels:?}"
        );
    }
    assert!(
        !labels.iter().any(|known| known == "Mettre à jour"),
        "{labels:?}"
    );
}

#[test]
fn an_outdated_wiring_shows_the_update_button() {
    let labels = page_controls(&page(&outdated()));
    assert!(
        labels.iter().any(|known| known == "Mettre à jour"),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|known| known == "Branché sur Claude Code"),
        "{labels:?}"
    );
}

#[test]
fn the_closing_steps() {
    assert_eq!(CLOSE_CHOICES.len(), 8);
    assert_eq!(CLOSE_CHOICES[0], Some(5000));
    assert_eq!(CLOSE_CHOICES[7], None);
    let (fr, en, ja) = (Texts::new("fr"), Texts::new("en"), Texts::new("ja"));
    assert_eq!(
        [
            close_label(&fr, Some(5000)),
            close_label(&fr, Some(60_000)),
            close_label(&fr, None)
        ],
        ["5 s", "1 min", "Jamais"]
    );
    assert_eq!(
        [
            close_label(&en, Some(30_000)),
            close_label(&en, Some(180_000)),
            close_label(&en, None)
        ],
        ["30 s", "3 min", "Never"]
    );
    assert_eq!(
        [
            close_label(&ja, Some(5000)),
            close_label(&ja, Some(120_000)),
            close_label(&ja, None)
        ],
        ["5秒", "2分", "しない"]
    );
    assert_eq!(close_index(Some(10_000)), 1);
    assert_eq!(close_index(None), 7);
    assert_eq!(close_index(Some(12_345)), 1, "a value off the steps: 10 s");
}

#[test]
fn a_startup_request_without_effect_is_said() {
    let fr = Texts::new("fr");
    assert_eq!(startup_note(&fr, true, true, None), None);
    assert_eq!(startup_note(&fr, false, false, None), None);
    assert_eq!(
        startup_note(&fr, true, false, Some(&DeskError::StartupRefused)).as_deref(),
        Some("the registry refused the startup entry")
    );
    let silent = startup_note(&Texts::new("fr"), true, false, None).expect("a note");
    assert!(silent.contains("pas pris"), "{silent}");
    let silent = startup_note(&Texts::new("en"), true, false, None).expect("a note");
    assert!(silent.contains("did not accept"), "{silent}");
}

#[test]
fn the_claude_code_character_follows_its_logo() {
    assert_eq!(
        CLAUDE_MASCOT.len(),
        5,
        "two character rows for the body, half a row for the legs"
    );
    assert!(
        CLAUDE_MASCOT.iter().all(|row| row.len() == 18),
        "nine characters of two pixels"
    );
    for row in CLAUDE_MASCOT {
        assert_eq!(
            row.chars().rev().collect::<String>().as_str(),
            row,
            "symmetric: {row}"
        );
    }
    let count = |mark: char| {
        CLAUDE_MASCOT
            .iter()
            .map(|row| row.chars().filter(|c| *c == mark).count())
            .sum::<usize>()
    };
    assert_eq!(count('o'), 2, "two eyes");
    assert_eq!(
        CLAUDE_MASCOT[4].chars().filter(|c| *c == '#').count(),
        4,
        "four legs"
    );
    assert_eq!(
        CLAUDE_MASCOT[2].chars().position(|c| c == '#'),
        Some(1),
        "the arms stick out of the body"
    );
}

#[test]
fn the_character_is_painted_without_seams() {
    let pixmap = mascot_pixmap(24).expect("painted");
    assert_eq!(pixmap.height(), 24);
    assert_eq!(pixmap.width(), 44, "18 columns of 2.4 pixels, rounded up");
    for x in 3..40 {
        let alpha = pixmap.pixel(x, 12).unwrap().alpha();
        assert!(alpha > 230, "seam at x = {x} (opacity {alpha})");
    }
    let eye = pixmap.pixel((5.5 * 2.4) as u32, 7).unwrap().demultiply();
    assert!(eye.red() < 120, "eye: {eye:?}");
    let body = pixmap.pixel(20, 7).unwrap().demultiply();
    assert!(body.red() > 180 && body.blue() < 120, "body: {body:?}");
}

#[test]
fn every_coat_pattern_and_theme_has_its_name_in_every_language() {
    let coats = Coats::parse(builtin::COATS).unwrap();
    for code in languages::ALL.map(|language| language.code) {
        let texts = Texts::new(code);
        for id in coats.names() {
            assert!(texts.has(&format!("coat.{id}")), "{code} coat.{id}");
        }
        for id in Pattern::ALL.map(Pattern::id) {
            assert!(texts.has(&format!("pattern.{id}")), "{code} pattern.{id}");
        }
        for id in Theme::ALL.map(Theme::id) {
            assert!(texts.has(&format!("theme.{id}")), "{code} theme.{id}");
        }
    }
}
