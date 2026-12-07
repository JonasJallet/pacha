#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a failed step fails the test"
)]
#![expect(
    clippy::cast_possible_truncation,
    reason = "the test values are small and whole"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_lib::brain::Host;
use pacha_lib::cat::Cat;
use pacha_lib::desk::{Change, Desk, Paths, now, retrying, write_text};
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);
static WATCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    WATCHING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        let folder = std::env::temp_dir().join(format!(
            "pacha-test-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        Scratch(folder)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn quiet_desk() -> Desk {
    let mut desk = Desk::new(|| {});
    desk.verbose = false;
    desk
}

fn wait_for(desk: &mut Desk, name: &str, kind: &str) -> Vec<Change> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(5) {
        let clock = desk.clock();
        seen.extend(desk.changes(clock));
        if seen
            .iter()
            .any(|change| change.name == name && change.kind == kind)
        {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no \"{kind}\" change for {name}, seen: {seen:?}");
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
    let paths = located.to_json();
    for key in [
        "runtime",
        "config",
        "state",
        "events",
        "status",
        "snapshot",
        "health",
        "overflow",
        "marker",
        "stop",
        "prefs",
        "names",
        "userSettings",
        "registry",
        "data",
    ] {
        assert!(
            paths[key].as_str().is_some_and(|path| !path.is_empty()),
            "path {key}"
        );
    }
    assert_eq!(
        Path::new(paths["events"].as_str().unwrap()),
        located.runtime.join("events")
    );
    assert_eq!(
        Path::new(paths["stop"].as_str().unwrap()),
        located.config.join("stop")
    );
    assert_eq!(
        Path::new(paths["names"].as_str().unwrap()),
        located.state.join("names.json")
    );
    assert_eq!(
        Path::new(paths["registry"].as_str().unwrap()),
        Path::new("/home/j").join(".claude").join("sessions")
    );
}

#[test]
fn files_are_read_written_and_listed() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("a/b");
    let file = scratch.path("a/b/note.json");
    assert_eq!(desk.call("kind", &[json!(folder)]).unwrap(), Value::Null);
    desk.call("ensureFolder", &[json!(folder)]).unwrap();
    assert_eq!(desk.call("kind", &[json!(folder)]).unwrap(), "folder");
    assert_eq!(
        desk.call("readBounded", &[json!(file), json!(100)])
            .unwrap(),
        Value::Null,
        "absent"
    );

    desk.call("writeText", &[json!(file), json!("héllo wörld")])
        .unwrap();
    assert_eq!(desk.call("kind", &[json!(file)]).unwrap(), "file");
    assert_eq!(
        desk.call("readBounded", &[json!(file), json!(100)])
            .unwrap(),
        "héllo wörld"
    );
    assert_eq!(
        desk.call("readBounded", &[json!(file), json!(4)])
            .unwrap()
            .as_str()
            .unwrap()
            .chars()
            .count(),
        3,
        "bounded in bytes"
    );
    let listed = desk.call("list", &[json!(folder)]).unwrap();
    assert_eq!(
        listed.as_array().unwrap().len(),
        1,
        "no leftover temporary file: {listed}"
    );
    assert_eq!(listed[0]["name"], "note.json");
    assert!(listed[0]["mtime"].as_f64().unwrap() > now() - 60_000.0);
    assert_eq!(listed[0]["size"], 13);

    desk.call("remove", &[json!(file)]).unwrap();
    desk.call("remove", &[json!(file)]).unwrap();
    assert_eq!(desk.call("list", &[json!(folder)]).unwrap(), json!([]));
    assert_eq!(
        desk.call("list", &[json!(scratch.path("nowhere"))])
            .unwrap(),
        json!([])
    );
    assert!(desk.call("read-minds", &[]).is_err());
    assert!(desk.call("readBounded", &[]).is_err(), "missing argument");
}

