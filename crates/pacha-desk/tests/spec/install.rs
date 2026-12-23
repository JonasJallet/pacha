#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

use pacha_desk::setup::{EVENTS, install, is_ours, write_back};
#[cfg(unix)]
use serde_json::Value;
use serde_json::json;

#[cfg(unix)]
use crate::common::{mode, set_mode};
use crate::home::{EXISTING, Home, ours};

#[test]
fn install_adds_the_scripts_without_losing_anything() {
    let home = Home::new();
    home.write(EXISTING);
    let report = install(&home.setup(), false).expect("installation");
    assert!(
        report.iter().any(|line| line.contains("backup")),
        "{report:?}"
    );

    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "one script for {event}");
    }
    assert_eq!(
        settings["hooks"]["Stop"][0]["hooks"][0]["command"],
        "notify-send done"
    );
    assert_eq!(settings["hooks"]["PreToolUse"][0]["matcher"], "Bash");
    assert_eq!(
        ours(&settings, "PreToolUse"),
        0,
        "nothing added outside our events"
    );
    assert_eq!(settings["model"], "opus");
    assert_eq!(settings["env"]["RÉSUMÉ"], "résumé");

    let hook = &settings["hooks"]["SessionStart"][0]["hooks"][0];
    assert_eq!(hook["type"], "command");
    assert_eq!(hook["async"], true);
    assert!(hook.to_string().contains("/opt/my tools/pacha"), "{hook}");

    let text = std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap();
    let position = |key: &str| {
        text.find(&format!("\"{key}\""))
            .unwrap_or_else(|| panic!("key {key}"))
    };
    assert!(
        position("model") < position("statusLine")
            && position("statusLine") < position("hooks")
            && position("hooks") < position("env")
    );
    assert!(text.contains("\"RÉSUMÉ\": \"résumé\"") && text.ends_with("}\n"));
}

#[test]
fn the_status_line_is_wrapped_and_the_original_kept() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let settings = home.read();
    let command = settings["statusLine"]["command"].as_str().unwrap();
    assert!(
        command.contains("pacha") && command.contains("statusline"),
        "{command}"
    );
    assert_eq!(
        settings["statusLine"]["refreshInterval"], 30,
        "the rest of the status line is kept"
    );
    let original =
        std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap();
    assert_eq!(
        original,
        "'/usr/bin/node' '/home/j/.claude/hud.mjs'; printf '\\n'"
    );
}

#[test]
fn a_backup_identical_to_the_previous_settings_is_kept() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let backups = home.backups("before-pacha");
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), EXISTING);
}

#[test]
fn reinstalling_doubles_nothing_and_overwrites_no_backup() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let first = std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap();
    let report = install(&home.setup(), false).unwrap();
    assert!(
        report.iter().any(|line| line.contains("already wrapped")),
        "{report:?}"
    );
    let settings = home.read();
    for event in EVENTS {
        assert_eq!(ours(&settings, event), 1, "{event}");
    }
    assert_eq!(
        std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(),
        first,
        "same result"
    );
    assert_eq!(
        home.backups("before-pacha").len(),
        2,
        "two distinct backups"
    );
    let original =
        std::fs::read_to_string(home.0.join(".config/pacha/statusline-original")).unwrap();
    assert!(
        original.contains("hud.mjs"),
        "the original command is not replaced by the wrapper"
    );
}

#[test]
fn an_empty_or_missing_file_just_gets_the_scripts() {
    let home = Home::new();
    home.write("");
    install(&home.setup(), false).unwrap();
    assert_eq!(ours(&home.read(), "Stop"), 1);
    assert_eq!(
        home.read().get("statusLine"),
        None,
        "no invented status line"
    );

    let home = Home::new();
    let report = install(&home.setup(), false).unwrap();
    assert_eq!(ours(&home.read(), "SessionEnd"), 1, "{report:?}");
    assert!(
        home.backups("before-pacha").is_empty(),
        "nothing to back up"
    );
}

#[test]
fn without_a_claude_code_folder_nothing_is_created() {
    let home = Home::new();
    std::fs::remove_dir_all(home.0.join(".claude")).unwrap();
    let report = install(&home.setup(), false).unwrap();
    assert!(
        report.iter().any(|line| line.contains("not found")),
        "{report:?}"
    );
    assert!(!home.0.join(".claude").exists());
}

