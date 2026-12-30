use crate::conductor::{PATHS, advance, boot, created, deliver, outputs};
use pacha_core::brain::{Output, WindowSettings};
use serde_json::{Map, json};

#[test]
fn the_window_settings_keep_what_the_window_reads() {
    let defaults = WindowSettings::read(&Map::new());
    assert_eq!(
        defaults,
        WindowSettings {
            height: 130.0,
            margin_right: 48.0,
            margin_bottom: 0.0,
            still: false,
        }
    );
    let odd = json!({"height": 1000, "marginRight": -5, "marginBottom": "x"});
    assert_eq!(
        WindowSettings::read(odd.as_object().expect("an object")),
        WindowSettings {
            height: 600.0,
            margin_right: 0.0,
            margin_bottom: 0.0,
            still: false,
        }
    );
    let other = json!({"height": "200", "marginRight": true, "marginBottom": null});
    assert_eq!(
        WindowSettings::read(other.as_object().expect("an object")),
        WindowSettings {
            height: 130.0,
            margin_right: 48.0,
            margin_bottom: 0.0,
            still: false,
        }
    );
    let still = json!({"life": "frozen"});
    assert_eq!(
        WindowSettings::read(still.as_object().expect("an object")),
        WindowSettings {
            still: true,
            ..defaults
        }
    );
    let low = json!({"height": 50, "marginBottom": -1});
    assert_eq!(
        WindowSettings::read(low.as_object().expect("an object")),
        WindowSettings {
            height: 80.0,
            ..defaults
        }
    );
    assert_eq!(
        json!(defaults).to_string(),
        r#"{"height":130,"marginRight":48,"marginBottom":0,"still":false}"#
    );
}

#[test]
fn the_window_gets_its_settings_typed() {
    let mut brain = boot(|world| world.put(&PATHS.user_settings, r#"{"height": 200}"#));
    let seen = outputs(&mut brain);
    assert_eq!(
        created(&seen).map(|creation| creation.settings),
        Some(WindowSettings {
            height: 200.0,
            margin_right: 48.0,
            margin_bottom: 0.0,
            still: false,
        })
    );
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", r#"{"marginRight": 10}"#);
    deliver(&mut brain);
    advance(&mut brain, 500);
    let seen = outputs(&mut brain);
    let sent: Vec<&Output> = seen
        .iter()
        .filter(|output| matches!(output, Output::Settings(_)))
        .collect();
    assert_eq!(
        sent,
        [&Output::Settings(WindowSettings {
            height: 130.0,
            margin_right: 10.0,
            margin_bottom: 0.0,
            still: false,
        })]
    );
    brain.stop(brain.host().time());
}
