#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pacha_desk::startup::Startup;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pacha-startup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn startup(home: &Path) -> Startup {
    Startup {
        home: home.to_path_buf(),
        config_home: None,
        data_home: None,
        system: vec![],
    }
}

#[test]
fn nothing_at_first() {
    let home = scratch("nothing");
    assert!(!startup(&home).enabled());
}

#[test]
fn enables_reads_back_and_disables() {
    let home = scratch("active");
    let startup = startup(&home);
    let exe = Path::new("/opt/cat/pacha");
    startup.set(exe, true).expect("enabled");
    let file = home.join(".config/autostart/pacha.desktop");
    assert_eq!(startup.file(), Some(file.clone()));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("Exec=\"/opt/cat/pacha\""));
    assert!(
        text.contains("Name=Pacha\n"),
        "the application name: {text}"
    );
    assert!(startup.enabled());
    startup.set(exe, false).expect("disabled");
    assert!(!file.exists());
    assert!(!startup.enabled());
}

#[test]
fn the_declared_config_folder_wins() {
    let home = scratch("declared");
    let config = home.join("elsewhere");
    let startup = Startup {
        home: home.clone(),
        config_home: Some(config.clone()),
        data_home: None,
        system: vec![],
    };
    startup.set(Path::new("/opt/pacha"), true).unwrap();
    assert!(config.join("autostart/pacha.desktop").exists());
    assert!(!home.join(".config/autostart/pacha.desktop").exists());
    assert!(startup.enabled());
}