#[test]
fn unreadable_settings_are_not_touched() {
    for broken in ["[1, 2]", "{\"hooks\": ", "\"text\""] {
        let home = Home::new();
        home.write(broken);
        let error = install(&home.setup(), false).unwrap_err();
        assert_ne!(error.to_string(), "");
        assert_eq!(
            std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(),
            broken
        );
        assert_eq!(home.backups("before-pacha"), [] as [std::path::PathBuf; 0]);
        assert!(!home.0.join(".config/pacha/statusline-original").exists());
    }
}

#[test]
fn a_file_with_a_byte_order_mark_is_read() {
    let home = Home::new();
    home.write("\u{feff}{\"model\": \"opus\"}");
    install(&home.setup(), false).unwrap();
    assert_eq!(home.read()["model"], "opus");
    assert_eq!(ours(&home.read(), "Stop"), 1);
}

#[test]
fn what_has_an_unexpected_shape_is_kept_as_is() {
    let home = Home::new();
    home.write(r#"{"hooks": {"Stop": ["odd", {"hooks": "not a list"}, {"hooks": [{"type": "command", "command": "x"}]}]}, "statusLine": "text"}"#);
    let report = install(&home.setup(), false).unwrap();
    let settings = home.read();
    assert_eq!(settings["hooks"]["Stop"][0], "odd");
    assert_eq!(settings["hooks"]["Stop"][1]["hooks"], "not a list");
    assert_eq!(ours(&settings, "Stop"), 1);
    assert_eq!(
        settings["statusLine"], "text",
        "a status line of an unknown shape is not touched"
    );
    assert!(
        report
            .iter()
            .any(|line| line.contains("neither quota nor context")),
        "{report:?}"
    );

    let other = json!({"type": "static", "command": "x"});
    home.write(&json!({"statusLine": other}).to_string());
    install(&home.setup(), false).unwrap();
    assert_eq!(
        home.read()["statusLine"],
        other,
        "only a command is wrapped"
    );
}

#[test]
fn a_dry_run_changes_nothing() {
    let home = Home::new();
    home.write(EXISTING);
    let report = install(&home.setup(), true).unwrap();
    assert_ne!(report, [] as [String; 0]);
    assert_eq!(
        std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(),
        EXISTING
    );
    assert_eq!(home.backups("before-pacha"), [] as [std::path::PathBuf; 0]);
    assert!(!home.0.join(".config/pacha").exists());
}

#[cfg(unix)]
#[test]
fn permissions_and_symlink_are_kept() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let real = home.0.join("elsewhere.json");
    std::fs::write(&real, EXISTING).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, home.0.join(".claude/settings.json")).unwrap();
    install(&home.setup(), false).unwrap();
    assert!(
        home.0
            .join(".claude/settings.json")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link stays a link"
    );
    assert_eq!(
        std::fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&real).unwrap()).unwrap();
    assert_eq!(ours(&written, "Stop"), 1);
}

#[cfg(unix)]
#[test]
fn a_chain_of_links_to_nothing_yet_is_followed_to_its_end() {
    let home = Home::new();
    let path = home.setup().settings;
    let dotfiles = home.0.join("dotfiles");
    std::fs::create_dir(&dotfiles).unwrap();
    std::os::unix::fs::symlink("../dotfiles/link", &path).unwrap();
    std::os::unix::fs::symlink("real.json", dotfiles.join("link")).unwrap();
    install(&home.setup(), false).unwrap();
    for link in [&path, &dotfiles.join("link")] {
        assert!(link.symlink_metadata().unwrap().file_type().is_symlink());
    }
    assert!(dotfiles.join("real.json").is_file());
    assert_eq!(ours(&home.read(), "Stop"), 1);
}

#[cfg(unix)]
#[test]
fn links_that_loop_are_an_error_of_the_file() {
    let home = Home::new();
    let path = home.setup().settings;
    let other = home.0.join(".claude/other");
    std::os::unix::fs::symlink("other", &path).unwrap();
    std::os::unix::fs::symlink("settings.json", &other).unwrap();
    let error = install(&home.setup(), false).unwrap_err().to_string();
    assert!(error.starts_with(&path.display().to_string()), "{error}");
}

#[cfg(unix)]
#[test]
fn settings_that_are_a_link_to_nothing_yet_are_created_where_it_leads() {
    let home = Home::new();
    let path = home.setup().settings;
    std::os::unix::fs::symlink("../elsewhere.json", &path).unwrap();
    install(&home.setup(), false).unwrap();
    assert!(path.symlink_metadata().unwrap().file_type().is_symlink());
    assert!(home.0.join("elsewhere.json").is_file());
    assert_eq!(ours(&home.read(), "Stop"), 1);
}

