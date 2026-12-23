#![expect(clippy::panic, reason = "a failed step fails the test")]

use std::fs::TryLockError;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::common::{Scratch, alone, layout, quiet_desk};
use pacha_core::host::{Change, ChangeKind, Host, Kind};
use pacha_core::time::Millis;
use pacha_desk::clock;
use pacha_desk::desk::Desk;
use pacha_desk::files::{retrying, write_text};
use pacha_desk::lock::{held, insist, told_apart};
use pacha_desk::paths::Paths;
use serde_json::Value;

fn wait_for(desk: &mut Desk, name: &str, kind: ChangeKind) -> Vec<Change> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(5) {
        seen.extend(desk.changes());
        if seen
            .iter()
            .any(|change| change.name == name && change.kind == kind)
        {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no {kind:?} change for {name}, seen: {seen:?}");
}

#[test]
fn on_linux_the_folders_are_those_of_the_extension() {
    let variables = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some("/run/user/1000".to_string()),
        "XDG_CONFIG_HOME" => Some("/home/j/.cfg".to_string()),
        _ => None,
    };
    let paths = Paths::locate(Path::new("/home/j"), variables, true);
    assert_eq!(paths.runtime, Path::new("/run/user/1000/pacha"));
    assert_eq!(paths.config, Path::new("/home/j/.cfg/pacha"));
    assert_eq!(paths.state, Path::new("/home/j/.local/state/pacha"));
    assert_eq!(paths.registry, Path::new("/home/j/.claude/sessions"));
    assert!(
        paths.volatile,
        "the system runtime folder is emptied at logout"
    );
}

#[test]
fn outside_linux_xdg_variables_do_not_count() {
    let variables = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some("/tmp/run".to_string()),
        "XDG_CONFIG_HOME" => Some("/Users/j/.cfg".to_string()),
        "XDG_STATE_HOME" => Some("/Users/j/.state".to_string()),
        "CLAUDE_CONFIG_DIR" => Some("/Users/j/.claude-pro".to_string()),
        _ => None,
    };
    let home = Path::new("/Users/j");
    let paths = Paths::locate(home, variables, false);
    assert_eq!(paths.runtime, home.join(".cache").join("pacha"));
    assert_eq!(paths.config, home.join(".config").join("pacha"));
    assert_eq!(paths.state, home.join(".local").join("state").join("pacha"));
    assert_eq!(
        paths.registry,
        Path::new("/Users/j/.claude-pro").join("sessions"),
        "the Claude Code folder is followed everywhere"
    );
    assert!(!paths.volatile, "this folder survives the session");
}

#[test]
fn without_a_runtime_folder_everything_fits_under_home() {
    let paths = Paths::locate(
        Path::new("/Users/j"),
        |name| (name == "CLAUDE_CONFIG_DIR").then(|| "/Users/j/.claude-pro".to_string()),
        true,
    );
    assert_eq!(paths.runtime, Path::new("/Users/j/.cache/pacha"));
    assert_eq!(paths.config, Path::new("/Users/j/.config/pacha"));
    assert_eq!(paths.registry, Path::new("/Users/j/.claude-pro/sessions"));
    assert!(!paths.volatile);
    let empty = Paths::locate(Path::new("/Users/j"), |_| Some(String::new()), true);
    assert_eq!(empty.config, Path::new("/Users/j/.config/pacha"));
    assert!(!empty.volatile);
}

#[test]
fn a_relative_xdg_folder_is_ignored() {
    let variables = |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some("run".to_string()),
        "XDG_CONFIG_HOME" => Some("./x".to_string()),
        "XDG_STATE_HOME" => Some("../y".to_string()),
        _ => None,
    };
    let paths = Paths::locate(Path::new("/home/j"), variables, true);
    assert!(!paths.volatile);
    assert_eq!(paths.runtime, Path::new("/home/j/.cache/pacha"));
    assert_eq!(paths.config, Path::new("/home/j/.config/pacha"));
    assert_eq!(paths.state, Path::new("/home/j/.local/state/pacha"));
}