#[test]
fn shipped_data_is_read_from_the_executable() {
    let mut desk = quiet_desk();
    let settings = desk
        .call(
            "readBounded",
            &[json!("embedded:/settings.json"), json!(65536)],
        )
        .unwrap();
    let parsed: Value = serde_json::from_str(settings.as_str().unwrap()).unwrap();
    assert_eq!(parsed["life"], "lively");
    let french = desk
        .call(
            "readBounded",
            &[json!("embedded:/languages/fr.json"), json!(65536)],
        )
        .unwrap();
    assert!(french.as_str().unwrap().contains("polite"));
    let japanese = desk
        .call(
            "readBounded",
            &[json!("embedded:/languages/ja.json"), json!(65536)],
        )
        .unwrap();
    assert!(japanese.as_str().unwrap().contains("日本語"));
    assert_eq!(
        desk.call(
            "readBounded",
            &[json!("embedded:/languages/xx.json"), json!(65536)]
        )
        .unwrap(),
        Value::Null
    );
    assert_eq!(
        desk.call("readBounded", &[json!("embedded:/secret"), json!(10)])
            .unwrap(),
        Value::Null
    );
}

#[test]
fn alarms_ring_on_time_and_in_order() {
    let mut desk = quiet_desk();
    desk.call("arm", &[json!(1), json!(60)]).unwrap();
    desk.call("arm", &[json!(2), json!(20)]).unwrap();
    desk.call("arm", &[json!(3), json!(100_000)]).unwrap();
    let clock = desk.clock();
    assert_eq!(desk.due_alarms(clock), [] as [u32; 0]);
    let next = desk.next_wake().unwrap();
    assert!(
        (next - clock - 20.0).abs() < 5.0,
        "next wake in 20 ms: {}",
        next - clock
    );
    assert_eq!(desk.due_alarms(clock + 80.0), [2, 1]);
    assert_eq!(desk.alarm_count(), 1);
    desk.call("disarm", &[json!(3)]).unwrap();
    assert_eq!(desk.next_wake(), None);
}

#[test]
fn the_desk_clock_moves_forward_and_never_back() {
    let desk = quiet_desk();
    let first = desk.clock();
    std::thread::sleep(Duration::from_millis(15));
    let second = desk.clock();
    assert!(
        first >= 0.0 && second - first >= 14.0 && second - first < 500.0,
        "{first} then {second}"
    );
    assert!(second < 60_000.0 && now() > 1_600_000_000_000.0);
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
    let watch = desk
        .call("watch", &[json!(folder)])
        .unwrap()
        .as_u64()
        .unwrap() as u32;
    assert!(watch > 0);

    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "1.json", "written");
    assert!(seen.iter().all(|change| change.watch == watch));
    assert!(woken.load(Ordering::SeqCst) > 0, "the window is woken");

    write_text(&scratch.path("events/2.json"), "{\"a\":1}").unwrap();
    wait_for(&mut desk, "2.json", "written");

    std::fs::remove_file(scratch.0.join("events/1.json")).unwrap();
    wait_for(&mut desk, "1.json", "deleted");

    desk.call("unwatch", &[json!(watch)]).unwrap();
    assert_eq!(desk.watch_count(), 0);
    std::fs::write(scratch.0.join("events/3.json"), "{}").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let clock = desk.clock();
    assert!(
        desk.changes(clock).is_empty(),
        "nothing more after unwatching"
    );
}

