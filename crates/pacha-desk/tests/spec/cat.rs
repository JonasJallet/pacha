#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a failed step fails the test"
)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::common::{Scratch, alone, layout, quiet_desk};
use pacha_core::brain::{Action, Input, Output, Probe};
use pacha_core::host::{Change, ChangeKind, WatchId};
use pacha_core::time::Millis;
use pacha_desk::cat::{Cat, Driven, ROUNDS, pump, wait};
use pacha_desk::clock;
use pacha_desk::files::write_text;
use pacha_desk::paths::Paths;
use pacha_desk::setup::{self, Setup};
use serde_json::{Value, json};

const QUIET: &str = r#"{"settleMs": 60, "gapMs": 60, "life": "frozen"}"#;
const SHOP: &str = "aaaaaaaa-0000-4000-8000-000000000002";

type Views = Vec<(&'static str, Value)>;

fn call(output: &Output) -> (&'static str, Value) {
    let method = match output {
        Output::Create(_) => "create",
        Output::View(_) => "update",
        Output::ShowBubble(_) => "showBubble",
        Output::HideBubble(_) => "hideBubble",
        Output::StartPlay => "startPlay",
        Output::StartYarn => "startYarn",
        Output::ResetHome => "resetHome",
        Output::Settings(_) => "applySettings",
        Output::Prefs(_) => "applyPrefs",
        Output::Destroy => "destroy",
        Output::Cat(_) | Output::Stopped => panic!("not a view: {output:?}"),
    };
    let data = serde_json::to_value(output).unwrap();
    (method, data.get("value").cloned().unwrap_or_default())
}

fn taken(cat: &mut Cat) -> Views {
    cat.take_views().iter().map(call).collect()
}

struct Script {
    deadlines: VecDeque<Option<Millis>>,
    seen: Vec<(Input, Millis)>,
}

impl Script {
    fn new(deadlines: &[Option<Millis>]) -> Script {
        Script {
            deadlines: deadlines.iter().copied().collect(),
            seen: Vec::new(),
        }
    }
}

impl Driven for Script {
    fn handle(&mut self, input: Input, now: Millis) {
        if input == Input::Timer {
            self.deadlines.pop_front();
        }
        self.seen.push((input, now));
    }

    fn next_deadline(&self) -> Option<Millis> {
        self.deadlines.front().copied().flatten()
    }
}

fn change(name: &str) -> Change {
    Change {
        watch: WatchId(1),
        name: name.to_owned(),
        kind: ChangeKind::Written,
    }
}

fn ticking() -> impl FnMut() -> Millis {
    let mut tick = 0;
    move || {
        tick += 1;
        Millis(tick)
    }
}

fn settled(scratch: &Scratch, settings: &str) -> Paths {
    let paths = layout(scratch);
    std::fs::create_dir_all(paths.runtime.join("events")).unwrap();
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("settings.json"), settings).unwrap();
    paths
}