#[test]
fn the_claude_code_folder_remembered_at_install_is_found_without_the_variable() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let nothing = |_: &str| None;
    let custom =
        |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| "/elsewhere/.claude-pro".to_string());
    assert_eq!(
        Paths::from_env(&home, nothing).registry,
        home.join(".claude").join("sessions"),
        "nothing remembered: the usual folder"
    );

    let installing = Paths::locate(&home, custom, false);
    installing
        .remember_claude(Some(Path::new("/elsewhere/.claude-pro")))
        .expect("remembered");
    assert_eq!(
        Paths::from_env(&home, nothing).registry,
        Path::new("/elsewhere/.claude-pro").join("sessions")
    );
    assert_eq!(
        Paths::from_env(&home, nothing).claude(),
        Path::new("/elsewhere/.claude-pro")
    );
    let other = |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| "/yet/another".to_string());
    assert_eq!(
        Paths::from_env(&home, other).registry,
        Path::new("/yet/another").join("sessions")
    );
    assert_eq!(
        Paths::locate(&home, nothing, false).registry,
        home.join(".claude").join("sessions")
    );

    installing.remember_claude(None).expect("forgotten");
    assert_eq!(
        Paths::from_env(&home, nothing).registry,
        home.join(".claude").join("sessions")
    );
    installing
        .remember_claude(None)
        .expect("forgetting twice is not an error");
}

#[test]
fn a_running_cat_is_recognized_by_its_lock() {
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    assert!(!paths.running(), "no lock: no cat");
    std::fs::create_dir_all(&paths.state).unwrap();
    let lock = std::fs::File::create(paths.state.join("pacha.lock")).unwrap();
    assert!(!paths.running(), "a lock nobody holds: the cat has stopped");
    patiently(|| lock.try_lock().ok()).expect("lock");
    assert!(paths.running(), "the lock is held: the cat is running");
    drop(lock);
    assert!(
        patiently(|| (!paths.running()).then_some(())).is_some(),
        "the lock let go: the cat has stopped"
    );
}

type Attempt = fn() -> Result<(), TryLockError>;

#[test]
fn a_lock_that_does_not_work_is_not_a_running_cat() {
    let [free, busy, broken]: [Attempt; 3] = [
        || Ok(()),
        || Err(TryLockError::WouldBlock),
        || Err(TryLockError::Error(std::io::Error::other("no locks here"))),
    ];
    for (attempt, cat) in [(free, false), (busy, true), (broken, false)] {
        assert_eq!(held(&attempt()), cat, "{:?}", attempt());
    }
    let running = "the cat is already running (only one at a time)";
    let named = "/state/pacha.lock: no locks here";
    let cases: [(&[Attempt], &str, usize); 5] = [
        (&[free], "taken", 1),
        (&[busy, free], "taken", 2),
        (&[broken], named, 1),
        (&[busy, broken], named, 2),
        (&[busy; 11], running, 11),
    ];
    for (answers, expected, tries) in cases {
        let mut asked = 0;
        let taken = insist(Path::new("/state/pacha.lock"), || {
            asked += 1;
            answers[asked - 1]()
        });
        let told = taken.map_or_else(|error| error.to_string(), |()| "taken".to_owned());
        assert_eq!((told.as_str(), asked), (expected, tries));
    }
}

#[test]
fn two_cats_in_a_row_are_told_apart() {
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    assert_eq!(paths.cat(), None, "no lock: no cat");
    let first = paths.take().unwrap();
    let a = paths.cat().expect("the first cat");
    drop(first);
    assert!(
        patiently(|| paths.cat().is_none().then_some(())).is_some(),
        "the first cat has stopped"
    );
    std::thread::sleep(Duration::from_millis(20));
    let _second = paths.take().unwrap();
    let b = paths.cat().expect("the second cat");
    assert_ne!(a, b);
}

