use pacha_desk::setup::{install, uninstall};
use serde_json::{Value, json};

use crate::home::{EXISTING, Home};

#[test]
fn uninstall_restores_everything_as_before() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let report = uninstall(&home.setup()).expect("uninstall");
    assert!(
        report
            .iter()
            .any(|line| line.contains("original command restored")),
        "{report:?}"
    );
    let settings = home.read();
    assert_eq!(
        settings,
        serde_json::from_str::<Value>(EXISTING).unwrap(),
        "the settings are the previous ones"
    );
    assert!(!home.0.join(".config/pacha/statusline-original").exists());
    assert_eq!(home.backups("before-removal-pacha").len(), 1);
    let again = uninstall(&home.setup()).unwrap();
    assert!(
        again.iter().any(|line| line.contains("nothing to remove")),
        "{again:?}"
    );
    assert_eq!(home.backups("before-removal-pacha").len(), 1);
}

#[test]
fn uninstall_without_the_original_command_takes_it_from_a_backup() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    std::fs::remove_file(home.0.join(".config/pacha/statusline-original")).unwrap();
    uninstall(&home.setup()).unwrap();
    assert!(
        home.read()["statusLine"]["command"]
            .as_str()
            .unwrap()
            .contains("hud.mjs")
    );
}

#[test]
fn uninstall_leaves_no_empty_list() {
    let home = Home::new();
    home.write("{}");
    install(&home.setup(), false).unwrap();
    uninstall(&home.setup()).unwrap();
    let settings = home.read();
    assert!(
        settings["hooks"]
            .as_object()
            .is_none_or(serde_json::Map::is_empty),
        "{settings}"
    );
}

#[test]
fn a_lost_original_command_is_taken_from_the_latest_backup() {
    let home = Home::new();
    let claude = home.0.join(".claude");
    std::fs::write(
        claude.join("settings.json.before-pacha-20261101-000000"),
        r#"{"statusLine": {"type": "command", "command": "bar-A"}}"#,
    )
    .unwrap();
    std::fs::write(
        claude.join("settings.json.before-pacha-20261120-000000"),
        r#"{"statusLine": {"type": "command", "command": "bar-B"}}"#,
    )
    .unwrap();
    std::fs::write(
        claude.join("settings.json.before-pacha-20261124-000000"),
        r#"{"statusLine": {"type": "command", "command": "'/x/pacha' statusline"}}"#,
    )
    .unwrap();
    home.write(
        r#"{"statusLine": {"type": "command", "command": "'/opt/my tools/pacha' statusline"}}"#,
    );
    uninstall(&home.setup()).unwrap();
    assert_eq!(
        home.read()["statusLine"]["command"],
        "bar-B",
        "the user's latest status line, not the first"
    );
}

#[test]
fn a_composed_status_line_keeps_what_it_still_shows() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let composed = "~/x.sh; '/opt/my tools/pacha' statusline";
    let mut settings = home.read();
    settings["statusLine"]["command"] = composed.into();
    home.write(&settings.to_string());
    let original = home.0.join(".config/pacha/statusline-original");
    let shown = std::fs::read_to_string(&original).unwrap();

    let report = uninstall(&home.setup()).unwrap();

    assert_eq!(home.read()["statusLine"]["command"], composed);
    assert_eq!(std::fs::read_to_string(&original).unwrap(), shown);
    let said = "status line: left as is, it still runs the cat's inside another command, \
                edit it before removing the program";
    assert!(report.iter().any(|line| line == said), "{report:?}");
    assert!(
        !report.iter().any(|line| line.starts_with("hooks:")),
        "{report:?}"
    );
}

#[test]
fn a_restored_status_line_that_runs_the_cat_does_not_keep_the_original_file() {
    let home = Home::new();
    home.write(r#"{"statusLine": {"type": "command", "command": "pacha statusline"}}"#);
    let config = home.0.join(".config/pacha");
    std::fs::create_dir_all(&config).unwrap();
    let original = config.join("statusline-original");
    std::fs::write(&original, "~/x.sh; pacha statusline").unwrap();
    let report = uninstall(&home.setup()).unwrap();
    assert!(!original.exists(), "it would call itself");
    let said = "status line: it still runs the cat's inside another command, \
                edit it before removing the program";
    assert!(report.iter().any(|line| line == said), "{report:?}");
}

#[test]
fn a_hook_of_the_user_that_still_runs_the_cat_is_reported() {
    let said = "hooks: left as is, one still runs the cat's inside another command";
    for (hook, expected) in [
        (json!({"command": "nice '/opt/my tools/pacha' hook"}), true),
        (json!({"command": "sh -c 'pacha hook --wait'"}), true),
        (
            json!({"command": "true; '/usr/bin/pacha (deleted)' hook"}),
            true,
        ),
        (
            json!({"command": "nice", "args": ["/usr/bin/pacha", "hook"]}),
            true,
        ),
        (json!({"command": "~/bin/pacha-notify hook"}), false),
        (json!({"command": "echo pacha"}), false),
    ] {
        let home = Home::new();
        home.write(&json!({"hooks": {"Stop": [{"hooks": [hook.clone()]}]}}).to_string());
        let report = uninstall(&home.setup()).unwrap();
        assert_eq!(
            report.iter().any(|line| line == said),
            expected,
            "{hook}: {report:?}"
        );
        assert_eq!(home.read()["hooks"]["Stop"][0]["hooks"][0], hook);
    }
}