fn has(views: &[(&'static str, Value)], method: &str) -> bool {
    views.iter().any(|(called, _)| *called == method)
}

fn position(views: &[(&'static str, Value)], wanted: impl Fn(&str, &Value) -> bool) -> usize {
    views
        .iter()
        .position(|(method, data)| wanted(method, data))
        .unwrap()
}

fn first<'a>(views: &'a [(&'static str, Value)], method: &str) -> &'a Value {
    &views
        .iter()
        .find(|(called, _)| *called == method)
        .unwrap()
        .1
}

fn live(
    cat: &mut Cat,
    limit: Duration,
    mut done: impl FnMut(&[(&'static str, Value)], &[Value]) -> bool,
) -> (Views, Vec<Value>) {
    let started = Instant::now();
    let (mut views, mut commands) = (Vec::new(), Vec::new());
    while started.elapsed() < limit {
        cat.pump();
        views.extend(taken(cat));
        commands.extend(
            cat.take_commands()
                .iter()
                .map(|command| serde_json::to_value(command).unwrap()),
        );
        if done(&views, &commands) {
            return (views, commands);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "timed out, views: {:?}",
        views.iter().map(|(method, _)| *method).collect::<Vec<_>>()
    );
}

fn session<'a>(board: &'a Value, id: &str) -> &'a Value {
    board["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|line| line["id"] == id)
        .unwrap()
}

#[test]
fn changes_go_in_one_by_one_in_arrival_order_before_the_timers() {
    let mut script = Script::new(&[Some(Millis(5)), None]);
    pump(
        &mut script,
        vec![change("b.json"), change("a.json")],
        || Millis(10),
    );
    assert_eq!(
        script.seen,
        [
            (Input::Changed(change("b.json")), Millis(10)),
            (Input::Changed(change("a.json")), Millis(10)),
            (Input::Timer, Millis(10)),
        ]
    );
    pump(&mut script, Vec::new(), || Millis(10));
    assert_eq!(script.seen.len(), 3, "no deadline, no timer");
}

#[test]
fn timers_ring_while_due_and_stop_after_fifty_rounds() {
    assert_eq!(ROUNDS, 50);
    let mut always = Script::new(&[Some(Millis(0)); 100]);
    pump(&mut always, Vec::new(), ticking());
    let expected: Vec<(Input, Millis)> = (1..=50).map(|at| (Input::Timer, Millis(at))).collect();
    assert_eq!(always.seen, expected, "a fresh time for each timer");
    assert_eq!(
        always.next_deadline(),
        Some(Millis(0)),
        "still due, it rings at the next pump"
    );

    let mut twice = Script::new(&[Some(Millis(0)), Some(Millis(0)), None]);
    pump(&mut twice, vec![change("a.json")], ticking());
    assert_eq!(
        twice.seen,
        [
            (Input::Changed(change("a.json")), Millis(1)),
            (Input::Timer, Millis(2)),
            (Input::Timer, Millis(3)),
        ]
    );
}

#[test]
fn the_wait_is_counted_in_whole_milliseconds() {
    assert_eq!(
        wait(Some(Millis(1_000)), Millis(1_250), None),
        Some(Duration::ZERO)
    );
    assert_eq!(
        wait(Some(Millis(1_300)), Millis(1_250), None),
        Some(Duration::from_millis(50))
    );
    assert_eq!(
        wait(
            Some(Millis(1_300)),
            Millis(1_250),
            Some(Duration::from_millis(10))
        ),
        Some(Duration::from_millis(10))
    );
    assert_eq!(
        wait(
            Some(Millis(1_300)),
            Millis(1_250),
            Some(Duration::from_millis(80))
        ),
        Some(Duration::from_millis(50))
    );
    assert_eq!(
        wait(None, Millis(0), Some(Duration::from_millis(10))),
        Some(Duration::from_millis(10))
    );
    assert_eq!(wait(None, Millis(0), None), None);
    assert_eq!(
        wait(Some(Millis(i64::MAX)), Millis(i64::MIN), None),
        Some(Duration::from_millis(u64::try_from(i64::MAX).unwrap()))
    );
}

#[test]
fn the_whole_cat_reads_an_event_on_disk_and_announces_it() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = settled(
        &scratch,
        r#"{"settleMs": 60, "gapMs": 60, "life": "frozen", "height": 200}"#,
    );
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    let (views, commands) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "update")
    });
    assert_eq!(views[0].0, "create");
    assert_eq!(
        views[0].1["settings"]["height"], 200,
        "the user settings are read"
    );
    assert_eq!(
        commands[0],
        json!({"type": "pose", "name": "loaf", "seconds": 0, "ease": "inout"})
    );
    let Probe::Running {
        alive: true,
        watches,
        ..
    } = cat.probe()
    else {
        panic!("the cat runs");
    };
    assert_eq!(watches, 2, "events and config, the scratch has no registry");
    assert_eq!(
        watches,
        cat.desk().watch_count(),
        "at rest, the brain's watches are the desk's"
    );

    let event = json!({
        "session_id": "aaaaaaaa-0000-4000-8000-000000000001", "cwd": "/home/demo/Dev/game",
        "hook_event_name": "Stop", "last_assistant_message": "The shader compiles.",
    });
    write_text(&scratch.path("run/events/77.json"), &event.to_string()).unwrap();
    let (views, commands) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "showBubble")
    });
    let bubble = first(&views, "showBubble");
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

    let Probe::Running {
        errors, last_error, ..
    } = cat.probe()
    else {
        panic!("the cat runs");
    };
    assert_eq!(errors, 0, "{last_error:?}");
    cat.stop();
    assert!(cat.stopped());
    assert!(
        paths.runtime.join("state.json").exists(),
        "the state is saved"
    );
    assert_eq!(cat.desk().watch_count(), 0);
    assert_eq!(cat.wait(), None, "a stopped cat asks for no wake-up");
}

#[test]
fn the_stop_file_keeps_the_cat_from_starting() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    std::fs::create_dir_all(&paths.config).unwrap();
    std::fs::write(paths.config.join("stop"), "").unwrap();
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    let started = Instant::now();
    while !cat.stopped() && started.elapsed() < Duration::from_secs(2) {
        cat.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(cat.stopped(), "the cat stops by itself");
    assert!(!has(&taken(&mut cat), "create"), "no view is created");
}

#[test]
fn the_cat_says_when_output_awaits_the_window() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = settled(&scratch, r#"{"life": "frozen"}"#);
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    assert!(cat.has_output(), "start leaves the view to create");
    live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "update")
    });
    cat.take_views();
    cat.take_commands();
    assert!(!cat.has_output(), "everything was taken");

    cat.action(Action::Play);
    assert!(cat.has_output(), "the game request awaits the window");
    assert!(has(&taken(&mut cat), "startPlay"));
    cat.stop();
}

