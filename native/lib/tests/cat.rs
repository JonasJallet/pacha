#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a failed step fails the test"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_desk::files::write_text;
use pacha_desk::paths::Paths;
use pacha_lib::cat::Cat;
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
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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
    cat.desk().borrow_mut().desk.verbose = false;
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
    cat.desk().borrow_mut().desk.verbose = false;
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
    cat.desk().borrow_mut().desk.verbose = false;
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