#[test]
fn a_watched_folder_that_disappears_is_reported_and_forgotten() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("watched");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk
        .call("watch", &[json!(folder)])
        .unwrap()
        .as_u64()
        .unwrap() as u32;
    std::fs::remove_dir(&folder).unwrap();
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < Duration::from_secs(2)
        && !seen.iter().any(|change: &Change| change.kind == "gone")
    {
        let clock = desk.clock();
        seen.extend(desk.changes(clock));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        seen.contains(&Change {
            watch,
            name: String::new(),
            kind: "gone"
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
    let error = desk
        .call("watch", &[json!(scratch.path("absent"))])
        .unwrap_err();
    assert!(
        error.contains("cannot watch") && error.contains("absent"),
        "{error}"
    );
    assert_eq!(desk.watch_count(), 0);
}

#[cfg(target_os = "linux")]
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
        ids.push(
            desk.call("watch", &[json!(scratch.path(name))])
                .unwrap()
                .as_u64()
                .unwrap() as u32,
        );
    }
    assert_eq!(
        inotify_instances(),
        before + 1,
        "a single one for three folders"
    );
    std::fs::write(scratch.0.join("registry/9.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "9.json", "written");
    assert!(
        seen.iter().all(|change| change.watch == ids[1]),
        "the change goes to the right folder: {seen:?}"
    );
    std::fs::write(scratch.0.join("config/settings.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "settings.json", "written");
    assert!(seen.iter().all(|change| change.watch == ids[2]), "{seen:?}");
    for id in ids {
        desk.call("unwatch", &[json!(id)]).unwrap();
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
    desk.force_polling = true;
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk
        .call("watch", &[json!(folder)])
        .unwrap()
        .as_u64()
        .unwrap() as u32;
    assert!(watch > 0);
    #[cfg(target_os = "linux")]
    assert_eq!(
        inotify_instances(),
        before,
        "it really is the fallback: no system watcher is taken"
    );
    let started = Instant::now();
    std::fs::write(scratch.0.join("events/1.json"), "{}").unwrap();
    let seen = wait_for(&mut desk, "1.json", "written");
    assert!(
        seen.iter().any(|change| change.kind == "changed"),
        "{seen:?}"
    );
    println!(
        "fallback: file seen in {:.2} s",
        started.elapsed().as_secs_f64()
    );
    desk.call("unwatch", &[json!(watch)]).unwrap();
    assert_eq!(desk.watch_count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_state_is_read() {
    let mut desk = quiet_desk();
    let own = desk
        .call("processInfo", &[json!(std::process::id())])
        .unwrap();
    assert_eq!(own["state"], "running");
    assert!(
        own["startTime"]
            .as_str()
            .is_some_and(|start| start.parse::<u64>().is_ok()),
        "{own}"
    );
    assert!(own["ppid"].as_u64().unwrap() > 0);
    let nobody = desk
        .call("processInfo", &[json!(4_000_000_000u64)])
        .unwrap();
    assert_eq!(nobody["state"], "missing");
}

#[cfg(unix)]
#[test]
fn a_process_state_can_also_be_asked_from_ps() {
    use pacha_lib::desk::process_info_by_ps;
    let own = process_info_by_ps(u64::from(std::process::id()));
    assert_eq!(own["state"], "running", "{own}");
    assert!(
        own["ppid"].as_u64().is_some_and(|parent| parent > 0),
        "{own}"
    );
    assert_eq!(
        own["startTime"],
        Value::Null,
        "no start time comparable to the registry one"
    );
    assert_eq!(process_info_by_ps(4_000_000)["state"], "missing");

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
    let mut state = process_info_by_ps(u64::from(child.id()));
    while state["state"] != "stopped" && started.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
        state = process_info_by_ps(u64::from(child.id()));
    }
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(state["state"], "stopped", "{state}");
    assert_eq!(
        process_info_by_ps(u64::from(child.id()))["state"],
        "missing",
        "ended and reaped: missing"
    );
}

fn layout(scratch: &Scratch) -> Paths {
    Paths {
        runtime: scratch.0.join("run"),
        config: scratch.0.join("config"),
        state: scratch.0.join("state"),
        registry: scratch.0.join("claude/sessions"),
        volatile: true,
    }
}

fn live(
    cat: &Cat,
    limit: Duration,
    mut done: impl FnMut(&[(String, Value)], &[Value]) -> bool,
) -> (Vec<(String, Value)>, Vec<Value>) {
    let started = Instant::now();
    let (mut views, mut commands) = (Vec::new(), Vec::new());
    while started.elapsed() < limit {
        cat.pump().expect("pump");
        views.extend(cat.take_views());
        commands.extend(cat.take_commands());
        if done(&views, &commands) {
            return (views, commands);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "timed out, views: {:?}",
        views
            .iter()
            .map(|(method, _)| method.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_whole_cat_reads_an_event_on_disk_and_announces_it() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    std::fs::create_dir_all(paths.runtime.join("events")).unwrap();
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(
        paths.config.join("settings.json"),
        r#"{"settleMs": 60, "gapMs": 60, "life": "frozen"}"#,
    )
    .unwrap();

    let cat = Cat::new(|| {}).expect("cat");
    cat.desk().borrow_mut().verbose = false;
    cat.start(&paths, "test").expect("start");
    let (views, commands) = live(&cat, Duration::from_secs(3), |views, _| {
        views.iter().any(|(method, _)| method == "update")
    });
    assert_eq!(views[0].0, "create");
    assert_eq!(
        views[0].1["settings"]["settleMs"], 60,
        "the user settings are read"
    );
    assert_eq!(
        commands[0],
        json!({"type": "pose", "name": "loaf", "seconds": 0, "ease": "inout"})
    );
    assert!(
        cat.desk().borrow().alarm_count() <= 2,
        "{} alarms at rest",
        cat.desk().borrow().alarm_count()
    );

    let event = json!({
        "session_id": "aaaaaaaa-0000-4000-8000-000000000001", "cwd": "/home/demo/Dev/game",
        "hook_event_name": "Stop", "last_assistant_message": "The shader compiles.",
    });
    write_text(
        &paths.runtime.join("events/77.json").to_string_lossy(),
        &event.to_string(),
    )
    .unwrap();
    let (views, commands) = live(&cat, Duration::from_secs(3), |views, _| {
        views.iter().any(|(method, _)| method == "showBubble")
    });
    let bubble = &views
        .iter()
        .find(|(method, _)| method == "showBubble")
        .unwrap()
        .1;
    assert_eq!(bubble["kind"], "done");
    assert!(
        bubble["lines"].to_string().contains("The shader compiles"),
        "{bubble}"
    );
    assert!(
        commands.iter().any(|command| command["name"] == "happy"),
        "it gets up, happy: {commands:?}"
    );
    assert!(
        !paths.runtime.join("events/77.json").exists(),
        "the read event is removed from disk"
    );

    let probe = cat.probe().unwrap();
    assert_eq!(probe["errors"], 0, "{probe}");
    cat.stop().expect("stop");
    assert!(cat.stopped());
    assert!(
        paths.runtime.join("state.json").exists(),
        "the state is saved"
    );
    assert_eq!(cat.desk().borrow().watch_count(), 0);
    assert_eq!(cat.desk().borrow().alarm_count(), 0);
}

#[test]
fn the_stop_file_keeps_the_cat_from_starting() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("stop"), "").unwrap();
    let cat = Cat::new(|| {}).expect("cat");
    cat.desk().borrow_mut().verbose = false;
    cat.start(&paths, "test").expect("start");
    let started = Instant::now();
    while !cat.stopped() && started.elapsed() < Duration::from_secs(2) {
        cat.pump().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(cat.stopped(), "the cat stops by itself");
    assert!(
        cat.take_views()
            .iter()
            .all(|(method, _)| method != "create"),
        "no view is created"
    );
}

#[test]
fn the_cat_says_when_output_awaits_the_window() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    std::fs::create_dir_all(paths.runtime.join("events")).unwrap();
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("settings.json"), r#"{"life": "frozen"}"#).unwrap();
    let cat = Cat::new(|| {}).expect("cat");
    cat.desk().borrow_mut().verbose = false;
    assert!(!cat.has_output(), "nothing before start");
    cat.start(&paths, "test").expect("start");
    assert!(cat.has_output(), "start leaves the view to create");
    let _ = live(&cat, Duration::from_secs(3), |views, _| {
        views.iter().any(|(method, _)| method == "update")
    });
    cat.take_views();
    cat.take_commands();
    assert!(!cat.has_output(), "everything was taken");

    cat.action(json!({"type": "play"})).expect("gesture");
    assert!(cat.has_output(), "the game request awaits the window");
    assert!(
        cat.take_views()
            .iter()
            .any(|(method, _)| method == "startPlay")
    );
    cat.stop().expect("stop");
}
