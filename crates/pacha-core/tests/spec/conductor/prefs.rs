use super::{
    A, PATHS, SETTINGS, act, advance, boot, count, created, deliver, hook, kinds, last_board,
    outputs, running,
};
use pacha_core::basics;
use pacha_core::brain::{Action, Brain, Output, WindowSettings};
use pacha_core::conductor::{Home, ViewPrefs};
use pacha_core::host::{ChangeKind, Level};
use pacha_core::memory::{Memory, Operation};
use pacha_core::time::Millis;
use serde_json::{Value, json};

fn settings_sent(outputs: &[Output]) -> Vec<&WindowSettings> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Settings(settings) => Some(settings),
            _ => None,
        })
        .collect()
}

fn prefs_sent(outputs: &[Output]) -> Vec<&ViewPrefs> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Prefs(prefs) => Some(prefs),
            _ => None,
        })
        .collect()
}

fn default_prefs() -> ViewPrefs {
    ViewPrefs {
        coat: None,
        pattern: None,
        theme: None,
        sound: true,
        volume: 50.0,
        close_ms: Some(10_000.0),
        language: "fr".to_owned(),
        hooked: None,
        outdated: false,
        discreet: false,
        language_shown: "fr".to_owned(),
        language_system: "fr".to_owned(),
    }
}

fn command(brain: &mut Brain<Memory>, name: &str, command: &str) {
    brain.host_mut().drop_file(
        &PATHS.events,
        &format!("command-{name}.json"),
        &json!({"pacha": command}).to_string(),
    );
    deliver(brain);
}

#[test]
fn settings_are_reloaded_live() {
    let mut brain = boot(|_| {});
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", r#"{"settleMs":150}"#);
    brain
        .host_mut()
        .emit(&PATHS.config, "unrelated.txt", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 500);
    let seen = outputs(&mut brain);
    let sent = settings_sent(&seen);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        brain.settings().expect("settings merged")["settleMs"],
        json!(150)
    );
    brain.stop(brain.host().time());
}

#[test]
fn quiet_and_discreet_modes_are_kept_in_the_preferences() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(
            A,
            "PermissionRequest",
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
        ),
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    act(&mut brain, Action::Quiet { value: true });
    act(&mut brain, Action::Discreet { value: true });
    assert_eq!(
        brain.host().text(&PATHS.prefs),
        Some(r#"{"quiet":true,"discreet":true}"#)
    );
    let seen = outputs(&mut brain);
    let state = &last_board(&seen).expect("a view").view;
    assert!(state.quiet);
    assert!(state.discreet);
    act(&mut brain, Action::Quiet { value: false });
    let seen = outputs(&mut brain);
    assert!(!last_board(&seen).expect("a view").view.quiet);
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["quiet"],
        json!(false)
    );
    brain.stop(brain.host().time());
}

#[test]
fn coat_pattern_sound_and_volume_are_kept_and_sent_back_to_the_view() {
    let mut brain = boot(|_| {});
    let seen = outputs(&mut brain);
    assert_eq!(created(&seen).expect("view built").prefs, default_prefs());
    act(
        &mut brain,
        Action::Coat {
            value: "ginger".to_owned(),
        },
    );
    act(
        &mut brain,
        Action::Pattern {
            value: "tabby".to_owned(),
        },
    );
    act(&mut brain, Action::Sound { value: false });
    act(&mut brain, Action::Volume { value: 30.0 });
    let prefs = brain.host().json(&PATHS.prefs).expect("prefs.json");
    assert_eq!(
        [
            &prefs["coat"],
            &prefs["pattern"],
            &prefs["sound"],
            &prefs["volume"]
        ],
        [&json!("ginger"), &json!("tabby"), &json!(false), &json!(30)]
    );
    let seen = outputs(&mut brain);
    let sent = prefs_sent(&seen);
    assert_eq!(sent.len(), 4, "one update per choice");
    assert_eq!(
        sent[3],
        &ViewPrefs {
            coat: Some("ginger".to_owned()),
            pattern: Some("tabby".to_owned()),
            sound: false,
            volume: 30.0,
            ..default_prefs()
        }
    );
    brain.stop(brain.host().time());
}

