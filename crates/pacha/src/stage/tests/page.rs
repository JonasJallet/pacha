use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::conductor::ViewPrefs;

use super::live::Live;
use super::panel::{after_a_click, does, open};
use super::samples::prefs;
use super::texts_in;

fn chosen() -> ViewPrefs {
    ViewPrefs {
        pattern: Some("plain".into()),
        sound: false,
        volume: 20.0,
        close_ms: Some(20_000.0),
        ..prefs("taupe")
    }
}

fn on() -> ViewPrefs {
    ViewPrefs {
        discreet: true,
        sound: true,
        ..chosen()
    }
}

#[test]
fn each_control_of_the_settings_does_one_thing() {
    let closing = |close_ms: Option<f64>| ViewPrefs {
        close_ms,
        ..chosen()
    };
    let mut live = Live::new();
    for (prefs, label, line) in [
        (chosen(), "Noir", r#"{"type":"coat","value":"black"}"#),
        (chosen(), "Taupe", ""),
        (chosen(), "Tigré", r#"{"type":"pattern","value":"tabby"}"#),
        (chosen(), "Uni", ""),
        (chosen(), "English", r#"{"type":"language","value":"en"}"#),
        (chosen(), "Français", r#"{"type":"language","value":"fr"}"#),
        (
            chosen(),
            "Mode discret",
            r#"{"type":"discreet","value":true}"#,
        ),
        (on(), "Mode discret", r#"{"type":"discreet","value":false}"#),
        (chosen(), "Sons", r#"{"type":"sound","value":true}"#),
        (on(), "Sons", r#"{"type":"sound","value":false}"#),
        (
            chosen(),
            "Plus court",
            r#"{"type":"closeMs","value":10000}"#,
        ),
        (chosen(), "Plus long", r#"{"type":"closeMs","value":30000}"#),
        (closing(Some(5000.0)), "Plus court", ""),
        (
            closing(Some(180_000.0)),
            "Plus long",
            r#"{"type":"closeMs","value":null}"#,
        ),
        (closing(None), "Plus long", ""),
        (chosen(), "Volume", r#"{"type":"volume","value":50}"#),
        (chosen(), "Sombre", r#"{"type":"theme","value":"dark"}"#),
        (chosen(), "Clair", ""),
        (
            chosen(),
            "Comme le système",
            r#"{"type":"theme","value":"auto"}"#,
        ),
        (chosen(), "Branché sur Claude Code", ""),
    ] {
        let name = format!("« {label} » with {prefs:?}");
        live.show(Output::Prefs(prefs));
        open(&mut live, "page");
        let lines: &[&str] = if line.is_empty() { &[] } else { &[line] };
        assert_eq!(
            after_a_click(&mut live, label),
            does(lines, "page"),
            "{name}"
        );
        let brain = match label {
            _ if line.is_empty() => vec![],
            "English" | "Français" => vec!["update", "applyPrefs", "update"],
            _ => vec!["applyPrefs", "update"],
        };
        assert_eq!(live.views(), brain, "{name}, what the brain sends");
        assert!(line.is_empty() || live.saved(line), "{name}, not saved");
    }
}

#[test]
fn every_closing_delay_of_the_page_is_saved() {
    let delays = [
        Some(5000),
        Some(10_000),
        Some(20_000),
        Some(30_000),
        Some(60_000),
        Some(120_000),
        Some(180_000),
        None,
    ];
    let mut live = Live::new();
    for (&shorter, &longer) in delays.iter().zip(delays.iter().skip(1)) {
        for (from, label, to) in [
            (shorter, "Plus long", longer),
            (longer, "Plus court", shorter),
        ] {
            live.show(Output::Prefs(ViewPrefs {
                close_ms: from.map(f64::from),
                ..chosen()
            }));
            open(&mut live, "page");
            let to = to.map_or_else(|| "null".to_string(), |delay: u32| delay.to_string());
            let gesture = format!(r#"{{"type":"closeMs","value":{to}}}"#);
            let told = after_a_click(&mut live, label);
            assert_eq!(told, does(&[&gesture], "page"), "« {label} » from {from:?}");
            assert!(live.saved(&gesture), "« {label} » from {from:?}, not saved");
        }
    }
}

#[test]
fn the_volume_is_tried_once_when_it_is_released() {
    let mut live = Live::new();
    live.show(Output::Prefs(chosen()));
    open(&mut live, "page");
    live.touch("Volume", true);
    let further = live.control("Volume") + egui::vec2(16.0, 0.0);
    live.press_panel(further, false);
    let told = live.told(&["gesture: "]);
    let wanted = r#"gesture: {"type":"volume","value":80}"#;
    assert_eq!(told, [wanted], "« Volume » released further");
    assert_eq!(live.stage.voice.volume(), 80, "« Volume » released further");
    let draft = live.stage.volume_draft;
    assert_eq!(draft, None, "« Volume » released further");
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(
        live.stage.voice.heard(),
        [""; 0],
        "« Volume » without sounds"
    );

    live.show(Output::Prefs(on()));
    open(&mut live, "page");
    live.notes();
    live.touch("Volume", true);
    assert_eq!(live.stage.volume_draft, Some(50), "« Volume » held");
    let told = live.told(&["gesture: ", "sound: "]);
    assert_eq!(told, [""; 0], "« Volume » held");
    live.touch("Volume", false);
    assert_eq!(live.stage.volume_draft, None, "« Volume » released");
    assert_eq!(live.stage.voice.volume(), 50, "« Volume » released");
    let told = live.told(&["sound: "]);
    assert_eq!(told.len(), 1, "« Volume » is heard once: {told:?}");
    assert!(told[0].starts_with("sound: mrrp at volume 50"), "{told:?}");
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(live.stage.voice.heard(), ["mrrp"], "« Volume »");
}

#[test]
fn the_page_loads_its_pictures_once() {
    let mut live = Live::new();
    open(&mut live, "board");
    let empty = live.stage.flag_textures.is_empty() && live.stage.mascot.is_none();
    assert!(empty, "the board needs no picture of the page");
    open(&mut live, "page");
    let pictures = |live: &Live| {
        let flags = live.stage.flag_textures.iter();
        let mut ids: Vec<_> = flags.map(|(.., flag)| flag.id()).collect();
        ids.extend(live.stage.mascot.as_ref().map(|(_, mascot)| mascot.id()));
        ids
    };
    let first = pictures(&live);
    assert_eq!(first.len(), 4, "three flags and the mascot");
    live.later(0.1);
    assert_eq!(pictures(&live), first, "loaded once");
}

fn on_the_right(live: &Live, label: &str) -> bool {
    let middle = live.control(label);
    let around = egui::Rect::from_center_size(middle, egui::vec2(80.0, 4.0));
    let places = live
        .panel_drawn
        .iter()
        .map(egui::Shape::visual_bounding_rect);
    let knob = places.filter(|place| around.contains(place.center()) && place.width() < 20.0);
    let knob = Vec::from_iter(knob.map(|place| place.center().x > middle.x));
    assert!(!knob.is_empty(), "nothing to slide on « {label} »");
    knob.iter().all(|right| *right)
}

#[test]
fn the_page_shows_what_the_stage_knows() {
    let mut live = Live::new();
    live.show(Output::Prefs(chosen()));
    for (on, volume, note) in [(false, None, None), (true, Some(90), Some("no right"))] {
        live.stage.startup_on = on;
        live.stage.volume_draft = volume;
        live.stage.startup_note = note.map(String::from);
        open(&mut live, "page");
        let said = texts_in(&live.panel_drawn);
        let noted = said.iter().any(|line| line.text == "no right");
        assert_eq!(noted, note.is_some(), "the note of the startup");
        let startup = on_the_right(&live, "Lancer à l'ouverture de session");
        assert_eq!(startup, on, "the switch of the startup");
        let loud = on_the_right(&live, "Volume");
        assert_eq!(loud, volume.is_some(), "« Volume » held at {volume:?}");
    }
}