#[test]
fn if_the_settings_change_during_the_operation_nothing_is_written() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.0.join(".claude/settings.json");
    let error = write_back(&path, "what was read before", &json!({"a": 1})).unwrap_err();
    assert!(error.to_string().contains("changed"), "{error}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EXISTING);
}

#[test]
fn on_windows_the_script_runs_without_a_shell() {
    let home = Home::new();
    home.write("{}");
    let mut setup = home.setup();
    setup.windows = true;
    setup.exe = PathBuf::from(r"C:\Users\Some User\AppData\Local\pacha\pacha.exe");
    install(&setup, false).unwrap();
    let hook = &home.read()["hooks"]["Stop"][0]["hooks"][0];
    assert_eq!(
        hook["command"],
        r"C:\Users\Some User\AppData\Local\pacha\pacha.exe"
    );
    assert_eq!(hook["args"], json!(["hook"]));
    assert!(is_ours(hook));
}

#[test]
fn hooks_of_an_unexpected_shape_abort_without_overwriting_anything() {
    for odd in [
        r#"{"hooks": ["not", "an", "object"]}"#,
        r#"{"hooks": {"Stop": {"hooks": [{"type": "command", "command": "keep me"}]}}}"#,
        r#"{"hooks": "text"}"#,
    ] {
        let home = Home::new();
        home.write(odd);
        let error = install(&home.setup(), false).unwrap_err();
        assert!(error.to_string().contains("unexpected"), "{error}");
        assert_eq!(
            std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(),
            odd,
            "nothing is overwritten"
        );
        assert_eq!(home.backups("before-pacha"), [] as [std::path::PathBuf; 0]);
    }
}

#[cfg(unix)]
#[test]
fn the_temporary_file_is_never_more_readable_than_the_settings() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    home.write(EXISTING);
    let path = home.0.join(".claude/settings.json");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let leftover = temporary(&home, std::process::id());
    std::fs::write(&leftover, "old").unwrap();
    std::fs::set_permissions(&leftover, std::fs::Permissions::from_mode(0o644)).unwrap();
    install(&home.setup(), false).unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!leftover.exists(), "no temporary file is left");
}

fn temporary(home: &Home, writer: u32) -> PathBuf {
    home.0
        .join(format!(".claude/settings.json.{writer}.pacha-tmp"))
}

#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
fn in_claude_folder(home: &Home) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(home.0.join(".claude"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    found.sort();
    found
}

#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
fn waiting_process(stdin: std::process::Stdio) -> std::process::Child {
    std::process::Command::new(if cfg!(windows) { "cmd" } else { "cat" })
        .stdin(stdin)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
fn dead_writer() -> u32 {
    let mut child = waiting_process(std::process::Stdio::null());
    child.wait().unwrap();
    child.id()
}

#[test]
fn a_second_writer_leaves_the_file_of_a_living_one_alone() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.setup().settings;
    let mut living = waiting_process(std::process::Stdio::piped());
    let other = temporary(&home, living.id());
    std::fs::write(&other, "half written").unwrap();
    write_back(&path, EXISTING, &json!({"a": 1})).unwrap();
    living.kill().unwrap();
    living.wait().unwrap();
    assert_eq!(home.read(), json!({"a": 1}));
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "half written");
    assert_eq!(in_claude_folder(&home), [path, other]);
}

#[test]
fn what_dead_writers_left_is_removed_and_nothing_else() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.setup().settings;
    let dead = dead_writer();
    for left in [
        home.0.join(".claude/settings.json.pacha-tmp"),
        temporary(&home, dead),
    ] {
        std::fs::write(left, "a copy of the settings").unwrap();
    }
    let mut kept: Vec<PathBuf> = [
        "settings.json..pacha-tmp".to_owned(),
        format!("settings.json.x{dead}.pacha-tmp"),
        format!("settings.json.+{dead}.pacha-tmp"),
        format!("settings.json.00{dead}.pacha-tmp"),
        format!("settings.json.{dead}.tmp"),
        format!("other.json.{dead}.pacha-tmp"),
    ]
    .iter()
    .map(|name| home.0.join(".claude").join(name))
    .collect();
    for other in &kept {
        std::fs::write(other, "not ours").unwrap();
    }
    write_back(&path, EXISTING, &json!({"a": 1})).unwrap();
    kept.push(path);
    kept.sort();
    assert_eq!(in_claude_folder(&home), kept);
}

