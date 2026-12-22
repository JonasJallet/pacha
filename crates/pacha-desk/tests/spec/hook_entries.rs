#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a failed step fails the test"
)]

use std::path::PathBuf;

use pacha_desk::setup::{EVENTS, Wiring, install, is_our_bar, is_ours, uninstall, wiring};
use serde_json::json;

use crate::home::{EXISTING, Home, ours};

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
    assert_eq!(wiring(&setup.settings, |_| true), Wiring::Hooked);
}

#[test]
fn an_old_wiring_is_outdated() {
    let home = Home::new();
    let settings = home.0.join(".claude/settings.json");
    home.write(&old_wiring());
    assert_eq!(wiring(&settings, |_| true), Wiring::Outdated);
    install(&home.setup(), false).unwrap();
    assert_eq!(wiring(&settings, |_| true), Wiring::Hooked);

    let wired = home.read();
    for (key, value) in [
        ("timeout", json!(60)),
        ("async", json!(true)),
        ("command", json!("'/opt/my tools/pacha' hook")),
    ] {
        let mut changed = wired.clone();
        changed["hooks"]["PermissionRequest"][1]["hooks"][0][key] = value;
        home.write(&changed.to_string());
        assert_eq!(wiring(&settings, |_| true), Wiring::Outdated, "{key}");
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

fn command_of(command: &str) -> serde_json::Value {
    json!({"type": "command", "command": command})
}

#[test]
fn programs_with_a_close_name_are_left_alone() {
    let neighbours = [
        "~/bin/pacha-notify hook",
        "'/opt/pacha-x/pachad' hook --wait",
    ];
    let bar = "~/pacha-theme/bar.sh statusline";
    let home = Home::new();
    home.write(
        &json!({
            "statusLine": command_of(bar),
            "hooks": {"Stop": [{"hooks": neighbours.map(command_of)}]},
        })
        .to_string(),
    );
    let kept = |step: &str| {
        let stop = home.read()["hooks"]["Stop"].to_string();
        for neighbour in neighbours {
            assert!(stop.contains(neighbour), "{step}: {stop}");
        }
    };
    install(&home.setup(), false).unwrap();
    kept("install");
    uninstall(&home.setup()).unwrap();
    kept("uninstall");
    assert_eq!(home.read()["statusLine"]["command"], bar);
}

#[test]
fn a_hook_left_by_a_replaced_program_is_ours() {
    let left = "'/usr/bin/pacha (deleted)' hook --wait";
    assert!(is_ours(&command_of(left)));
    let home = Home::new();
    let mut hooks = serde_json::Map::new();
    for event in EVENTS {
        hooks.insert(event.to_string(), json!([{"hooks": [command_of(left)]}]));
    }
    home.write(&json!({"hooks": hooks}).to_string());
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "{event}");
    }
    assert!(!settings.to_string().contains("(deleted)"), "{settings}");
}

#[test]
fn a_command_of_the_user_that_runs_or_names_the_cat_is_left_alone() {
    for command in [
        "echo /usr/bin/pacha hook",
        "nice -n 5 /usr/bin/pacha hook",
        "notify-send ask; /usr/bin/pacha hook --wait",
        "true&&/usr/bin/pacha hook",
        "date>>/tmp/pacha hook",
        "PACHA_TRACE=/tmp/pacha hook",
        "'/opt/log.sh' '/usr/bin/pacha' hook",
        "\"/opt/log.sh\" \"/usr/bin/pacha\" hook",
        "sh -c 'pacha hook'",
        "~/scripts/tell.sh 'pacha hook'",
        "/usr/bin/pacha hook --verbose",
        "/usr/bin/Pacha-2 hook",
        "/opt/pacha/notify hook",
        "'/opt/pacha tools/notify' hook",
    ] {
        assert!(!is_ours(&command_of(command)), "{command}");
    }
    for args in [json!(["status"]), json!(["hook", "--loud"]), json!([])] {
        let hook = json!({"type": "command", "command": "/usr/bin/pacha", "args": args});
        assert!(!is_ours(&hook), "{hook}");
    }
    let script = json!({"type": "command", "command": "/opt/pachad", "args": ["hook"]});
    assert!(!is_ours(&script), "{script}");
}