#[test]
fn two_cats_in_the_same_tick_of_a_coarse_disk_are_told_apart() {
    let at = |milliseconds| UNIX_EPOCH + Duration::from_millis(milliseconds);
    for tick in [1, 2] {
        let kept = |date: SystemTime| {
            let seconds = date.duration_since(UNIX_EPOCH).unwrap().as_secs();
            UNIX_EPOCH + Duration::from_secs(seconds / tick * tick)
        };
        let (first, second) = (kept(at(10_200)), kept(at(10_900)));
        assert_eq!(first, second);
        let moved = told_apart(first, second).map(kept).expect("another date");
        assert_ne!(moved, first, "a disk that keeps {tick} s");
    }
    assert_eq!(told_apart(at(10_200), at(10_900)), None);
}

#[test]
fn a_second_start_does_not_pass_for_a_new_cat() {
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    let _cat = paths.take().unwrap();
    let taken = paths.cat();
    assert!(taken.is_some());
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(
        paths.take().map(drop).map_err(|error| error.to_string()),
        Err("the cat is already running (only one at a time)".to_owned())
    );
    assert_eq!(paths.cat(), taken);
}

#[cfg(unix)]
#[test]
fn a_refused_folder_of_the_exchange_is_named() {
    for name in ["run", "run/events", "run/requests", "run/status"] {
        let scratch = Scratch::new();
        let paths = layout(&scratch);
        assert!(paths.refused().is_none());
        assert!(!paths.runtime.exists(), "nothing is created");
        let folder = scratch.0.join(name);
        let elsewhere = scratch.0.join("elsewhere");
        std::fs::create_dir_all(&folder).unwrap();
        assert!(paths.refused().is_none(), "{name}");
        std::fs::rename(&folder, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
        let told = format!("{}: not a folder of this user", folder.display());
        let refused = paths.refused().map(|error| error.to_string());
        assert_eq!(refused, Some(told));
        std::fs::remove_dir(&elsewhere).unwrap();
        assert!(paths.refused().is_some(), "{name}, a dead link");
    }
}

fn patiently<T>(mut attempt: impl FnMut() -> Option<T>) -> Option<T> {
    let limit = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(value) = attempt() {
            return Some(value);
        }
        if Instant::now() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_briefly_refused_file_is_retried_when_asked() {
    let busy = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    let mut calls = 0;
    let patient = retrying(true, || {
        calls += 1;
        if calls < 3 { Err(busy()) } else { Ok(calls) }
    });
    assert_eq!(patient.unwrap(), 3, "two refusals, then it goes through");

    let mut calls = 0;
    let hasty = retrying(false, || -> std::io::Result<()> {
        calls += 1;
        Err(busy())
    });
    assert!(hasty.is_err());
    assert_eq!(calls, 1, "elsewhere, a refusal is a refusal");

    let mut calls = 0;
    let absent = retrying(true, || -> std::io::Result<()> {
        calls += 1;
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    });
    assert!(absent.is_err());
    assert_eq!(calls, 1, "a missing file is not a busy file");

    let mut calls = 0;
    let stubborn = retrying(true, || -> std::io::Result<()> {
        calls += 1;
        Err(busy())
    });
    assert!(stubborn.is_err());
    assert!(
        (2..=10).contains(&calls),
        "no endless retrying: {calls} attempts"
    );
}

#[test]
fn the_conductor_gets_all_its_paths() {
    let located = Paths::locate(Path::new("/home/j"), |_| None, true);
    let paths = located.for_brain();
    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    assert_eq!(paths.runtime, text(located.runtime.clone()));
    assert_eq!(paths.config, text(located.config.clone()));
    assert_eq!(paths.state, text(located.state.clone()));
    assert_eq!(paths.events, text(located.runtime.join("events")));
    assert_eq!(paths.status, text(located.runtime.join("status")));
    assert_eq!(paths.snapshot, text(located.runtime.join("state.json")));
    assert_eq!(paths.health, text(located.runtime.join("health.json")));
    assert_eq!(paths.overflow, text(located.runtime.join("overflow")));
    assert_eq!(paths.marker, text(located.state.join("starting")));
    assert_eq!(paths.stop, text(located.config.join("stop")));
    assert_eq!(paths.prefs, text(located.config.join("prefs.json")));
    assert_eq!(paths.names, text(located.state.join("names.json")));
    assert_eq!(
        paths.user_settings,
        text(located.config.join("settings.json"))
    );
    assert_eq!(
        paths.registry,
        text(Path::new("/home/j").join(".claude").join("sessions"))
    );
    assert_eq!(paths.data, "embedded:");
    #[cfg(unix)]
    assert_eq!(
        paths,
        pacha_core::host::Paths::new(
            &text(located.runtime.clone()),
            &text(located.config.clone()),
            &text(located.state.clone()),
            &text(located.registry.clone()),
            "embedded:",
        ),
        "under Unix, joining by path is joining by a slash"
    );
}

#[test]
fn files_are_read_written_and_listed() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("a/b");
    let file = scratch.path("a/b/note.json");
    assert_eq!(desk.kind(&folder).unwrap(), None);
    desk.ensure_folder(&folder).unwrap();
    assert_eq!(desk.kind(&folder).unwrap(), Some(Kind::Folder));
    assert_eq!(desk.read_bounded(&file, 100).unwrap(), None, "absent");

    desk.write_text(&file, "héllo wörld").unwrap();
    assert_eq!(desk.kind(&file).unwrap(), Some(Kind::File));
    assert_eq!(
        desk.read_bounded(&file, 100).unwrap().as_deref(),
        Some("héllo wörld")
    );
    assert_eq!(
        desk.read_bounded(&file, 4)
            .unwrap()
            .unwrap()
            .chars()
            .count(),
        3,
        "bounded in bytes"
    );
    let hello = scratch.path("a/hello.txt");
    desk.write_text(&hello, "héllo").unwrap();
    assert_eq!(
        desk.read_bounded(&hello, 2).unwrap().as_deref(),
        Some("h\u{FFFD}"),
        "cut in the middle of the é"
    );
    assert_eq!(desk.read_tail(&hello, 2).unwrap().as_deref(), Some("lo"));
    let listed = desk.list(&folder).unwrap();
    assert_eq!(listed.len(), 1, "no leftover temporary file: {listed:?}");
    assert_eq!(listed[0].name, "note.json");
    assert!(listed[0].mtime > clock::now() - Millis(60_000));

    desk.remove(&file).unwrap();
    desk.remove(&file).unwrap();
    assert_eq!(desk.list(&folder).unwrap(), []);
    assert_eq!(desk.list(&scratch.path("nowhere")).unwrap(), []);
}

#[cfg(unix)]
#[test]
fn the_desk_makes_a_private_folder() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("run");
    desk.ensure_private_folder(&folder).unwrap();
    assert_eq!(super::common::mode(&folder), 0o700);
    let link = scratch.path("link");
    std::os::unix::fs::symlink(&folder, &link).unwrap();
    let refused = desk.ensure_private_folder(&link).unwrap_err();
    assert_eq!(refused.0, format!("{link}: not a folder of this user"));
}

