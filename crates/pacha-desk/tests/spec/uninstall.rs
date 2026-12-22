use pacha_desk::setup::{install, uninstall};
use serde_json::Value;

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
