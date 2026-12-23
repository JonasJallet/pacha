use std::path::PathBuf;

use crate::common::{Scratch, layout, set_mode};
use pacha_desk::paths::Paths;

const DENIED: &str = "Permission denied (os error 13)";
const EXISTS: &str = "File exists (os error 17)";

struct Apart {
    paths: Paths,
    scratch: Scratch,
}

fn apart() -> Apart {
    let scratch = Scratch::new();
    let mut paths = layout(&scratch);
    paths.runtime = scratch.0.join("a/run");
    paths.config = scratch.0.join("b/config");
    paths.state = scratch.0.join("c/state");
    for parent in ["a", "b", "c"] {
        std::fs::create_dir(scratch.0.join(parent)).unwrap();
    }
    Apart { paths, scratch }
}

impl Apart {
    fn at(&self, name: &str) -> PathBuf {
        self.scratch.0.join(name)
    }

    fn made(&self) -> Vec<&'static str> {
        let mut made = Vec::from(FOLDERS);
        made.retain(|name| std::fs::symlink_metadata(self.at(name)).is_ok());
        made
    }
}

const FOLDERS: [&str; 6] = [
    "a/run",
    "a/run/events",
    "a/run/requests",
    "a/run/status",
    "b/config",
    "c/state",
];

fn told(error: Option<pacha_desk::DeskError>) -> Option<String> {
    error.map(|error| error.to_string())
}

#[test]
fn a_folder_whose_parent_is_closed_is_named_before_the_start() {
    for (index, name) in FOLDERS.into_iter().enumerate() {
        let apart = apart();
        let folder = apart.at(name);
        let parent = folder.parent().unwrap();
        std::fs::create_dir_all(parent).unwrap();
        for earlier in FOLDERS.iter().take(index).map(|name| apart.at(name)) {
            if earlier.parent() == Some(parent) {
                std::fs::create_dir(earlier).unwrap();
            }
        }
        let before = apart.made();
        set_mode(parent, 0o500);
        let found = told(apart.paths.unmakeable());
        let made = apart.made();
        let after = told(apart.paths.failing());
        let refused = told(apart.paths.refused());
        set_mode(parent, 0o700);
        let expected = Some(format!("{}: {DENIED}", folder.display()));
        assert_eq!(found, expected, "{name}, before the start");
        assert_eq!(after, expected, "{name}, after a start that failed");
        assert_eq!(refused, None, "{name}: missing, not refused");
        assert_eq!(made, before, "{name}: nothing made before the start");
    }
}

#[test]
fn a_folder_needs_a_parent_that_can_be_entered_and_written() {
    let apart = apart();
    let expected = format!("{}: {DENIED}", apart.paths.state.display());
    for mode in [0o500, 0o600] {
        set_mode(apart.at("c"), mode);
        let found = told(apart.paths.unmakeable());
        set_mode(apart.at("c"), 0o700);
        assert_eq!(found.as_deref(), Some(expected.as_str()), "{mode:o}");
    }
}

#[test]
fn nothing_is_made_while_every_folder_can_be() {
    let apart = apart();
    assert_eq!(told(apart.paths.unmakeable()), None);
    assert_eq!(apart.made(), [""; 0], "the parents exist");

    set_mode(apart.at("b"), 0o777);
    set_mode(apart.at("c"), 0o777);
    assert_eq!(told(apart.paths.unmakeable()), None);
    assert_eq!(apart.made(), [""; 0], "an open parent of config and state");

    set_mode(apart.at("a"), 0o777);
    let mut deep = apart.paths.clone();
    deep.runtime = apart.at("a/deep/run");
    assert_eq!(told(deep.unmakeable()), None);
    assert!(!apart.at("a/deep").exists(), "its parent will be closed");
    set_mode(apart.at("a"), 0o700);

    for parent in ["a", "b", "c"] {
        std::fs::remove_dir(apart.at(parent)).unwrap();
    }
    assert_eq!(told(apart.paths.unmakeable()), None);
    for parent in ["a", "b", "c"] {
        assert!(
            !apart.at(parent).exists(),
            "{parent}: the parents are missing"
        );
    }

    std::fs::create_dir_all(&apart.paths.runtime).unwrap();
    std::fs::create_dir_all(&apart.paths.state).unwrap();
    assert_eq!(told(apart.paths.unmakeable()), None);
    assert_eq!(apart.made(), ["a/run", "c/state"], "some exist already");
}