#[test]
fn shipped_data_is_read_from_the_executable() {
    let mut desk = quiet_desk();
    assert_eq!(desk.kind("embedded:").unwrap(), Some(Kind::Folder));
    let settings = desk
        .read_bounded("embedded:/settings.json", 65536)
        .unwrap()
        .unwrap();
    let parsed: Value = serde_json::from_str(&settings).unwrap();
    assert_eq!(parsed["life"], "lively");
    let french = desk
        .read_bounded("embedded:/languages/fr.json", 65536)
        .unwrap()
        .unwrap();
    assert!(french.contains("polite"));
    let japanese = desk
        .read_bounded("embedded:/languages/ja.json", 65536)
        .unwrap()
        .unwrap();
    assert!(japanese.contains("日本語"));
    assert_eq!(
        desk.read_bounded("embedded:/languages/xx.json", 65536)
            .unwrap(),
        None
    );
    assert_eq!(desk.read_bounded("embedded:/secret", 10).unwrap(), None);
}

#[test]
fn a_file_written_in_a_watched_folder_is_reported() {
    let _alone = alone();
    let scratch = Scratch::new();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = woken.clone();
    let mut desk = Desk::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    desk.verbose = false;
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.watch(&folder).unwrap();
    assert!(watch.0 > 0);

    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "1.json", ChangeKind::Written);
    assert!(seen.iter().all(|change| change.watch == watch));
    assert!(woken.load(Ordering::SeqCst) > 0, "the window is woken");

    write_text(&scratch.path("events/2.json"), "{\"a\":1}").unwrap();
    wait_for(&mut desk, "2.json", ChangeKind::Written);

    std::fs::remove_file(scratch.0.join("events/1.json")).unwrap();
    wait_for(&mut desk, "1.json", ChangeKind::Deleted);

    desk.unwatch(watch);
    assert_eq!(desk.watch_count(), 0);
    std::fs::write(scratch.0.join("events/3.json"), "{}").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(desk.changes().is_empty(), "nothing more after unwatching");
}

