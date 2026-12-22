#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a failed step fails the test"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use pacha_desk::setup::{
    EVENTS, Setup, Wiring, hookup, install, is_ours, packaged, place_program, remove_program,
    uninstall, wiring, write_back,
};
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let folder = std::env::temp_dir().join(format!(
            "pacha-install-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(folder.join(".claude")).unwrap();
        Home(folder)
    }

    fn setup(&self) -> Setup {
        Setup {
            exe: PathBuf::from("/opt/my tools/pacha"),
            settings: self.0.join(".claude/settings.json"),
            config: self.0.join(".config/pacha"),
            windows: false,
        }
    }

    fn write(&self, content: &str) {
        std::fs::write(self.0.join(".claude/settings.json"), content).unwrap();
    }

    fn read(&self) -> Value {
        serde_json::from_str(
            &std::fs::read_to_string(self.0.join(".claude/settings.json")).unwrap(),
        )
        .unwrap()
    }

    fn backups(&self, label: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(self.0.join(".claude"))
            .unwrap()
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(&format!("settings.json.{label}-"))
            })
            .collect();
        found.sort();
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EXISTING: &str = r#"{
  "model": "opus",
  "statusLine": {
    "type": "command",
    "command": "'/usr/bin/node' '/home/j/.claude/hud.mjs'; printf '\\n'",
    "refreshInterval": 30
  },
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "notify-send done"
          }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "echo tool"
          }
        ]
      }
    ]
  },
  "env": {
    "RÉSUMÉ": "résumé"
  }
}
"#;

fn ours(settings: &Value, event: &str) -> usize {
    settings["hooks"][event].as_array().map_or(0, |groups| {
        groups
            .iter()
            .flat_map(|group| group["hooks"].as_array().cloned().unwrap_or_default())
            .filter(is_ours)
            .count()
    })
}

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
        assert_ne!(error, "");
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

#[test]
fn if_the_settings_change_during_the_operation_nothing_is_written() {
    let home = Home::new();
    home.write(EXISTING);
    let path = home.0.join(".claude/settings.json");
    let error = write_back(&path, "what was read before", &json!({"a": 1})).unwrap_err();
    assert!(error.contains("changed"), "{error}");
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
fn hooks_of_an_unexpected_shape_abort_without_overwriting_anything() {
    for odd in [
        r#"{"hooks": ["not", "an", "object"]}"#,
        r#"{"hooks": {"Stop": {"hooks": [{"type": "command", "command": "keep me"}]}}}"#,
        r#"{"hooks": "text"}"#,
    ] {
        let home = Home::new();
        home.write(odd);
        let error = install(&home.setup(), false).unwrap_err();
        assert!(error.contains("unexpected"), "{error}");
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
    let leftover = home.0.join(".claude/settings.json.pacha-tmp");
    std::fs::write(&leftover, "old").unwrap();
    std::fs::set_permissions(&leftover, std::fs::Permissions::from_mode(0o644)).unwrap();
    install(&home.setup(), false).unwrap();
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!leftover.exists(), "no temporary file is left");
}

#[test]
fn the_program_is_copied_into_place_and_replaces_the_old_one() {
    for windows in [false, true] {
        let home = Home::new();
        let fresh = home.0.join("downloads").join("pacha");
        std::fs::create_dir_all(fresh.parent().unwrap()).unwrap();
        std::fs::write(&fresh, "version 2").unwrap();
        let target = home.0.join("programs").join("pacha").join("pacha.exe");

        let lines = place_program(&fresh, &target, windows).expect("first copy");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 2");
        assert!(lines[0].contains("pacha.exe"), "{lines:?}");

        std::fs::write(&fresh, "version 3").unwrap();
        place_program(&fresh, &target, windows).expect("update");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
        let left: Vec<String> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "pacha.exe")
            .collect();
        if windows {
            assert_eq!(left, ["pacha.old.exe"], "windows: {left:?}");
            assert_eq!(
                std::fs::read_to_string(target.with_file_name("pacha.old.exe")).unwrap(),
                "version 2"
            );
        } else {
            assert!(left.is_empty(), "{left:?}");
        }

        let lines = place_program(&target, &target, windows).expect("already in place");
        assert!(lines[0].contains("already in place"), "{lines:?}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "version 3");
    }
}

#[cfg(unix)]
#[test]
fn the_copied_program_stays_executable() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let fresh = home.0.join("pacha");
    std::fs::write(&fresh, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let target = home.0.join("share").join("pacha").join("pacha");
    place_program(&fresh, &target, false).unwrap();
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o111,
        0o111
    );
}

