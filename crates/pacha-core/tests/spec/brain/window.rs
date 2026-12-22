use super::{RUN_CAT, START, fresh};
use crate::conductor::{PATHS, advance, boot, created, deliver, last_board, outputs};
use pacha_core::brain::{Brain, Call, Input, Output, WindowSettings};
use pacha_core::director::Gesture;
use pacha_core::engine::Effect;
use serde_json::{Map, Value, json};

fn data(call: &Call) -> Option<&Value> {
    match call {
        Call::View { data, .. } => data.as_ref(),
        Call::Cat(_) | Call::Stopped => None,
    }
}

#[test]
fn the_window_settings_keep_what_the_window_reads() {
    let defaults = WindowSettings::read(&Map::new());
    assert_eq!(
        defaults,
        WindowSettings {
            height: 130.0,
            margin_right: 48.0,
            margin_bottom: 0.0
        }
    );
    let odd = json!({"height": 1000, "marginRight": -5, "marginBottom": "x"});
    assert_eq!(
        WindowSettings::read(odd.as_object().expect("an object")),
        WindowSettings {
            height: 600.0,
            margin_right: 0.0,
            margin_bottom: 0.0
        }
    );
    let other = json!({"height": "200", "marginRight": true, "marginBottom": null});
    assert_eq!(
        WindowSettings::read(other.as_object().expect("an object")),
        WindowSettings {
            height: 130.0,
            margin_right: 48.0,
            margin_bottom: 0.0
        }
    );
    let low = json!({"height": 50});
    assert_eq!(
        WindowSettings::read(low.as_object().expect("an object")),
        WindowSettings {
            height: 80.0,
            ..defaults
        }
    );
    assert_eq!(
        json!(defaults).to_string(),
        r#"{"height":130,"marginRight":48,"marginBottom":0}"#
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
            margin_bottom: 0.0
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
            margin_bottom: 0.0
        })]
    );
    brain.stop(brain.host().time());
}

#[test]
fn every_output_becomes_the_view_call_host_js_made() {
    assert_eq!(
        Output::HideBubble(7).into_call(),
        Call::View {
            method: "hideBubble",
            data: Some(json!(7))
        }
    );
    for (output, method) in [
        (Output::StartPlay, "startPlay"),
        (Output::StartYarn, "startYarn"),
        (Output::ResetHome, "resetHome"),
        (Output::Destroy, "destroy"),
    ] {
        assert_eq!(output.into_call(), Call::View { method, data: None });
    }
    let window = WindowSettings {
        height: 200.0,
        margin_right: 10.0,
        margin_bottom: 4.5,
    };
    assert_eq!(
        Output::Settings(window).into_call(),
        Call::View {
            method: "applySettings",
            data: Some(json!({"height": 200, "marginRight": 10, "marginBottom": 4.5}))
        }
    );
    assert_eq!(Output::Stopped.into_call(), Call::Stopped);

    let mut brain = Brain::start(fresh(), RUN_CAT.clone(), "test", START);
    advance(&mut brain, 1500);
    brain.handle(Input::Gesture(Gesture::Pet), brain.host().time());
    let seen = outputs(&mut brain);

    let creation = created(&seen).cloned().expect("the view built");
    let call = Output::Create(creation.clone()).into_call();
    let keys: Vec<&str> = data(&call)
        .and_then(Value::as_object)
        .map_or_else(Vec::new, |data| data.keys().map(String::as_str).collect());
    assert_eq!(keys, ["settings", "safe", "home", "prefs"]);
    assert_eq!(
        call,
        Call::View {
            method: "create",
            data: Some(json!({
                "settings": {"height": 130, "marginRight": 48, "marginBottom": 0},
                "safe": false,
                "home": null,
                "prefs": creation.prefs,
            }))
        }
    );
    assert_eq!(
        Output::Prefs(creation.prefs.clone()).into_call(),
        Call::View {
            method: "applyPrefs",
            data: Some(json!(creation.prefs))
        }
    );

    let board = last_board(&seen).cloned().expect("a board");
    assert_eq!(
        Output::View(board.clone()).into_call(),
        Call::View {
            method: "update",
            data: Some(json!(board))
        }
    );

    let bubble = seen
        .iter()
        .find_map(|output| match output {
            Output::ShowBubble(bubble) => Some(bubble.clone()),
            _ => None,
        })
        .expect("the hello bubble");
    let call = Output::ShowBubble(bubble.clone()).into_call();
    let first = data(&call)
        .and_then(Value::as_object)
        .and_then(|data| data.iter().next());
    assert_eq!(first, Some((&"type".to_owned(), &json!("bubble"))));
    assert_eq!(
        call,
        Call::View {
            method: "showBubble",
            data: Some(json!(Effect::Bubble(bubble)))
        }
    );

    let command = seen
        .iter()
        .find_map(|output| match output {
            Output::Cat(command) => Some(command.clone()),
            _ => None,
        })
        .expect("a command for the cat");
    assert_eq!(
        Output::Cat(command.clone()).into_call(),
        Call::Cat(json!(command))
    );
    brain.stop(brain.host().time());
}