#[test]
fn the_cat_reads_its_wiring_beside_the_registry() {
    let _alone = alone();
    let hooked = Scratch::new();
    let paths = settled(&hooked, QUIET);
    let claude = hooked.0.join("claude");
    std::fs::create_dir_all(&claude).unwrap();
    let setup = Setup {
        exe: hooked.0.join("bin").join("pacha"),
        settings: claude.join("settings.json"),
        config: paths.config.clone(),
        windows: false,
    };
    setup::install(&setup, false).unwrap();
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    let (views, _) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "applyPrefs")
    });
    assert_eq!(first(&views, "applyPrefs")["hooked"], true);
    cat.stop();

    let unhooked = Scratch::new();
    let paths = settled(&unhooked, QUIET);
    std::fs::create_dir_all(unhooked.0.join("claude")).unwrap();
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    let offered = |method: &str, data: &Value| method == "showBubble" && data["kind"] == "hookup";
    let (views, _) = live(&mut cat, Duration::from_secs(5), |views, _| {
        views.iter().any(|(method, data)| offered(method, data))
    });
    assert_eq!(first(&views, "applyPrefs")["hooked"], false);
    assert!(
        position(&views, |method, _| method == "applyPrefs") < position(&views, offered),
        "the wiring is read, then the hookup offered"
    );
    cat.stop();
}

#[test]
fn a_settings_change_reaches_the_window_typed() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = settled(&scratch, QUIET);
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "update")
    });
    write_text(
        &scratch.path("config/settings.json"),
        r#"{"life": "frozen", "height": 200}"#,
    )
    .unwrap();
    let (views, _) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "applySettings")
    });
    assert_eq!(
        first(&views, "applySettings").to_string(),
        r#"{"height":200,"marginRight":48,"marginBottom":0}"#
    );
    cat.stop();
}