#[test]
fn a_failed_copy_leaves_nothing_behind() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha");
    let error = place_program(&home.0.join("absent"), &target, false).unwrap_err();
    assert!(error.contains("absent"), "{error}");
    assert!(!target.exists());
    assert_eq!(
        std::fs::read_dir(target.parent().unwrap()).map_or(0, std::iter::Iterator::count),
        0,
        "no temporary file"
    );
}

#[test]
fn the_program_is_removed_with_what_it_set_aside() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha.exe");
    assert_eq!(remove_program(&target), Ok(false), "nothing to remove");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "x").unwrap();
    std::fs::write(target.with_file_name("pacha.old.exe"), "x").unwrap();
    assert_eq!(remove_program(&target), Ok(true));
    assert!(!target.exists());
    assert!(
        !target.with_file_name("pacha.old.exe").exists(),
        "the old program set aside goes too"
    );
}

#[test]
fn a_program_that_cannot_be_removed_is_reported() {
    let home = Home::new();
    let target = home.0.join("programs").join("pacha.exe");
    std::fs::create_dir_all(target.join("inside")).unwrap();
    let error = remove_program(&target).unwrap_err();
    assert!(error.contains("pacha.exe"), "{error}");
    assert!(target.exists());
}

#[test]
fn the_hookup_state_is_read() {
    let home = Home::new();
    let settings = home.0.join(".claude/settings.json");
    assert_eq!(
        wiring(&settings),
        Wiring::Unhooked,
        "no settings: not hooked up"
    );
    home.write("{broken");
    assert_eq!(
        wiring(&settings),
        Wiring::Unhooked,
        "unreadable: not hooked up (hooking up will say why)"
    );
    home.write("{}");
    install(&home.setup(), false).unwrap();
    assert_eq!(wiring(&settings), Wiring::Hooked);
    let empty = std::env::temp_dir().join(format!("pacha-no-claude-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        wiring(&empty.join(".claude/settings.json")),
        Wiring::Absent,
        "no Claude Code"
    );
}

#[test]
fn the_packaged_program_is_recognized() {
    assert_eq!(packaged(std::path::Path::new("/usr/bin/pacha")), cfg!(unix));
    assert!(!packaged(std::path::Path::new(
        "/home/x/.local/share/pacha/pacha"
    )));
    assert!(!packaged(std::path::Path::new("/tmp/pacha")));
}

#[test]
#[cfg(unix)]
fn hooking_up_from_the_package_copies_nothing() {
    let home = Home::new();
    home.write("{}");
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    hookup(
        std::path::Path::new("/usr/bin/pacha"),
        &installed,
        &settings,
        &home.0.join(".config/pacha"),
    )
    .expect("hooked up");
    assert!(!installed.exists(), "the packaged program is used as is");
    let text = std::fs::read_to_string(&settings).unwrap();
    assert!(text.contains("'/usr/bin/pacha' hook"), "{text}");
    assert_eq!(wiring(&settings), Wiring::Hooked);
}

#[test]
fn hooking_up_outside_the_package_copies_the_program() {
    let home = Home::new();
    home.write("{}");
    let current = home.0.join("downloads/pacha");
    std::fs::create_dir_all(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"program").unwrap();
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    hookup(
        &current,
        &installed,
        &settings,
        &home.0.join(".config/pacha"),
    )
    .expect("hooked up");
    assert_eq!(std::fs::read(&installed).unwrap(), b"program");
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let command = written["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.contains(&*installed.to_string_lossy()), "{command}");
    assert_eq!(wiring(&settings), Wiring::Hooked);
}

#[test]
fn hooking_up_with_unreadable_settings_touches_nothing() {
    let home = Home::new();
    home.write("{broken");
    let current = home.0.join("downloads/pacha");
    std::fs::create_dir_all(current.parent().unwrap()).unwrap();
    std::fs::write(&current, b"program").unwrap();
    let installed = home.0.join(".local/share/pacha/pacha");
    let settings = home.0.join(".claude/settings.json");
    let error = hookup(
        &current,
        &installed,
        &settings,
        &home.0.join(".config/pacha"),
    )
    .unwrap_err();
    assert_ne!(error, "");
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        "{broken",
        "nothing is written"
    );
    assert!(!installed.exists(), "nor the program copied");
    assert_eq!(home.backups("before-pacha"), [] as [std::path::PathBuf; 0]);
}

#[test]
fn hooking_up_without_claude_code_says_so() {
    let empty = std::env::temp_dir().join(format!("pacha-hookup-no-claude-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let error = hookup(
        std::path::Path::new("/usr/bin/pacha"),
        &empty.join("x"),
        &empty.join(".claude/settings.json"),
        &empty.join("config"),
    )
    .unwrap_err();
    let created = empty.join(".claude").exists();
    let _ = std::fs::remove_dir_all(&empty);
    assert!(error.contains("Claude Code"), "{error}");
    assert!(!created, "no folder created");
}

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