#[test]
fn what_stands_in_the_way_of_a_folder_is_named() {
    for name in ["b/config", "c/state"] {
        let apart = apart();
        let folder = apart.at(name);
        let expected = Some(format!("{}: {EXISTS}", folder.display()));
        std::fs::write(&folder, "").unwrap();
        assert_eq!(told(apart.paths.unmakeable()), expected, "{name}, a file");
        std::fs::remove_file(&folder).unwrap();
        std::os::unix::fs::symlink(apart.at("nowhere"), &folder).unwrap();
        assert_eq!(
            told(apart.paths.unmakeable()),
            expected,
            "{name}, dead link"
        );
    }

    let apart = apart();
    let parent = apart.at("b");
    std::fs::remove_dir(&parent).unwrap();
    std::fs::write(&parent, "").unwrap();
    set_mode(&parent, 0o700);
    let not_a_folder = format!(
        "{}: Not a directory (os error 20)",
        apart.paths.config.display()
    );
    assert_eq!(told(apart.paths.unmakeable()), Some(not_a_folder));
}

#[test]
fn a_new_exchange_folder_open_to_anyone_is_named_the_first_time() {
    let apart = apart();
    let parent = apart.at("a");
    set_mode(&parent, 0o777);
    let found = told(apart.paths.unmakeable()).unwrap();
    let start = format!("{}: anyone can replace", parent.display());
    assert!(found.starts_with(&start), "{found}");
    set_mode(&parent, 0o1777);
    std::fs::remove_dir(&apart.paths.runtime).unwrap();
    assert_eq!(told(apart.paths.unmakeable()), None);
    assert!(!apart.paths.runtime.exists(), "its sticky bit protects it");
}

#[test]
fn a_state_folder_that_cannot_be_written_is_named_before_the_start() {
    let apart = apart();
    let state = &apart.paths.state;
    let inside = || {
        let files = std::fs::read_dir(state).unwrap();
        Vec::from_iter(files.map(|file| file.unwrap().file_name()))
    };
    assert_eq!(told(apart.paths.unwritable()), None);
    assert_eq!(apart.made(), [""; 0], "a missing folder is not made");

    std::fs::create_dir(state).unwrap();
    let expected = format!("{}: {DENIED}", state.join("pacha.lock").display());
    for mode in [0o500, 0o600] {
        set_mode(state, mode);
        let found = told(apart.paths.unwritable());
        set_mode(state, 0o700);
        assert_eq!(found.as_deref(), Some(expected.as_str()), "{mode:o}");
        assert_eq!(inside(), [""; 0], "{mode:o}");
    }

    assert_eq!(told(apart.paths.unwritable()), None);
    assert_eq!(
        inside(),
        ["pacha.lock"],
        "the lock of the cat, nothing else"
    );
    let cat = apart.paths.take().unwrap();
    assert_eq!(told(apart.paths.unwritable()), None, "a cat that runs");
    drop(cat);
    set_mode(state, 0o500);
    let found = told(apart.paths.unwritable());
    let taken = apart.paths.take().is_ok();
    set_mode(state, 0o700);
    assert_eq!((found, taken), (None, true), "a lock left by another start");
}

#[test]
fn a_start_that_failed_is_explained_by_its_lock_or_by_a_folder() {
    let apart = apart();
    assert_eq!(told(apart.paths.failing()), None);
    let cat = apart.paths.take().unwrap();
    let running = "the cat is already running (only one at a time)";
    assert_eq!(told(apart.paths.failing()).as_deref(), Some(running));
    drop(cat);
    let lock = apart.at("c/state/pacha.lock");
    std::fs::remove_file(&lock).unwrap();
    std::fs::create_dir(&lock).unwrap();
    let expected = format!("{}: Is a directory (os error 21)", lock.display());
    assert_eq!(told(apart.paths.failing()), Some(expected));
}