#[test]
fn the_theme_is_kept_and_only_auto_light_or_dark_is_accepted() {
    let mut brain = boot(|_| {});
    outputs(&mut brain);
    for value in ["dark", "light", "auto"] {
        act(
            &mut brain,
            Action::Theme {
                value: value.to_owned(),
            },
        );
        act(
            &mut brain,
            Action::Theme {
                value: "sepia".to_owned(),
            },
        );
        assert_eq!(
            brain.host().json(&PATHS.prefs).expect("prefs.json")["theme"],
            json!(value)
        );
        let seen = outputs(&mut brain);
        assert_eq!(
            prefs_sent(&seen),
            [&ViewPrefs {
                theme: Some(value.to_owned()),
                ..default_prefs()
            }]
        );
    }
    brain.stop(brain.host().time());
    let mut damaged = boot(|world| world.put(&PATHS.prefs, r#"{"theme":"sepia"}"#));
    let seen = outputs(&mut damaged);
    assert_eq!(created(&seen).expect("view built").prefs, default_prefs());
    damaged.stop(damaged.host().time());
}

#[test]
fn the_close_delay_is_kept_and_followed() {
    let mut brain = boot(|_| {});
    let seen = outputs(&mut brain);
    assert_eq!(
        created(&seen).expect("view built").prefs.close_ms,
        Some(10_000.0),
        "10 s at start"
    );
    act(
        &mut brain,
        Action::CloseMs {
            value: Some(5000.0),
        },
    );
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["closeMs"],
        json!(5000)
    );
    let seen = outputs(&mut brain);
    assert_eq!(
        prefs_sent(&seen).last().and_then(|prefs| prefs.close_ms),
        Some(5000.0)
    );
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "Stop", json!({"last_assistant_message": "Finished."})),
    );
    deliver(&mut brain);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    let shown = seen.iter().rev().find_map(|output| match output {
        Output::ShowBubble(bubble) => Some(bubble),
        _ => None,
    });
    let left = shown
        .and_then(|bubble| bubble.hide_at)
        .map(|hide_at| hide_at - brain.host().time());
    assert!(
        left.is_some_and(|left| left <= Millis(5000) && left > Millis(3000)),
        "{shown:?}"
    );
    brain.stop(brain.host().time());
}