#[test]
fn files_left_by_0_9_2_are_read() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = layout(&scratch);
    for folder in [&paths.runtime, &paths.config, &paths.state] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let t = clock::now().0;
    let files = [
        (
            "config/prefs.json",
            r#"{"coat": "ginger", "pattern": "tabby", "sound": false, "volume": 40, "closeMs": 20000, "language": "fr", "discreet": true, "home": {"screen": "DP-1", "fraction": 0.25}}"#.to_owned(),
        ),
        (
            "state/names.json",
            format!(
                r#"{{"version": 1, "names": {{"{SHOP}": {{"name": "Boutique", "seenAt": {}.375}}}}}}"#,
                t - 60_000
            ),
        ),
        (
            "run/state.json",
            format!(
                r#"{{"version": 1, "sessions": [{{"id": "{SHOP}", "state": "done", "since": {}.5, "lastEventAt": {}.75, "cwd": "/home/demo/Dev/shop", "tracked": true}}]}}"#,
                t - 90_001,
                t - 60_001
            ),
        ),
        ("state/starting", format!("{}.25", t - 5_000)),
    ];
    for (name, text) in &files {
        std::fs::write(scratch.path(name), text).unwrap();
    }

    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    let (views, _) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "update")
    });
    assert_eq!(views[0].0, "create");
    let creation = &views[0].1;
    assert_eq!(creation["safe"], true, "the interrupted start is seen");
    let prefs = &creation["prefs"];
    assert_eq!(
        (
            &prefs["coat"],
            &prefs["pattern"],
            &prefs["sound"],
            &prefs["volume"],
            &prefs["closeMs"],
            &prefs["language"],
            &prefs["discreet"],
        ),
        (
            &json!("ginger"),
            &json!("tabby"),
            &json!(false),
            &json!(40),
            &json!(20000),
            &json!("fr"),
            &json!(true),
        )
    );
    assert_eq!(
        creation["home"],
        json!({"screen": "DP-1", "fraction": 0.25})
    );
    let shop = session(first(&views, "update"), SHOP);
    assert_eq!(shop["since"], t - 90_001);
    assert_eq!(shop["nickname"], Value::Null, "discreet hides the nickname");
    assert_eq!(shop["name"], "shop");

    cat.action(Action::Discreet { value: false });
    let (views, _) = live(&mut cat, Duration::from_secs(3), |views, _| {
        has(views, "update")
    });
    assert_eq!(
        session(first(&views, "update"), SHOP)["nickname"],
        "Boutique"
    );
    let Probe::Running {
        errors, last_error, ..
    } = cat.probe()
    else {
        panic!("the cat runs");
    };
    assert_eq!(errors, 0, "{last_error:?}");
    cat.stop();
}

#[cfg(unix)]
#[test]
fn an_exchange_folder_that_became_a_link_is_not_touched() {
    for name in ["run", "run/events", "run/requests", "run/status"] {
        let scratch = Scratch::new();
        let paths = layout(&scratch);
        let documents = scratch.0.join("documents");
        std::fs::create_dir_all(&documents).unwrap();
        for file in ["letter.txt", "r1-1.json"] {
            std::fs::write(documents.join(file), "mine").unwrap();
        }
        let linked = scratch.0.join(name);
        std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&documents, &linked).unwrap();
        let cat = Cat::start_with(quiet_desk(), &paths, "test");
        assert_eq!(std::fs::read_dir(&documents).unwrap().count(), 2, "{name}");
        assert!(!paths.config.exists() && !paths.state.exists(), "{name}");
        let told = format!("{}: not a folder of this user", linked.display());
        assert!(
            matches!(
                cat.probe(),
                Probe::Running { alive: false, last_error: Some(error), .. } if error == told
            ),
            "{name}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_cleaning_stops_at_a_link_and_at_a_folder() {
    let _alone = alone();
    let scratch = Scratch::new();
    let paths = settled(&scratch, QUIET);
    let requests = paths.runtime.join("requests");
    let documents = scratch.0.join("documents");
    let old = paths.runtime.join("old.json.9.tmp");
    let folders = [documents.clone(), requests.join("r1-3.json"), old.clone()];
    for folder in &folders {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("letter.txt"), "mine").unwrap();
    }
    let letter = documents.join("letter.txt");
    for (target, name) in [(&documents, "r1-1.json"), (&letter, "r1-2.json")] {
        std::os::unix::fs::symlink(target, requests.join(name)).unwrap();
    }
    let interrupted = paths.runtime.join("state.json.9.tmp");
    std::fs::write(&interrupted, "rm -rf secret").unwrap();
    for path in [&old, &interrupted] {
        let opened = std::fs::File::open(path).unwrap();
        opened.set_modified(std::time::UNIX_EPOCH).unwrap();
    }
    let mut cat = Cat::start_with(quiet_desk(), &paths, "test");
    for folder in &folders {
        assert!(folder.join("letter.txt").exists(), "{}", folder.display());
    }
    let left: Vec<_> = std::fs::read_dir(&requests)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["r1-3.json"], "the links are gone");
    assert!(!interrupted.exists());
    cat.stop();
}
