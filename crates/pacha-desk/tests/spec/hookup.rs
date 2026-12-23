use pacha_desk::setup::{Wiring, hookup, install, packaged, wiring};
use serde_json::Value;

use crate::home::Home;

#[test]
fn the_hookup_state_is_read() {
    let home = Home::new();
    let settings = home.0.join(".claude/settings.json");
    assert_eq!(
        wiring(&settings, |_| true),
        Wiring::Unhooked,
        "no settings: not hooked up"
    );
    home.write("{broken");
    assert_eq!(
        wiring(&settings, |_| true),
        Wiring::Unhooked,
        "unreadable: not hooked up (hooking up will say why)"
    );
    home.write("{}");
    install(&home.setup(), false).unwrap();
    assert_eq!(wiring(&settings, |_| true), Wiring::Hooked);
    let empty = std::env::temp_dir().join(format!("pacha-no-claude-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        wiring(&empty.join(".claude/settings.json"), |_| true),
        Wiring::Absent,
        "no Claude Code"
    );
}

#[test]
fn a_hookup_to_a_program_that_is_gone_is_outdated() {
    let home = Home::new();
    home.write("{}");
    let setup = home.setup();
    install(&setup, false).unwrap();
    assert_eq!(wiring(&setup.settings, |_| false), Wiring::Outdated);
    assert_eq!(wiring(&setup.settings, |_| true), Wiring::Hooked);
    assert_eq!(
        wiring(&setup.settings, |path| path == setup.exe),
        Wiring::Hooked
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
    assert_eq!(wiring(&settings, |_| true), Wiring::Hooked);
}

#[test]
#[cfg(unix)]
fn a_program_under_usr_with_another_name_is_copied_as_the_cat() {
    let home = Home::new();
    home.write("{}");
    let error = hookup(
        std::path::Path::new("/usr/nowhere/pacha-dev"),
        &home.0.join(".local/share/pacha/pacha"),
        &home.0.join(".claude/settings.json"),
        &home.0.join(".config/pacha"),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("copying /usr/nowhere/pacha-dev: "),
        "{error}"
    );
    assert_eq!(home.read(), serde_json::json!({}));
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
    assert_eq!(wiring(&settings, |_| true), Wiring::Hooked);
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
    assert_ne!(error.to_string(), "");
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
    assert!(error.to_string().contains("Claude Code"), "{error}");
    assert!(!created, "no folder created");
}