#[test]
fn the_path_is_escaped() {
    let home = scratch("escaped");
    let startup = startup(&home);
    startup.set(Path::new("/tmp/a b/$x\"c"), true).unwrap();
    let text = std::fs::read_to_string(startup.file().unwrap()).unwrap();
    assert!(text.contains(r#"Exec="/tmp/a b/\$x\"c""#), "{text}");
}

#[test]
fn a_percent_in_the_path_is_doubled() {
    let home = scratch("percent");
    let startup = startup(&home);
    startup.set(Path::new("/opt/50%/pacha"), true).unwrap();
    let text = std::fs::read_to_string(startup.file().unwrap()).unwrap();
    assert!(text.contains(r#"Exec="/opt/50%%/pacha""#), "{text}");
}

#[test]
fn installed_target_when_present() {
    let home = scratch("target");
    let startup = startup(&home);
    assert_eq!(
        startup.installed_exe(),
        home.join(".local/share/pacha/pacha")
    );
    assert_ne!(
        startup.target(),
        startup.installed_exe(),
        "not installed: the running program"
    );
    std::fs::create_dir_all(startup.installed_exe().parent().unwrap()).unwrap();
    std::fs::write(startup.installed_exe(), b"").unwrap();
    assert_eq!(startup.target(), startup.installed_exe());
}

#[test]
fn a_failed_removal_says_so() {
    let home = scratch("impossible");
    let startup = startup(&home);
    std::fs::create_dir_all(startup.file().unwrap()).unwrap();
    let error = startup.set(Path::new("/opt/pacha"), false).unwrap_err();
    assert!(error.to_string().contains("pacha.desktop"), "{error}");
    let empty = scratch("already-absent");
    assert!(
        self::startup(&empty)
            .set(Path::new("/opt/pacha"), false)
            .is_ok()
    );
}

fn with_package(home: &Path) -> (Startup, PathBuf) {
    let system = home.join("etc-xdg");
    let entry = system.join("autostart/pacha.desktop");
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(
        &entry,
        "[Desktop Entry]\nType=Application\nName=Pacha\nExec=/usr/bin/pacha\n",
    )
    .unwrap();
    let startup = Startup {
        home: home.to_path_buf(),
        config_home: None,
        data_home: None,
        system: vec![home.join("empty"), system],
    };
    (startup, entry)
}

#[test]
fn the_system_entry_means_startup_by_default() {
    let home = scratch("system");
    let (startup, _) = with_package(&home);
    assert!(startup.enabled(), "the package starts the cat at login");
    assert!(
        !startup.file().unwrap().exists(),
        "without writing anything in the home folder"
    );
}

#[test]
fn unchecking_masks_the_system_entry_for_oneself() {
    let home = scratch("mask");
    let (startup, entry) = with_package(&home);
    startup
        .set(Path::new("/usr/bin/pacha"), false)
        .expect("disabled");
    let text = std::fs::read_to_string(startup.file().unwrap()).expect("a personal entry masks it");
    assert!(text.contains("Hidden=true"), "{text}");
    assert!(!startup.enabled());
    assert!(entry.exists(), "the package entry stays");
}

#[test]
fn rechecking_removes_the_mask() {
    let home = scratch("recheck");
    let (startup, entry) = with_package(&home);
    startup.set(Path::new("/usr/bin/pacha"), false).unwrap();
    startup
        .set(Path::new("/usr/bin/pacha"), true)
        .expect("re-enabled");
    assert!(!startup.file().unwrap().exists(), "the mask is removed");
    assert!(startup.enabled());
    assert!(entry.exists());
}

#[test]
fn undoing_leaves_the_start_at_login_of_the_package_alone() {
    let exe = Path::new("/opt/pacha");
    let with_the_package = Ok("goes away with the package (sudo apt remove pacha)".to_string());
    let undo = |startup: &Startup| startup.undo(exe).map_err(|error| error.to_string());

    let (startup, entry) = with_package(&scratch("undo"));
    let personal = startup.file().unwrap();
    assert_eq!(undo(&startup), with_the_package);
    assert!(!personal.exists(), "nothing masks a later installation");
    assert!(startup.enabled());

    startup.set(exe, false).unwrap();
    let mask = std::fs::read_to_string(&personal).unwrap();
    assert_eq!(undo(&startup), with_the_package);
    assert_eq!(std::fs::read_to_string(&personal).unwrap(), mask);
    assert!(!startup.enabled(), "turned off, it stays off");
    assert!(entry.exists());
}

#[test]
fn undoing_with_the_package_removes_only_a_personal_entry_that_starts() {
    let exe = Path::new("/opt/pacha");
    let home = scratch("undo-both");
    startup(&home).set(exe, true).unwrap();
    let (startup, entry) = with_package(&home);
    let personal = startup.file().unwrap();
    let active = std::fs::read_to_string(&personal).unwrap();

    let off = active.replace("enabled=true", "enabled=false");
    assert_ne!(off, active);
    std::fs::write(&personal, &off).unwrap();
    startup.undo(exe).unwrap();
    assert_eq!(std::fs::read_to_string(&personal).unwrap(), off);
    assert!(!startup.enabled(), "turned off, it stays off");

    std::fs::write(&personal, &active).unwrap();
    let told = startup.undo(exe).unwrap();
    assert!(told.starts_with("goes away with the package"), "{told}");
    assert!(!personal.exists(), "it names a program that goes away");
    assert!(startup.enabled(), "the package takes over");
    assert!(entry.exists());
}

#[test]
fn undoing_without_the_package_removes_the_personal_entry() {
    let exe = Path::new("/opt/pacha");
    let startup = startup(&scratch("undo-alone"));
    startup.set(exe, true).unwrap();
    assert_eq!(startup.undo(exe).unwrap(), "does not start at login");
    assert!(!startup.file().unwrap().exists());
}

#[test]
fn a_personal_entry_disabled_by_gnome_launches_nothing() {
    let home = scratch("gnome-off");
    let startup = startup(&home);
    startup.set(Path::new("/opt/pacha"), true).unwrap();
    let file = startup.file().unwrap();
    let text = std::fs::read_to_string(&file).unwrap().replace(
        "X-GNOME-Autostart-enabled=true",
        "X-GNOME-Autostart-enabled=false",
    );
    std::fs::write(&file, text).unwrap();
    assert!(!startup.enabled());
}

#[test]
fn a_relative_folder_is_not_a_place_to_start_from() {
    let startup = Startup::read(PathBuf::from("/home/j"), |name| match name {
        "XDG_CONFIG_HOME" | "XDG_DATA_HOME" => Some(OsString::from("run")),
        "XDG_CONFIG_DIRS" => Some(OsString::from("run:/etc/xdg")),
        _ => None,
    });
    assert_eq!(startup.config_home, None);
    assert_eq!(startup.data_home, None);
    assert_eq!(startup.system, [PathBuf::from("/etc/xdg")]);
    let nothing_usable = Startup::read(PathBuf::from("/home/j"), |name| {
        (name == "XDG_CONFIG_DIRS").then(|| OsString::from("run:./x"))
    });
    assert_eq!(nothing_usable.system, [PathBuf::from("/etc/xdg")]);
}
