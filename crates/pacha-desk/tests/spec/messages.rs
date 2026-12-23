use std::fmt::Display;
use std::path::{Path, PathBuf};

use pacha_core::engine::ReplyBody;
use pacha_core::host::{Host, HostError};
use pacha_core::ids::RequestId;
use pacha_desk::DeskError;
use pacha_desk::desk::hook_up;
use pacha_desk::files::{private_folder, write_text};
use pacha_desk::request::write_reply;
use pacha_desk::setup::{
    Setup, hookup, install, place_program, remove_program, uninstall, write_back,
};
use serde_json::json;

use crate::common::{Scratch, alone, layout, quiet_desk};
use crate::home::Home;

const NO_FILE: &str = "No such file or directory (os error 2)";
const A_FOLDER: &str = "Is a directory (os error 21)";
const NOT_A_FOLDER: &str = "Not a directory (os error 20)";
const EXISTS: &str = "File exists (os error 17)";
const DENIED: &str = "Permission denied (os error 13)";
const BAR: &str = r#"{"statusLine": {"type": "command", "command": "bar.sh"}}"#;

fn told<T, E: Display>(result: Result<T, E>) -> String {
    match result {
        Ok(_) => "no error".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn settings_kept(home: &Home, raw: &str, expected: &str) {
    home.write(raw);
    let setup = home.setup();
    for dry in [true, false] {
        assert_eq!(told(install(&setup, dry)), expected, "{raw}");
        assert_eq!(
            std::fs::read(&setup.settings).unwrap(),
            raw.as_bytes(),
            "{raw}"
        );
    }
}

fn unreadable_settings() {
    let home = Home::new();
    let not_an_object = "unexpected settings (not a JSON object): nothing was changed.";
    let shape = |what: &str| {
        format!(
            "unexpected settings ({what} does not have the shape Claude Code expects): \
             nothing was changed."
        )
    };
    let unreadable = "unreadable settings (EOF while parsing an object at line 1 column 1): \
                      nothing was changed.";
    for (raw, expected) in [
        ("[1]", not_an_object.to_owned()),
        ("{", unreadable.to_owned()),
        (r#"{"hooks": 5}"#, shape("\"hooks\"")),
        (r#"{"hooks": {"Stop": 5}}"#, shape("\"hooks.Stop\"")),
    ] {
        settings_kept(&home, raw, &expected);
    }
    for raw in ["[1]", "{"] {
        home.write(raw);
        let expected = if raw == "{" {
            unreadable
        } else {
            not_an_object
        };
        assert_eq!(told(uninstall(&home.setup())), expected);
        assert_eq!(
            std::fs::read(home.setup().settings).unwrap(),
            raw.as_bytes()
        );
    }
}

fn settings_that_cannot_be_written() {
    let home = Home::new();
    let path = home.setup().settings;
    let shown = path.display();
    assert_eq!(
        told(write_back(&path, "", &json!({}))),
        format!("{shown}: {NO_FILE}")
    );
    home.write(BAR);
    assert_eq!(
        told(write_back(&path, "before", &json!({}))),
        "the settings changed during the operation: nothing was written, run the command again."
    );
    let temporary = PathBuf::from(format!("{shown}.{}.pacha-tmp", std::process::id()));
    std::fs::create_dir(&temporary).unwrap();
    let real = std::fs::canonicalize(&path).unwrap();
    assert_eq!(
        told(write_back(&path, BAR, &json!({}))),
        format!("{}: {A_FOLDER}", real.display())
    );
    assert_eq!(std::fs::read(&path).unwrap(), BAR.as_bytes());

    let blocked = home.0.join("blocked");
    std::fs::write(&blocked, "").unwrap();
    let setup = Setup {
        config: blocked.clone(),
        ..home.setup()
    };
    assert_eq!(
        told(install(&setup, false)),
        format!("{}: {EXISTS}", blocked.display())
    );
    assert_eq!(std::fs::read(&path).unwrap(), BAR.as_bytes());
    let original = home.setup().config.join("statusline-original");
    std::fs::create_dir_all(&original).unwrap();
    assert_eq!(
        told(install(&home.setup(), false)),
        format!("{}: {A_FOLDER}", original.display())
    );
    assert_eq!(std::fs::read(&path).unwrap(), BAR.as_bytes());

    let folder = Home::new();
    std::fs::create_dir(folder.setup().settings).unwrap();
    assert_eq!(
        told(install(&folder.setup(), false)),
        format!("{}: {A_FOLDER}", folder.setup().settings.display())
    );
}

fn a_closed_claude_folder() {
    use crate::common::set_mode;
    let home = Home::new();
    let path = home.setup().settings;
    let claude = home.0.join(".claude");
    set_mode(&claude, 0o500);
    assert_eq!(
        told(install(&home.setup(), false)),
        format!("{}: {DENIED}", path.display())
    );
    assert!(!path.exists());
    set_mode(&claude, 0o700);
    home.write(BAR);
    set_mode(&claude, 0o500);
    let refused = told(install(&home.setup(), false));
    set_mode(&claude, 0o700);
    let backup = format!("{}.before-pacha-", path.display());
    assert!(
        refused.starts_with(&backup) && refused.ends_with(&format!(": {DENIED}")),
        "{refused}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), BAR.as_bytes());
}

fn the_program() {
    let scratch = Scratch::new();
    let file = scratch.0.join("file");
    std::fs::write(&file, "program").unwrap();
    let folder = scratch.0.join("folder");
    std::fs::create_dir_all(folder.join("inside")).unwrap();
    assert_eq!(
        told(place_program(&file, Path::new("/"), false)),
        "installation folder not found"
    );
    assert_eq!(
        told(place_program(&folder, &file.join("pacha"), false)),
        format!("{}: {EXISTS}", file.display())
    );
    let absent = scratch.0.join("absent");
    assert_eq!(
        told(place_program(&absent, &scratch.0.join("to/pacha"), false)),
        format!("copying {}: {NO_FILE}", absent.display())
    );
    assert_eq!(
        told(place_program(&file, &folder, false)),
        format!(
            "{}: {A_FOLDER} (stop the cat with \"pacha stop\", then try again)",
            folder.display()
        )
    );
    assert_eq!(
        told(remove_program(&folder)),
        format!("{}: {A_FOLDER}", folder.display())
    );

    let settings = scratch.0.join("none/settings.json");
    let config = scratch.0.join("config");
    assert_eq!(
        told(hookup(&file, &file, &settings, &config)),
        format!(
            "no Claude Code folder ({})",
            scratch.0.join("none").display()
        )
    );
    let home = Home::new();
    let setup = home.setup();
    assert_eq!(
        told(hookup(
            &file,
            &scratch.0.join("to/another"),
            &setup.settings,
            &setup.config
        )),
        "the Claude Code settings did not keep the cat's scripts"
    );
    assert_eq!(
        hook_up(&absent, &file, &settings, &config).message,
        format!(
            "the program is no longer there ({}): restart the cat, then try again",
            absent.display()
        )
    );
}

fn what_no_test_can_provoke() {
    for (error, expected) in [
        (DeskError::NoFolder, "folder not found"),
        (
            DeskError::StartupRefused,
            "the registry refused the startup entry",
        ),
        (DeskError::NoSystemWatcher, "no system watcher"),
        (DeskError::NoPollingWatcher, "no polling watcher"),
    ] {
        assert_eq!(error.to_string(), expected);
    }
}

fn the_files() {
    let scratch = Scratch::new();
    let missing = scratch.path("absent/file");
    assert_eq!(
        told(write_text(&missing, "x")),
        format!("{missing}: {NO_FILE}")
    );
    let file = scratch.0.join("file");
    std::fs::write(&file, "").unwrap();
    assert_eq!(
        told(private_folder(&file)),
        format!("{}: {EXISTS}", file.display())
    );
    let id = RequestId::from("../x\u{1b}");
    let invalid = "invalid request id: \"../x\\u{1b}\"";
    assert_eq!(told(write_reply(&scratch.0, &id, &json!({}))), invalid);
    assert_eq!(
        quiet_desk().reply(&scratch.path("run"), &id, &ReplyBody::Allow),
        Err(HostError(invalid.to_owned()))
    );
}

fn the_folders_of_others() {
    use crate::common::set_mode;
    let scratch = Scratch::new();
    let link = scratch.0.join("link");
    std::os::unix::fs::symlink(&scratch.0, &link).unwrap();
    assert_eq!(
        told(private_folder(&link)),
        format!("{}: not a folder of this user", link.display())
    );
    let parent = scratch.0.join("parent");
    std::fs::create_dir_all(parent.join("run")).unwrap();
    set_mode(&parent, 0o777);
    assert_eq!(
        told(private_folder(&parent.join("run"))),
        format!(
            "{}: anyone can replace what is in this folder, close it or set its sticky bit",
            parent.display()
        )
    );
    set_mode(&parent, 0o700);
}

fn the_desk_of_the_brain() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let file = scratch.path("file");
    std::fs::write(&file, "").unwrap();
    let under = scratch.path("file/under");
    let folder = scratch.path("folder");
    std::fs::create_dir(&folder).unwrap();
    let at = |path: &str, source: &str| HostError(format!("{path}: {source}"));
    assert_eq!(desk.kind(&under), Err(at(&under, NOT_A_FOLDER)));
    assert_eq!(desk.ensure_folder(&under), Err(at(&under, NOT_A_FOLDER)));
    assert_eq!(desk.read_bounded(&under, 10), Err(at(&under, NOT_A_FOLDER)));
    assert_eq!(desk.read_tail(&under, 10), Err(at(&under, NOT_A_FOLDER)));
    assert_eq!(desk.write_text(&under, "x"), Err(at(&under, NOT_A_FOLDER)));
    assert_eq!(desk.remove(&folder), Err(at(&folder, A_FOLDER)));
    assert_eq!(desk.list(&file), Err(at(&file, NOT_A_FOLDER)));
}

fn the_watches() {
    let _alone = alone();
    let scratch = Scratch::new();
    let folder = scratch.path("absent");
    let found = format!("No path was found. about [{folder:?}]");
    let mut desk = quiet_desk();
    assert_eq!(
        desk.watch(&folder),
        Err(HostError(format!(
            "cannot watch {folder}: {found}, {found}"
        )))
    );
    desk.force_polling();
    assert_eq!(
        desk.watch(&folder),
        Err(HostError(format!("cannot watch {folder}: {found}")))
    );
}

fn the_paths() {
    let scratch = Scratch::new();
    let file = scratch.0.join("file");
    std::fs::write(&file, "").unwrap();
    let mut paths = layout(&scratch);
    paths.config.clone_from(&file);
    assert_eq!(
        told(paths.remember_claude(Some(&scratch.0))),
        format!("{}: {EXISTS}", file.display())
    );
    paths.config = scratch.0.join("config");
    let memo = paths.config.join("claude-dir");
    std::fs::create_dir_all(&memo).unwrap();
    assert_eq!(
        told(paths.remember_claude(None)),
        format!("{}: {A_FOLDER}", memo.display())
    );
    paths.state.clone_from(&file);
    assert_eq!(told(paths.take()), format!("{}: {EXISTS}", file.display()));
    paths.state = scratch.0.join("state");
    let lock = paths.state.join("pacha.lock");
    std::fs::create_dir_all(&lock).unwrap();
    assert_eq!(
        told(paths.take()),
        format!("{}: {A_FOLDER}", lock.display())
    );
    paths.state = scratch.0.join("other");
    let _cat = paths.take().unwrap();
    assert_eq!(
        told(paths.take()),
        "the cat is already running (only one at a time)"
    );
    paths.runtime.clone_from(&file);
    assert_eq!(
        told(paths.refused().map_or(Ok(()), Err)),
        format!("{}: {EXISTS}", file.display())
    );
}

fn the_startup() {
    use pacha_desk::startup::Startup;
    let scratch = Scratch::new();
    let exe = Path::new("/opt/pacha");
    let at = |config: PathBuf| Startup {
        home: scratch.0.clone(),
        config_home: Some(config),
        data_home: None,
        system: Vec::new(),
    };
    let file = scratch.0.join("file");
    std::fs::write(&file, "").unwrap();
    assert_eq!(
        told(at(file.clone()).set(exe, true)),
        format!("{}: {NOT_A_FOLDER}", file.join("autostart").display())
    );
    let startup = at(scratch.0.join("config"));
    let entry = scratch.0.join("config/autostart/pacha.desktop");
    std::fs::create_dir_all(&entry).unwrap();
    for enable in [true, false] {
        assert_eq!(
            told(startup.set(exe, enable)),
            format!("{}: {A_FOLDER}", entry.display())
        );
    }
}

#[test]
fn every_message_of_the_desk_is_kept() {
    unreadable_settings();
    settings_that_cannot_be_written();
    the_program();
    the_files();
    the_paths();
    a_closed_claude_folder();
    the_folders_of_others();
    the_desk_of_the_brain();
    the_watches();
    the_startup();
    what_no_test_can_provoke();
}