#[test]
fn never_is_kept() {
    let mut first = boot(|_| {});
    act(&mut first, Action::CloseMs { value: None });
    assert_eq!(
        first.host().json(&PATHS.prefs).expect("prefs.json")["closeMs"],
        Value::Null
    );
    first.stop(first.host().time());
    let mut again = boot(|world| world.put(&PATHS.prefs, r#"{"closeMs":null}"#));
    let seen = outputs(&mut again);
    assert_eq!(created(&seen).expect("view built").prefs.close_ms, None);
    again.stop(again.host().time());
}

#[test]
fn a_damaged_delay_means_10_s() {
    for bad in ["7", r#""5 s""#, "12345", "-1"] {
        let mut brain = boot(|world| world.put(&PATHS.prefs, &format!(r#"{{"closeMs":{bad}}}"#)));
        let seen = outputs(&mut brain);
        assert_eq!(
            created(&seen).expect("view built").prefs.close_ms,
            Some(10_000.0),
            "{bad}"
        );
        brain.stop(brain.host().time());
    }
}

#[test]
fn an_invalid_choice_is_ignored() {
    let mut brain = boot(|world| world.put(&PATHS.prefs, r#"{"coat":"black"}"#));
    for action in [
        Action::Volume { value: 150.0 },
        Action::Volume { value: 12.5 },
        Action::Pattern {
            value: "../x".to_owned(),
        },
        Action::Coat {
            value: "A".to_owned(),
        },
        Action::CloseMs {
            value: Some(12_345.0),
        },
    ] {
        act(&mut brain, action);
    }
    let seen = outputs(&mut brain);
    assert_eq!(prefs_sent(&seen).len(), 0);
    assert_eq!(
        brain.host().json(&PATHS.prefs),
        Some(json!({"coat": "black"}))
    );
    brain.stop(brain.host().time());
}

#[test]
fn damaged_preferences_give_the_defaults() {
    let mut brain = boot(|world| {
        world.put(
            &PATHS.prefs,
            r#"{"coat":42,"pattern":"../x","volume":"loud","sound":null}"#,
        );
    });
    let seen = outputs(&mut brain);
    assert_eq!(created(&seen).expect("view built").prefs, default_prefs());
    brain.stop(brain.host().time());
}

#[test]
fn a_volume_chosen_in_the_window_is_saved() {
    let mut brain = boot(|_| {});
    outputs(&mut brain);
    act(&mut brain, Action::Volume { value: 20.0 });
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["volume"],
        json!(20)
    );
    assert_eq!(running(&brain).1, 0);
    let seen = outputs(&mut brain);
    assert_eq!(prefs_sent(&seen).len(), 1);
    brain.stop(brain.host().time());
}

#[test]
fn the_cat_position_is_kept_then_forgotten_on_request() {
    let mut brain = boot(|_| {});
    act(
        &mut brain,
        Action::Home {
            screen: None,
            fraction: 0.4,
        },
    );
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["home"],
        json!({"screen": null, "fraction": 0.4})
    );
    act(&mut brain, Action::ResetHome);
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["home"],
        Value::Null
    );
    let seen = outputs(&mut brain);
    assert!(seen.contains(&Output::ResetHome));
    brain.stop(brain.host().time());
}

#[test]
fn the_position_remembers_its_screen() {
    let mut first = boot(|_| {});
    act(
        &mut first,
        Action::Home {
            screen: Some("DP-1".to_owned()),
            fraction: 0.4,
        },
    );
    assert_eq!(
        first.host().json(&PATHS.prefs).expect("prefs.json")["home"],
        json!({"screen": "DP-1", "fraction": 0.4})
    );
    first.stop(first.host().time());
    let mut second = boot(|world| {
        world.put(&PATHS.prefs, r#"{"home":{"screen":"DP-1","fraction":0.4}}"#);
    });
    let seen = outputs(&mut second);
    assert_eq!(
        created(&seen).expect("view built").home,
        Some(Home {
            screen: Some("DP-1".to_owned()),
            fraction: 0.4
        })
    );
    second.stop(second.host().time());
}

#[test]
fn a_damaged_position_means_null_and_is_not_saved() {
    let long = "x".repeat(65);
    for broken in [
        json!({"screen": 3, "fraction": 0.5}),
        json!({"screen": "DP-1", "fraction": 2}),
        json!({"screen": long, "fraction": 0.5}),
        json!("x"),
        json!(-0.5),
    ] {
        let prefs = json!({ "home": broken }).to_string();
        let mut brain = boot(|world| world.put(&PATHS.prefs, &prefs));
        let seen = outputs(&mut brain);
        assert_eq!(created(&seen).expect("view built").home, None, "{broken}");
        brain.stop(brain.host().time());
    }
    let mut brain = boot(|_| {});
    act(
        &mut brain,
        Action::Home {
            screen: Some("DP-1".to_owned()),
            fraction: 2.0,
        },
    );
    act(
        &mut brain,
        Action::Home {
            screen: Some(long),
            fraction: 0.5,
        },
    );
    let home = brain
        .host()
        .json(&PATHS.prefs)
        .and_then(|prefs| prefs.get("home").cloned())
        .unwrap_or(Value::Null);
    assert_eq!(home, Value::Null);
    brain.stop(brain.host().time());
}

#[test]
fn the_home_command_sends_the_cat_back_to_its_spot() {
    let mut brain = boot(|world| world.put(&PATHS.prefs, r#"{"home":0.3}"#));
    let seen = outputs(&mut brain);
    assert_eq!(
        created(&seen).expect("view built").home,
        Some(Home {
            screen: None,
            fraction: 0.3
        })
    );
    command(&mut brain, "1", "home");
    let seen = outputs(&mut brain);
    assert!(seen.contains(&Output::ResetHome), "{seen:?}");
    assert_eq!(
        brain.host().json(&PATHS.prefs).expect("prefs.json")["home"],
        Value::Null
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn play_and_pet_gestures_are_passed_on() {
    let mut brain = boot(|_| {});
    act(&mut brain, Action::Play);
    let mut seen = outputs(&mut brain);
    assert!(seen.contains(&Output::StartPlay));
    act(&mut brain, Action::Pet);
    advance(&mut brain, 100);
    seen.extend(outputs(&mut brain));
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "neither a score nor a kind word"
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn the_yarn_action_and_the_yarn_command_ask_the_view_to_start_the_yarn_game() {
    let mut brain = boot(|_| {});
    act(&mut brain, Action::Yarn);
    let mut seen = outputs(&mut brain);
    assert_eq!(count(&seen, &Output::StartYarn), 1, "from the board");
    command(&mut brain, "1", "yarn");
    advance(&mut brain, 100);
    seen.extend(outputs(&mut brain));
    assert_eq!(count(&seen, &Output::StartYarn), 2, "from the command line");
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn neither_starts_the_yarn_game_while_a_bubble_is_shown() {
    let mut brain = boot(|_| {});
    command(&mut brain, "1", "test");
    advance(&mut brain, 100);
    let mut seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["test"]);
    act(&mut brain, Action::Yarn);
    command(&mut brain, "2", "yarn");
    advance(&mut brain, 100);
    seen.extend(outputs(&mut brain));
    assert!(!seen.contains(&Output::StartYarn), "{seen:?}");
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn the_health_report_says_whether_a_bubble_is_shown() {
    let mut brain = boot(|_| {});
    command(&mut brain, "1", "dump");
    advance(&mut brain, 100);
    assert_eq!(
        brain.host().json(&PATHS.health).expect("health.json")["bubble"],
        json!(false)
    );
    command(&mut brain, "2", "test");
    advance(&mut brain, 100);
    command(&mut brain, "3", "dump");
    advance(&mut brain, 100);
    assert_eq!(
        brain.host().json(&PATHS.health).expect("health.json")["bubble"],
        json!(true)
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_settings_reload_that_reads_badly_keeps_what_was_known() {
    let personal = r#"{"size":144,"settleMs":150}"#;
    let mut brain = boot(|world| world.put(&PATHS.user_settings, personal));
    let seen = outputs(&mut brain);
    assert!(created(&seen).is_some(), "view built");
    let settings = brain.settings().expect("settings merged");
    assert_eq!(
        [&settings["size"], &settings["settleMs"]],
        [&json!(144), &json!(150)]
    );
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", "{broken");
    deliver(&mut brain);
    advance(&mut brain, 500);
    let seen = outputs(&mut brain);
    assert_eq!(settings_sent(&seen).len(), 1);
    let settings = brain.settings().expect("settings merged");
    assert_eq!(
        [&settings["size"], &settings["settleMs"]],
        [&json!(128), &json!(700)]
    );
    assert_eq!(
        basics::stringify(&Value::Object(settings.clone())),
        basics::stringify(&basics::parse(SETTINGS).expect("shipped settings")),
        "the shipped settings"
    );
    assert_eq!(running(&brain).1, 0);
    assert!(
        !brain
            .host()
            .logs()
            .iter()
            .any(|(level, _)| *level == Level::Warn),
        "no warning"
    );
    brain
        .host_mut()
        .fail(Operation::ReadBounded, &PATHS.user_settings);
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", personal);
    deliver(&mut brain);
    advance(&mut brain, 500);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 1);
    assert_eq!(
        last_error.as_deref(),
        Some("simulated failure: readBounded /config/pacha/settings.json")
    );
    brain.host_mut().heal();
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(
            A,
            "PermissionRequest",
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
        ),
    );
    deliver(&mut brain);
    advance(&mut brain, 600);
    let mut seen = outputs(&mut brain);
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "the previous settle delay, 700 ms, still holds"
    );
    advance(&mut brain, 200);
    seen.extend(outputs(&mut brain));
    assert_eq!(kinds(&seen), ["permission"]);
    assert_eq!(settings_sent(&seen).len(), 0, "no settings sent");
    assert_eq!(running(&brain).1, 1);
    brain.stop(brain.host().time());
}