#[test]
fn every_form_the_cat_has_written_is_recognized() {
    for program in [
        "/usr/bin/pacha",
        "/home/demo/.local/share/pacha/pacha",
        "/Users/demo/Library/My Apps/pacha",
        "/home/o'brien/.local/share/pacha/pacha",
    ] {
        let home = Home::new();
        home.write(EXISTING);
        let mut setup = home.setup();
        setup.exe = PathBuf::from(program);
        install(&setup, false).unwrap();
        let settings = home.read();
        for event in EVENTS {
            assert_eq!(ours(&settings, event), 1, "{program}: {event}");
        }
        let bar = settings["statusLine"]["command"].as_str();
        assert!(bar.is_some_and(is_our_bar), "{bar:?}");
        assert_eq!(
            wiring(&setup.settings, |path| path == setup.exe),
            Wiring::Hooked,
            "{program}"
        );
    }
    for command in [
        "pacha hook",
        "/usr/bin/pacha hook --wait",
        "\"/opt/my tools/pacha\" hook",
        " /usr/bin/pacha hook",
        "/usr/bin/pacha  hook",
        "'/home/o'\\''brien/pacha' hook",
    ] {
        assert!(is_ours(&command_of(command)), "{command}");
    }
    let windows = r"C:\Users\Some User\AppData\Local\pacha\pacha.exe";
    for args in [json!(["hook"]), json!(["hook", "--wait"])] {
        let hook = json!({"type": "command", "command": windows, "args": args});
        assert!(is_ours(&hook), "{hook}");
    }
    for bar in [
        "'/usr/bin/pacha' statusline",
        "'/usr/bin/pacha (deleted)' statusline",
        "'/home/o'\\''brien/pacha' statusline",
        "pacha statusline",
        "  /usr/bin/pacha  statusline ",
    ] {
        assert!(is_our_bar(bar), "{bar}");
    }
}

#[test]
fn a_status_line_that_runs_the_cat_among_other_things_is_left_as_it_is() {
    for bar in [
        "~/hud.sh | '/usr/bin/pacha' statusline",
        "'/opt/my tools/pacha' statusline; echo done",
        "echo $(pacha statusline)",
        "sh -c \"/usr/bin/pacha statusline\"",
        "cat|pacha statusline>/tmp/bar",
        "~/h.sh | '/usr/bin/pacha (deleted)' statusline",
    ] {
        assert!(!is_our_bar(bar), "{bar}");
        let home = Home::new();
        home.write(&json!({"statusLine": command_of(bar)}).to_string());
        install(&home.setup(), false).unwrap();
        assert_eq!(home.read()["statusLine"]["command"], bar);
        assert!(!home.0.join(".config/pacha/statusline-original").exists());
        uninstall(&home.setup()).unwrap();
        assert_eq!(home.read()["statusLine"]["command"], bar);
    }
}

#[test]
fn a_composed_status_line_in_a_backup_is_not_taken_as_the_original() {
    let home = Home::new();
    let backup = |name: &str, command: &str| {
        let text = json!({"statusLine": command_of(command)}).to_string();
        std::fs::write(home.0.join(".claude").join(name), text).unwrap();
    };
    backup("settings.json.before-pacha-20260101-000000", "~/hud.sh");
    backup(
        "settings.json.before-pacha-20260201-000000",
        "~/hud.sh | pacha statusline",
    );
    backup(
        "settings.json.before-pacha-20260301-000000",
        "'/usr/bin/pacha (deleted)' statusline",
    );
    home.write(&json!({"statusLine": command_of("pacha statusline")}).to_string());
    install(&home.setup(), false).unwrap();
    assert_eq!(
        std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap(),
        "~/hud.sh"
    );
}

#[test]
fn a_waiting_hook_whose_program_is_gone_is_outdated() {
    let home = Home::new();
    home.write("{}");
    let setup = home.setup();
    install(&setup, false).unwrap();
    let mut settings = home.read();
    let permission = &mut settings["hooks"]["PermissionRequest"];
    permission[0]["hooks"][0]["command"] = json!("'/gone/pacha' hook --wait");
    permission
        .as_array_mut()
        .unwrap()
        .push(json!({"hooks": [command_of("'/opt/my tools/pacha' hook")]}));
    home.write(&settings.to_string());
    assert_eq!(
        wiring(&setup.settings, |path| !path.starts_with("/gone")),
        Wiring::Outdated
    );
}

#[test]
fn one_event_at_fault_is_enough_to_change_the_state() {
    let home = Home::new();
    home.write("{}");
    let setup = home.setup();
    install(&setup, false).unwrap();
    let mut settings = home.read();
    settings["hooks"]["Stop"][0]["hooks"][0]["command"] = json!("'/gone/pacha' hook");
    home.write(&settings.to_string());
    let present = |path: &std::path::Path| !path.starts_with("/gone");
    assert_eq!(wiring(&setup.settings, present), Wiring::Outdated);
    settings["hooks"]["Stop"] = json!([]);
    home.write(&settings.to_string());
    assert_eq!(wiring(&setup.settings, present), Wiring::Unhooked);
}