#[cfg(unix)]
#[test]
fn a_link_left_by_a_dead_writer_is_removed_and_not_followed() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.setup().settings;
    let victim = home.0.join("victim");
    std::fs::write(&victim, "kept").unwrap();
    std::os::unix::fs::symlink(&victim, temporary(&home, dead_writer())).unwrap();
    write_back(&path, EXISTING, &json!({"a": 1})).unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept");
    assert_eq!(in_claude_folder(&home), [path]);
}

#[test]
fn what_cannot_be_removed_does_not_stop_the_writing() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.setup().settings;
    std::fs::create_dir(temporary(&home, dead_writer())).unwrap();
    write_back(&path, EXISTING, &json!({"a": 1})).unwrap();
    assert_eq!(home.read(), json!({"a": 1}));
}

#[cfg(unix)]
#[test]
fn a_link_at_the_temporary_name_is_not_written_through() {
    let home = Home::new();
    home.write(EXISTING);
    let victim = home.0.join("victim");
    std::fs::write(&victim, "kept").unwrap();
    std::os::unix::fs::symlink(&victim, temporary(&home, std::process::id())).unwrap();
    let path = home.setup().settings;
    write_back(&path, EXISTING, &json!({"a": 1})).unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept");
    assert_eq!(home.read(), json!({"a": 1}));
    assert_eq!(in_claude_folder(&home), [path]);
}

#[cfg(unix)]
const NO_ROOM: &str = "PACHA_TEST_NO_ROOM";

#[cfg(unix)]
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
fn run_without_room(test: &str, path: &Path) {
    let child = std::process::Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 0; exec \"$@\"", "sh"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", &format!("install::{test}")])
        .env(NO_ROOM, path)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && said.contains("1 passed"),
        "{said}"
    );
}

#[cfg(unix)]
#[test]
fn nothing_is_left_when_the_new_settings_cannot_be_written() {
    if let Some(path) = std::env::var_os(NO_ROOM) {
        let error = write_back(&PathBuf::from(path), EXISTING, &json!({"a": 1})).unwrap_err();
        assert!(error.to_string().contains("os error"), "{error}");
        return;
    }
    let home = Home::new();
    home.write(EXISTING);
    let path = home.setup().settings;
    run_without_room(
        "nothing_is_left_when_the_new_settings_cannot_be_written",
        &path,
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), EXISTING);
    assert_eq!(in_claude_folder(&home), [path]);
}

#[cfg(unix)]
#[test]
fn settings_that_could_not_be_written_whole_are_not_left() {
    let home = Home::new();
    if let Some(path) = std::env::var_os(NO_ROOM) {
        let mut setup = home.setup();
        setup.settings = PathBuf::from(path);
        let error = install(&setup, false).unwrap_err();
        assert!(error.to_string().contains("os error"), "{error}");
        return;
    }
    let path = home.setup().settings;
    std::os::unix::fs::symlink("../elsewhere.json", &path).unwrap();
    run_without_room(
        "settings_that_could_not_be_written_whole_are_not_left",
        &path,
    );
    assert!(!home.0.join("elsewhere.json").exists());
    assert_eq!(in_claude_folder(&home), [path]);
}

#[cfg(unix)]
#[test]
fn the_original_status_line_is_for_its_owner_only() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let original = home.0.join(".config/pacha/statusline-original");
    assert_eq!(mode(original), 0o600);
}

#[cfg(unix)]
#[test]
fn an_original_status_line_left_open_is_closed_at_the_next_installation() {
    let home = Home::new();
    home.write(EXISTING);
    install(&home.setup(), false).unwrap();
    let original = home.0.join(".config/pacha/statusline-original");
    let kept = std::fs::read_to_string(&original).unwrap();
    set_mode(&original, 0o644);
    install(&home.setup(), true).unwrap();
    assert_eq!(mode(&original), 0o644, "a dry run");
    install(&home.setup(), false).unwrap();
    assert_eq!(mode(&original), 0o600);
    assert_eq!(std::fs::read_to_string(&original).unwrap(), kept);

    let config = home.0.join(".config/pacha");
    let dotfile = home.0.join("dotfiles-statusline");
    std::fs::rename(&original, &dotfile).unwrap();
    std::os::unix::fs::symlink(&dotfile, &original).unwrap();
    set_mode(&dotfile, 0o644);
    set_mode(&config, 0o500);
    let again = install(&home.setup(), false);
    set_mode(&config, 0o700);
    again.expect("a read-only config folder");
    assert!(
        std::fs::symlink_metadata(&original).unwrap().is_symlink(),
        "the link is kept"
    );
    assert_eq!(mode(&dotfile), 0o600);
    assert_eq!(std::fs::read_to_string(&dotfile).unwrap(), kept);
}
