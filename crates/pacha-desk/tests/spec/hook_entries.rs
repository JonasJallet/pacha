#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a failed step fails the test"
)]

use std::path::PathBuf;

use pacha_desk::setup::{EVENTS, Wiring, install, is_ours, wiring};
use serde_json::json;

use crate::home::{Home, ours};

fn old_wiring() -> String {
    let old = json!({"type": "command", "command": "'/opt/my tools/pacha' hook", "async": true});
    let mut hooks = serde_json::Map::new();
    for event in EVENTS {
        hooks.insert(event.to_string(), json!([{"hooks": [old.clone()]}]));
    }
    hooks["PermissionRequest"].as_array_mut().unwrap().insert(
        0,
        json!({"hooks": [{"type": "command", "command": "notify-send ask"}]}),
    );
    json!({"hooks": hooks}).to_string()
}

#[test]
fn install_makes_the_permission_hook_wait() {
    let home = Home::new();
    home.write("{}");
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    let permission = &settings["hooks"]["PermissionRequest"][0]["hooks"][0];
    assert!(permission.get("async").is_none(), "{permission}");
    assert_eq!(permission["timeout"], 600);
    assert!(
        permission["command"]
            .as_str()
            .unwrap()
            .ends_with("pacha' hook --wait"),
        "{permission}"
    );
    assert!(is_ours(permission));
    for event in EVENTS.iter().filter(|event| **event != "PermissionRequest") {
        assert_eq!(
            settings["hooks"][*event][0]["hooks"][0]["async"], true,
            "{event}"
        );
    }
}

#[test]
fn on_windows_the_waiting_hook_runs_without_a_shell() {
    let home = Home::new();
    home.write("{}");
    let mut setup = home.setup();
    setup.windows = true;
    setup.exe = PathBuf::from(r"C:\Users\Some User\AppData\Local\pacha\pacha.exe");
    install(&setup, false).unwrap();
    let hook = &home.read()["hooks"]["PermissionRequest"][0]["hooks"][0];
    assert_eq!(hook["args"], json!(["hook", "--wait"]));
    assert!(is_ours(hook));
    assert!(hook.get("async").is_none(), "{hook}");
    assert_eq!(hook["timeout"], 600);
    assert_eq!(wiring(&setup.settings), Wiring::Hooked);
}

#[test]
fn an_old_wiring_is_outdated() {
    let home = Home::new();
    let settings = home.0.join(".claude/settings.json");
    home.write(&old_wiring());
    assert_eq!(wiring(&settings), Wiring::Outdated);
    install(&home.setup(), false).unwrap();
    assert_eq!(wiring(&settings), Wiring::Hooked);

    let wired = home.read();
    for (key, value) in [
        ("timeout", json!(60)),
        ("async", json!(true)),
        ("command", json!("'/opt/my tools/pacha' hook")),
    ] {
        let mut changed = wired.clone();
        changed["hooks"]["PermissionRequest"][1]["hooks"][0][key] = value;
        home.write(&changed.to_string());
        assert_eq!(wiring(&settings), Wiring::Outdated, "{key}");
    }
}

#[test]
fn installing_over_an_old_wiring_replaces_our_entries() {
    let home = Home::new();
    home.write(&old_wiring());
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "one script for {event}");
    }
    assert_eq!(
        settings["hooks"]["PermissionRequest"][0]["hooks"][0]["command"], "notify-send ask",
        "the others are kept"
    );
}

#[test]
fn the_hooks_are_written_byte_for_byte() {
    for (windows, stop, permission) in [
        (
            false,
            r#"{"type":"command","command":"'/opt/my tools/pacha' hook","async":true}"#,
            r#"{"type":"command","command":"'/opt/my tools/pacha' hook --wait","timeout":600}"#,
        ),
        (
            true,
            r#"{"type":"command","command":"/opt/my tools/pacha","args":["hook"],"async":true}"#,
            r#"{"type":"command","command":"/opt/my tools/pacha","args":["hook","--wait"],"timeout":600}"#,
        ),
    ] {
        let home = Home::new();
        let mut setup = home.setup();
        setup.windows = windows;
        install(&setup, false).unwrap();
        let settings = home.read();
        let first = |event: &str| settings["hooks"][event][0]["hooks"][0].to_string();
        assert_eq!(first("Stop"), stop, "windows: {windows}");
        assert_eq!(first("PermissionRequest"), permission, "windows: {windows}");
    }
}
