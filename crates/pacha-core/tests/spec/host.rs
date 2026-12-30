use pacha_core::basics;
use pacha_core::engine::ReplyBody;
use pacha_core::host::{Change, ChangeKind, Entry, Host, HostError, Kind, Paths, WatchId};
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use serde_json::json;

fn failure(message: &str) -> HostError {
    HostError(message.to_owned())
}

fn entry(name: &str, mtime: i64) -> Entry {
    Entry {
        name: name.to_owned(),
        mtime: Millis(mtime),
    }
}

fn change(watch: u64, name: &str, kind: ChangeKind) -> Change {
    Change {
        watch: WatchId(watch),
        name: name.to_owned(),
        kind,
    }
}

fn names(world: &mut Memory, folder: &str) -> Vec<String> {
    world
        .list(folder)
        .unwrap_or_default()
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

#[test]
fn a_bounded_read_cuts_in_utf16_units() {
    let mut world = Memory::new(T0);
    world.put("/notes/f.txt", "ab😀cd");
    let cut = world.read_bounded("/notes/f.txt", 3).unwrap().unwrap();
    assert_eq!(cut, "ab\u{fffd}");
    assert_eq!(basics::utf16_len(&cut), 3);
    assert_eq!(
        world.read_bounded("/notes/f.txt", 4),
        Ok(Some("ab😀".to_owned()))
    );
    assert_eq!(
        world.read_bounded("/notes/f.txt", 2),
        Ok(Some("ab".to_owned()))
    );
    assert_eq!(
        world.read_bounded("/notes/f.txt", 100),
        Ok(Some("ab😀cd".to_owned()))
    );
    assert_eq!(
        world.read_bounded("/notes/f.txt", 0),
        Ok(Some(String::new()))
    );
    assert_eq!(world.read_bounded("/notes/none", 5), Ok(None));
    assert_eq!(world.reads(), 6);
}

#[test]
fn a_tail_read_keeps_the_last_units() {
    let mut world = Memory::new(T0);
    world.put("/notes/f.txt", "ab😀cd");
    let cut = world.read_tail("/notes/f.txt", 3).unwrap().unwrap();
    assert_eq!(cut, "\u{fffd}cd");
    assert_eq!(basics::utf16_len(&cut), 3);
    assert_eq!(
        world.read_tail("/notes/f.txt", 4),
        Ok(Some("😀cd".to_owned()))
    );
    assert_eq!(
        world.read_tail("/notes/f.txt", 2),
        Ok(Some("cd".to_owned()))
    );
    assert_eq!(
        world.read_tail("/notes/f.txt", 100),
        Ok(Some("ab😀cd".to_owned()))
    );
    assert_eq!(
        world.read_tail("/notes/f.txt", 0),
        Ok(Some("ab😀cd".to_owned()))
    );
    assert_eq!(world.read_tail("/notes/none", 5), Ok(None));
    assert_eq!(world.reads(), 0);
}

#[test]
fn writing_needs_the_parent_folder() {
    let mut world = Memory::new(T0);
    world.set_time(T0 + Millis(7000));
    assert_eq!(
        world.write_text("/x/y/f.txt", "one"),
        Err(failure("missing folder for /x/y/f.txt"))
    );
    assert!(!world.has("/x/y/f.txt"));
    world.ensure_folder("/x/y").unwrap();
    assert!(world.has("/x"));
    world.write_text("/x/y/f.txt", "one").unwrap();
    assert_eq!(world.text("/x/y/f.txt"), Some("one"));
    assert_eq!(
        world.list("/x/y"),
        Ok(vec![entry("f.txt", 1_800_000_007_000)])
    );
    world.write_text("/top.txt", "top").unwrap();
    assert_eq!(world.text("/top.txt"), Some("top"));
}

#[test]
fn the_listing_gives_files_then_folders_in_their_order() {
    let mut world = Memory::new(T0);
    world.set_time(T0 + Millis(5000));
    world.put("/d/b.json", "B");
    world.mkdir("/d/z");
    world.set_time(T0 + Millis(6000));
    world.put("/d/a.json", "A");
    world.mkdir("/d/sub/deep");
    world.set_time(T0 + Millis(9000));
    world.put("/d/b.json", "B2");
    world.put("/d/sub/inner.json", "I");
    assert_eq!(
        world.list("/d"),
        Ok(vec![
            entry("b.json", 1_800_000_009_000),
            entry("a.json", 1_800_000_006_000),
            entry("z", 1_800_000_000_000),
            entry("sub", 1_800_000_000_000),
        ])
    );
    assert_eq!(
        world.list("/d/sub"),
        Ok(vec![
            entry("inner.json", 1_800_000_009_000),
            entry("deep", 1_800_000_000_000),
        ])
    );
    assert_eq!(world.list("/nowhere"), Ok(vec![]));
    assert_eq!(world.kind("/d"), Ok(Some(Kind::Folder)));
    assert_eq!(world.kind("/d/a.json"), Ok(Some(Kind::File)));
    assert_eq!(world.kind("/d/none"), Ok(None));
}

#[test]
fn a_failure_rule_hits_its_operation_under_its_prefix() {
    let mut world = Memory::new(T0);
    world.put("/run/pacha/events/e.json", "E");
    world.put("/config/pacha/prefs.json", "P");
    world.fail(Operation::ReadBounded, "/run/pacha");
    assert_eq!(
        world.read_bounded("/run/pacha/events/e.json", 10),
        Err(failure(
            "simulated failure: readBounded /run/pacha/events/e.json"
        ))
    );
    assert_eq!(world.reads(), 0);
    assert_eq!(
        world.read_tail("/run/pacha/events/e.json", 10),
        Ok(Some("E".to_owned()))
    );
    assert_eq!(
        world.read_bounded("/config/pacha/prefs.json", 10),
        Ok(Some("P".to_owned()))
    );
    assert_eq!(world.kind("/run/pacha"), Ok(Some(Kind::Folder)));
    world.fail(Operation::Remove, "/run/pacha/events");
    assert_eq!(
        world.remove("/run/pacha/events/e.json"),
        Err(failure(
            "simulated failure: remove /run/pacha/events/e.json"
        ))
    );
    assert!(world.has("/run/pacha/events/e.json"));
    world.heal();
    assert_eq!(
        world.read_bounded("/run/pacha/events/e.json", 10),
        Ok(Some("E".to_owned()))
    );
    assert_eq!(world.reads(), 2);
}

#[test]
fn a_dropped_file_reaches_every_watch_of_its_folder() {
    let mut world = Memory::new(T0);
    assert_eq!(world.watch("/run/pacha/events"), Ok(WatchId(1)));
    assert_eq!(world.watch("/run/pacha/events"), Ok(WatchId(2)));
    assert_eq!(world.watch("/home/.claude/sessions"), Ok(WatchId(3)));
    world.drop_file("/run/pacha/events", "e1.json", r#"{"a":1}"#);
    assert_eq!(
        world.take_changes(),
        vec![
            change(1, "e1.json", ChangeKind::Written),
            change(2, "e1.json", ChangeKind::Written),
        ]
    );
    assert_eq!(world.take_changes(), vec![]);
    assert_eq!(world.text("/run/pacha/events/e1.json"), Some(r#"{"a":1}"#));
    assert_eq!(
        world.json("/run/pacha/events/e1.json"),
        Some(json!({"a": 1}))
    );
    world.unwatch(WatchId(1));
    world.emit("/run/pacha/events", "e1.json", ChangeKind::Changed);
    assert_eq!(
        world.take_changes(),
        vec![change(2, "e1.json", ChangeKind::Changed)]
    );
    assert_eq!(
        world.watched(),
        vec!["/run/pacha/events", "/home/.claude/sessions"]
    );
}

#[test]
fn a_folder_gone_ends_its_watch() {
    let mut world = Memory::new(T0);
    world.watch("/run/pacha/events").unwrap();
    world.watch("/run/pacha/events").unwrap();
    world.watch("/home/.claude/sessions").unwrap();
    world.emit("/run/pacha/events", "", ChangeKind::Gone);
    assert_eq!(
        world.take_changes(),
        vec![
            change(1, "", ChangeKind::Gone),
            change(2, "", ChangeKind::Gone),
        ]
    );
    assert_eq!(world.watched(), vec!["/home/.claude/sessions"]);
    world.drop_file("/run/pacha/events", "e2.json", "{}");
    assert_eq!(world.take_changes(), vec![]);
    world.drop_file("/home/.claude/sessions", "1.json", "{}");
    assert_eq!(
        world.take_changes(),
        vec![change(3, "1.json", ChangeKind::Written)]
    );
}

#[test]
fn an_unknown_process_is_running_without_a_start_time() {
    let mut world = Memory::new(T0);
    assert_eq!(
        world.process_info(4242),
        Ok(Some(ProcStat {
            state: ProcState::Running,
            start_time: String::new(),
            ppid: Some(1.0),
        }))
    );
    world.set_process(7, None);
    assert_eq!(world.process_info(7), Ok(None));
    let stopped = ProcStat {
        state: ProcState::Stopped,
        start_time: "123456".to_owned(),
        ppid: Some(1.0),
    };
    world.set_process(8, Some(stopped.clone()));
    assert_eq!(world.process_info(8), Ok(Some(stopped)));
}

#[test]
fn a_file_put_at_a_time_lists_with_that_time() {
    let mut world = Memory::new(T0);
    world.put_at("/home/.claude/sessions/100.json", "X", T0 - Millis(60_000));
    world.put_at("/home/.claude/sessions/200.json", "Y", T0 - Millis(600_000));
    world.set_time(T0 + Millis(1000));
    world.put("/home/.claude/sessions/300.json", "Z");
    assert_eq!(
        world.list("/home/.claude/sessions"),
        Ok(vec![
            entry("100.json", 1_799_999_940_000),
            entry("200.json", 1_799_999_400_000),
            entry("300.json", 1_800_000_001_000),
        ])
    );
}

#[test]
fn removing_a_folder_removes_the_files_below() {
    let mut world = Memory::new(T0);
    world.put("/r/a/one.json", "1");
    world.put("/r/a/sub/two.json", "2");
    world.put("/r/ab.json", "3");
    world.rmdir("/r/a");
    assert!(!world.has("/r/a"));
    assert!(!world.has("/r/a/one.json"));
    assert!(!world.has("/r/a/sub/two.json"));
    assert!(world.has("/r/a/sub"));
    assert!(world.has("/r/ab.json"));
    assert!(world.has("/r"));
    assert_eq!(
        world.list("/r"),
        Ok(vec![entry("ab.json", 1_800_000_000_000)])
    );
}

#[test]
fn a_file_removed_then_written_again_moves_to_the_end() {
    let mut world = Memory::new(T0);
    world.put("/d/a", "A");
    world.put("/d/b", "B");
    world.put("/d/c", "C");
    world.write_text("/d/a", "A2").unwrap();
    assert_eq!(names(&mut world, "/d"), ["a", "b", "c"]);
    world.remove("/d/a").unwrap();
    assert_eq!(names(&mut world, "/d"), ["b", "c"]);
    world.write_text("/d/a", "A3").unwrap();
    assert_eq!(names(&mut world, "/d"), ["b", "c", "a"]);
    assert_eq!(world.remove("/d/none"), Ok(()));
}

#[test]
fn watching_and_reading_a_process_can_fail_too() {
    let mut world = Memory::new(T0);
    world.fail(Operation::Watch, "/run/pacha");
    assert_eq!(
        world.watch("/run/pacha/events"),
        Err(failure("simulated failure: watch /run/pacha/events"))
    );
    assert_eq!(world.watched(), Vec::<&str>::new());
    assert_eq!(world.watch("/home/.claude/sessions"), Ok(WatchId(1)));
    world.fail(Operation::ProcessInfo, "12");
    assert_eq!(
        world.process_info(12),
        Err(failure("simulated failure: processInfo 12"))
    );
    assert_eq!(
        world.process_info(123),
        Err(failure("simulated failure: processInfo 123"))
    );
    assert!(world.process_info(7).is_ok());
    world.heal();
    assert_eq!(world.watch("/run/pacha/events"), Ok(WatchId(2)));
    assert!(world.process_info(12).is_ok());
}

#[test]
fn a_reply_is_written_as_a_request_file() {
    let mut world = Memory::new(T0);
    world.set_time(T0 + Millis(3000));
    assert!(!world.has("/run/pacha"));
    world
        .reply(
            "/run/pacha",
            &"r12-34".into(),
            &ReplyBody::Answer {
                label: "Oui".to_owned(),
            },
        )
        .unwrap();
    assert_eq!(
        world.text("/run/pacha/requests/r12-34.json"),
        Some(r#"{"decision":"answer","label":"Oui"}"#)
    );
    assert_eq!(world.kind("/run/pacha/requests"), Ok(Some(Kind::Folder)));
    assert_eq!(
        world.list("/run/pacha/requests"),
        Ok(vec![entry("r12-34.json", 1_800_000_003_000)])
    );
    world
        .write_reply(
            "/run/pacha",
            &"r56".into(),
            &json!({"decision": "allow", "n": 1.0, "big": 1e21}),
        )
        .unwrap();
    assert_eq!(
        world.text("/run/pacha/requests/r56.json"),
        Some(r#"{"decision":"allow","n":1,"big":1e+21}"#)
    );
    world
        .reply("/run/pacha", &"Not_An_Id".into(), &ReplyBody::Gone)
        .unwrap();
    assert_eq!(
        world.text("/run/pacha/requests/Not_An_Id.json"),
        Some(r#"{"decision":"gone"}"#)
    );
    world.fail(Operation::Reply, "/run/pacha/requests");
    assert_eq!(
        world.reply("/run/pacha", &"r78".into(), &ReplyBody::Allow),
        Err(failure(
            "simulated failure: reply /run/pacha/requests/r78.json"
        ))
    );
    assert!(!world.has("/run/pacha/requests/r78.json"));
}

#[test]
fn the_paths_derive_like_the_desk() {
    let paths = Paths::new(
        "/run/pacha",
        "/config/pacha",
        "/state/pacha",
        "/home/.claude/sessions",
        "/app/data",
    );
    let expected = json!({
        "runtime": "/run/pacha",
        "config": "/config/pacha",
        "state": "/state/pacha",
        "events": "/run/pacha/events",
        "status": "/run/pacha/status",
        "snapshot": "/run/pacha/state.json",
        "health": "/run/pacha/health.json",
        "overflow": "/run/pacha/overflow",
        "marker": "/state/pacha/starting",
        "stop": "/config/pacha/stop",
        "prefs": "/config/pacha/prefs.json",
        "names": "/state/pacha/names.json",
        "userSettings": "/config/pacha/settings.json",
        "registry": "/home/.claude/sessions",
        "data": "/app/data",
    });
    let written = serde_json::to_value(&paths).unwrap();
    assert_eq!(written, expected);
    assert_eq!(written.to_string(), expected.to_string());
}