#[test]
fn a_watched_folder_that_disappears_is_reported_and_forgotten() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("watched");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.watch(&folder).unwrap();
    std::fs::remove_dir(&folder).unwrap();
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(2)
        && !seen
            .iter()
            .any(|change: &Change| change.kind == ChangeKind::Gone)
    {
        seen.extend(desk.changes());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        seen.contains(&Change {
            watch,
            name: String::new(),
            kind: ChangeKind::Gone
        }),
        "{seen:?}"
    );
    assert_eq!(desk.watch_count(), 0);
}

#[test]
fn watching_a_missing_folder_is_a_reported_error() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("absent");
    let error = desk.watch(&folder).unwrap_err();
    assert!(
        error.0.starts_with(&format!("cannot watch {folder}: ")),
        "{error:?}"
    );
    assert_eq!(desk.watch_count(), 0);
}

#[cfg(target_os = "linux")]
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
fn inotify_instances() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .flatten()
        .filter(|entry| {
            std::fs::read_link(entry.path())
                .is_ok_and(|target| target.to_string_lossy().contains("inotify"))
        })
        .count()
}

#[cfg(target_os = "linux")]
fn settled_instances() -> usize {
    patiently(|| (inotify_instances() == 0).then_some(0)).unwrap_or_else(inotify_instances)
}

#[cfg(target_os = "linux")]
#[test]
fn all_folders_share_a_single_system_watcher() {
    let _alone = alone();
    let scratch = Scratch::new();
    let before = settled_instances();
    let mut desk = quiet_desk();
    let mut ids = Vec::new();
    for name in ["events", "registry", "config"] {
        std::fs::create_dir_all(scratch.0.join(name)).unwrap();
        ids.push(desk.watch(&scratch.path(name)).unwrap());
    }
    assert_eq!(
        inotify_instances(),
        before + 1,
        "a single one for three folders"
    );
    std::fs::write(scratch.0.join("registry/9.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "9.json", ChangeKind::Written);
    assert!(
        seen.iter().all(|change| change.watch == ids[1]),
        "the change goes to the right folder: {seen:?}"
    );
    std::fs::write(scratch.0.join("config/settings.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "settings.json", ChangeKind::Written);
    assert!(seen.iter().all(|change| change.watch == ids[2]), "{seen:?}");
    for id in ids {
        desk.unwatch(id);
    }
    assert_eq!(desk.watch_count(), 0);
    assert!(
        patiently(|| (inotify_instances() == before).then_some(())).is_some(),
        "nothing left to watch: the watcher is given back to the system"
    );
}

#[test]
fn if_the_system_refuses_to_watch_the_cat_polls_the_folder() {
    let _alone = alone();
    let scratch = Scratch::new();
    #[cfg(target_os = "linux")]
    let before = settled_instances();
    let mut desk = quiet_desk();
    desk.force_polling();
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.watch(&folder).unwrap();
    assert!(watch.0 > 0);
    #[cfg(target_os = "linux")]
    assert_eq!(
        inotify_instances(),
        before,
        "it really is the fallback: no system watcher is taken"
    );
    let started = Instant::now();
    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "1.json", ChangeKind::Written);
    assert!(
        seen.iter().any(|change| change.kind == ChangeKind::Changed),
        "{seen:?}"
    );
    println!(
        "fallback: file seen in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    desk.unwatch(watch);
    assert_eq!(desk.watch_count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_state_is_read() {
    use pacha_core::reader::{ProcStat, ProcState};
    let mut desk = quiet_desk();
    let own = desk
        .process_info(u64::from(std::process::id()))
        .unwrap()
        .unwrap();
    assert_eq!(own.state, ProcState::Running);
    assert!(own.start_time.parse::<u64>().is_ok(), "{own:?}");
    assert!(own.ppid.is_some_and(|parent| parent > 0.0), "{own:?}");
    assert_eq!(
        desk.process_info(4_000_000_000).unwrap(),
        Some(ProcStat {
            state: ProcState::Missing,
            start_time: String::new(),
            ppid: None
        })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_stat_line_tells_a_suspended_or_ended_process_whatever_its_name() {
    use pacha_core::reader::{ProcStat, ProcState};
    use pacha_desk::process::parse_stat;
    let mut fields: Vec<String> = (4..53).map(|field| field.to_string()).collect();
    fields[18] = "9655".to_owned();
    let fields = fields.join(" ");
    for name in ["claude", "my (odd) name", "a) T 7 (b", ") Z"] {
        for (letter, state) in [
            ("R", ProcState::Running),
            ("S", ProcState::Running),
            ("T", ProcState::Stopped),
            ("t", ProcState::Stopped),
            ("Z", ProcState::Missing),
            ("X", ProcState::Missing),
        ] {
            let line = format!("11533 ({name}) {letter} {fields}\n");
            let expected = ProcStat {
                state,
                start_time: "9655".to_owned(),
                ppid: Some(4.0),
            };
            assert_eq!(parse_stat(&line), Some(expected), "{line}");
        }
    }
    for unreadable in ["", "11533", "11533 (claude)", "11533 (claude) S 4 5"] {
        assert_eq!(parse_stat(unreadable), None, "{unreadable}");
    }
}

#[cfg(unix)]
#[test]
fn a_process_state_can_also_be_asked_from_ps() {
    use pacha_core::reader::ProcState;
    use pacha_desk::process::process_info_by_ps;
    let state = |pid: u32| process_info_by_ps(u64::from(pid)).map(|info| info.state);
    let own = process_info_by_ps(u64::from(std::process::id())).unwrap();
    assert_eq!(own.state, ProcState::Running, "{own:?}");
    assert!(own.ppid.is_some_and(|parent| parent > 0.0), "{own:?}");
    assert_eq!(
        own.start_time, "",
        "no start time comparable to the registry one"
    );
    assert_eq!(state(4_000_000), Some(ProcState::Missing));

    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("sleep");
    let pid = child.id().to_string();
    let signal = |name: &str| {
        std::process::Command::new("kill")
            .args([name, &pid])
            .status()
            .expect("kill")
            .success()
    };
    assert!(signal("-STOP"));
    let started = Instant::now();
    let mut stopped = state(child.id());
    while stopped != Some(ProcState::Stopped) && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
        stopped = state(child.id());
    }
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(stopped, Some(ProcState::Stopped));
    assert_eq!(
        state(child.id()),
        Some(ProcState::Missing),
        "ended and reaped: missing"
    );
}
