use super::{
    A, B, PATHS, act, advance, boot, boot_first, created, deliver, english, health, hook, kinds,
    last_board, outputs, record, running, views,
};
use pacha_core::brain::{Action, Brain, Output};
use pacha_core::engine::Verdict;
use pacha_core::host::{ChangeKind, Level};
use pacha_core::ids::SessionId;
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use serde_json::json;

const C: &str = "cccccccc-0000-4000-8000-000000000003";

type Trigger = fn(&mut Brain<Memory>);

fn warnings(brain: &Brain<Memory>) -> Vec<&str> {
    brain
        .host()
        .logs()
        .iter()
        .filter(|(level, _)| *level == Level::Warn)
        .map(|(_, line)| line.as_str())
        .collect()
}

fn names_file(seen_at: i64) -> String {
    json!({"version": 1, "names": {A: {"name": "Shop", "seenAt": seen_at}}}).to_string()
}

fn prompt(brain: &mut Brain<Memory>, name: &str) {
    brain.host_mut().drop_file(
        &PATHS.events,
        name,
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(brain);
}

fn session_end(brain: &mut Brain<Memory>) {
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook(A, "SessionEnd", json!({"reason": "exit"})),
    );
    deliver(brain);
}

pub(super) fn status_file() -> String {
    format!("{}/{A}.json", PATHS.status)
}

fn start_failures() -> Vec<(Operation, &'static str, String, bool)> {
    let data = |name: &str| format!("{}/{name}", PATHS.data);
    let before_the_view = [
        (
            Operation::Kind,
            "kind",
            vec![
                PATHS.stop.clone(),
                PATHS.runtime.clone(),
                PATHS.registry.clone(),
                PATHS.overflow.clone(),
            ],
        ),
        (
            Operation::EnsureFolder,
            "ensureFolder",
            vec![
                PATHS.runtime.clone(),
                PATHS.events.clone(),
                format!("{}/requests", PATHS.runtime),
                PATHS.status.clone(),
                PATHS.config.clone(),
                PATHS.state.clone(),
            ],
        ),
        (
            Operation::ReadBounded,
            "readBounded",
            vec![
                data("settings.json"),
                PATHS.user_settings.clone(),
                PATHS.prefs.clone(),
                PATHS.snapshot.clone(),
                PATHS.marker.clone(),
                PATHS.names.clone(),
                data("languages/fr.json"),
                data("languages/en.json"),
                format!("{}/language-fr.json", PATHS.config),
            ],
        ),
    ];
    let after_the_view = [
        (
            Operation::Watch,
            "watch",
            vec![
                PATHS.events.clone(),
                PATHS.registry.clone(),
                PATHS.config.clone(),
            ],
        ),
        (
            Operation::List,
            "list",
            vec![PATHS.events.clone(), PATHS.registry.clone()],
        ),
        (
            Operation::ReadBounded,
            "readBounded",
            vec![format!("{}/101.json", PATHS.registry)],
        ),
    ];
    before_the_view
        .into_iter()
        .map(|group| (group, false))
        .chain(after_the_view.into_iter().map(|group| (group, true)))
        .flat_map(|((operation, name, paths), viewed)| {
            paths
                .into_iter()
                .map(move |path| (operation, name, path, viewed))
        })
        .collect()
}

fn check_start_failure(operation: Operation, name: &str, path: &str, viewed: bool) {
    let language = path.ends_with("/languages/en.json").then_some("en");
    let mut brain = boot_first(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
        if let Some(language) = language {
            world.set_default_language(Some(language.to_owned()));
        }
        world.fail(operation, path);
    });
    advance(&mut brain, 3000);
    let seen = outputs(&mut brain);
    let message = format!("simulated failure: {name} {path}");
    assert_eq!(
        brain.host().logs(),
        [(Level::Error, format!("[pacha] cannot start: {message}"))],
        "{message}"
    );
    let (alive, errors, last_error) = running(&brain);
    assert!(!alive, "{message}");
    assert_eq!(errors, 0, "{message}");
    assert_eq!(last_error.as_deref(), Some(message.as_str()));
    assert_eq!(created(&seen).is_some(), viewed, "{message}");
    let ends = if viewed {
        vec![Output::Destroy, Output::Stopped]
    } else {
        vec![Output::Stopped]
    };
    let tail = seen.get(usize::from(viewed)..).unwrap_or_default();
    assert_eq!(tail, ends.as_slice(), "{message}");
    assert_eq!(kinds(&seen), Vec::<&str>::new(), "no hello: {message}");
    assert_eq!(brain.host().watched(), Vec::<&str>::new(), "{message}");
    assert_eq!(brain.next_deadline(), None, "{message}");
    assert!(!brain.host().has(&PATHS.marker), "{message}");
    let report = brain.host().json(&PATHS.health);
    let field = |key: &str| report.as_ref().map(|report| report[key].clone());
    if viewed {
        assert_eq!(field("alive"), Some(json!(false)), "{message}");
        assert_eq!(field("lastError"), Some(json!(message)));
    } else {
        assert_eq!(report, None, "{message}");
    }
    assert_eq!(brain.host().has(&PATHS.snapshot), viewed, "{message}");
}

#[test]
fn each_start_failure_stops_the_cat() {
    let rows = start_failures();
    assert_eq!(rows.len(), 25);
    for (operation, name, path, viewed) in rows {
        check_start_failure(operation, name, &path, viewed);
    }
}

fn file_failures() -> [(String, Trigger); 7] {
    let events = |name: &str| format!("{}/{name}", PATHS.events);
    [
        (
            format!("simulated failure: readBounded {}", events("1.json")),
            |brain| {
                let path = format!("{}/1.json", PATHS.events);
                brain.host_mut().fail(Operation::ReadBounded, &path);
                prompt(brain, "1.json");
            },
        ),
        (
            format!("simulated failure: remove {}", events("1.json")),
            |brain| {
                let path = format!("{}/1.json", PATHS.events);
                brain.host_mut().fail(Operation::Remove, &path);
                prompt(brain, "1.json");
            },
        ),
        (
            format!("simulated failure: writeText {}", PATHS.snapshot),
            |brain| brain.host_mut().fail(Operation::WriteText, &PATHS.snapshot),
        ),
        (
            format!("simulated failure: writeText {}", PATHS.health),
            |brain| {
                brain.host_mut().fail(Operation::WriteText, &PATHS.health);
                brain
                    .host_mut()
                    .drop_file(&PATHS.events, "command-1.json", r#"{"pacha":"dump"}"#);
                deliver(brain);
            },
        ),
        (
            format!("simulated failure: writeText {}", PATHS.prefs),
            |brain| {
                brain.host_mut().fail(Operation::WriteText, &PATHS.prefs);
                act(brain, Action::Quiet { value: true });
            },
        ),
        (
            format!("simulated failure: writeText {}", PATHS.names),
            |brain| {
                prompt(brain, "1.json");
                advance(brain, 100);
                brain.host_mut().fail(Operation::WriteText, &PATHS.names);
                session_end(brain);
            },
        ),
        (
            format!(
                "simulated failure: readBounded {}/languages/en.json",
                PATHS.data
            ),
            |brain| {
                let path = format!("{}/languages/en.json", PATHS.data);
                brain.host_mut().fail(Operation::ReadBounded, &path);
                english(brain);
                assert_eq!(
                    brain.host().text(&PATHS.prefs),
                    Some(r#"{"language":"en"}"#),
                    "the choice is written before the language is read"
                );
            },
        ),
    ]
}

fn effect_failures() -> [(String, Trigger); 5] {
    [
        (
            format!("simulated failure: readBounded {}", status_file()),
            |brain| {
                brain
                    .host_mut()
                    .fail(Operation::ReadBounded, &status_file());
                prompt(brain, "1.json");
            },
        ),
        (
            format!("simulated failure: remove {}", status_file()),
            |brain| {
                brain.host_mut().fail(Operation::Remove, &status_file());
                prompt(brain, "1.json");
                advance(brain, 100);
                session_end(brain);
            },
        ),
        ("simulated failure: processInfo 101".to_owned(), |brain| {
            brain.host_mut().fail(Operation::ProcessInfo, "101");
            brain.host_mut().drop_file(
                &PATHS.registry,
                "101.json",
                &record(A, 101, json!({"status": "busy"})),
            );
            deliver(brain);
        }),
        (
            format!(
                "simulated failure: reply {}/requests/req-1.json",
                PATHS.runtime
            ),
            |brain| {
                let path = format!("{}/requests/req-1.json", PATHS.runtime);
                brain.host_mut().fail(Operation::Reply, &path);
                let request = json!({
                    "tool_name": "Bash", "tool_input": {"command": "ls"}, "pacha_request": "req-1"
                });
                brain.host_mut().drop_file(
                    &PATHS.events,
                    "1.json",
                    &hook(A, "PermissionRequest", request),
                );
                deliver(brain);
                advance(brain, 1000);
                let decision = Action::Decide {
                    request_id: "req-1".into(),
                    value: Verdict::Allow,
                };
                act(brain, decision);
            },
        ),
        ("simulated failure: processInfo 101".to_owned(), |brain| {
            brain.host_mut().drop_file(
                &PATHS.registry,
                "101.json",
                &record(A, 101, json!({"status": "busy"})),
            );
            deliver(brain);
            advance(brain, 3000);
            brain.host_mut().fail(Operation::ProcessInfo, "101");
            english(brain);
        }),
    ]
}

#[test]
fn each_failure_while_running_is_counted_once() {
    for (message, trigger) in file_failures().into_iter().chain(effect_failures()) {
        let mut brain = boot(|world| world.put(&PATHS.names, &names_file(T0.0 - 1000)));
        trigger(&mut brain);
        advance(&mut brain, 5000);
        let (alive, errors, last_error) = running(&brain);
        assert_eq!(errors, 1, "{message}: {last_error:?}");
        assert_eq!(last_error.as_deref(), Some(message.as_str()));
        assert!(alive, "{message}");
        assert_eq!(
            warnings(&brain),
            [format!("[pacha] error 1: {message}")],
            "{message}"
        );
        assert_eq!(brain.host().failures(), Vec::<&str>::new(), "{message}");
        brain.stop(brain.host().time());
    }
}

#[test]
fn a_registry_read_failure_drops_the_rest_of_the_batch() {
    let mut brain = boot(|_| {});
    outputs(&mut brain);
    let second = format!("{}/102.json", PATHS.registry);
    brain.host_mut().fail(Operation::ReadBounded, &second);
    for (id, pid) in [(A, 101), (B, 102), (C, 103)] {
        brain.host_mut().put(
            &format!("{}/{pid}.json", PATHS.registry),
            &record(id, pid, json!({"status": "busy"})),
        );
    }
    let reads = brain.host().reads();
    for pid in [101, 102, 103] {
        brain
            .host_mut()
            .emit(&PATHS.registry, &format!("{pid}.json"), ChangeKind::Written);
    }
    deliver(&mut brain);
    advance(&mut brain, 119);
    assert_eq!(brain.host().reads(), reads);
    assert_eq!(health(&brain).registry, 0);
    advance(&mut brain, 1);
    assert_eq!(
        brain.host().reads(),
        reads + 1,
        "only the first record is read"
    );
    let report = health(&brain);
    assert_eq!(report.registry, 1);
    assert_eq!(report.last_registry_at, Some(T0 + Millis(120)));
    let (alive, errors, last_error) = running(&brain);
    assert!(alive);
    assert_eq!(errors, 1);
    assert_eq!(
        last_error.as_deref(),
        Some(format!("simulated failure: readBounded {second}").as_str())
    );
    advance(&mut brain, 5000);
    assert_eq!(views(&outputs(&mut brain)), 0, "no pump");
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "Notification", json!({"message": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    let seen = outputs(&mut brain);
    let ids: Vec<&str> = last_board(&seen)
        .expect("a view")
        .view
        .sessions
        .iter()
        .map(|line| line.id.as_str())
        .collect();
    assert_eq!(ids, [A], "the third record is never read");
    assert_eq!(running(&brain).1, 1);
    brain.stop(brain.host().time());
}

#[test]
fn a_failing_title_read_is_only_logged() {
    let title = |id: &str| {
        format!(
            "[pacha] unreadable session title: simulated failure: readTail /home/.claude/projects/-home-x-Dev-shop/{id}.jsonl"
        )
    };
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
        world.fail(Operation::ReadTail, "/home/.claude/projects");
    });
    let seen = outputs(&mut brain);
    let (alive, errors, last_error) = running(&brain);
    assert!(alive);
    assert_eq!(errors, 0, "{last_error:?}");
    assert_eq!(warnings(&brain), [title(A)]);
    assert_eq!(brain.host().failures(), Vec::<&str>::new());
    let ids = |seen: &[Output]| -> Vec<SessionId> {
        last_board(seen)
            .expect("a view")
            .view
            .sessions
            .iter()
            .map(|line| line.id.clone())
            .collect()
    };
    assert_eq!(ids(&seen), [A]);
    brain.host_mut().drop_file(
        &PATHS.registry,
        "102.json",
        &record(B, 102, json!({"status": "busy"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 200);
    let seen = outputs(&mut brain);
    assert_eq!(running(&brain).1, 0);
    assert_eq!(warnings(&brain), [title(A), title(B)]);
    assert_eq!(views(&seen), 2);
    assert_eq!(ids(&seen), [A, B]);
    brain.stop(brain.host().time());
}

#[test]
fn ignored_failures_count_nothing_except_names_json() {
    let event = |n: u32| format!("{}/{n:03}.json", PATHS.events);
    let mut brain = boot(|world| {
        world.put(&PATHS.overflow, "");
        world.put(&PATHS.names, &names_file(T0.0 - 1000));
        let text = hook(A, "UserPromptSubmit", json!({"prompt": "x"}));
        for n in 1..=401 {
            world.put_at(&event(n), &text, T0 - Millis(10_000) + Millis(n.into()));
        }
        world.fail(Operation::Remove, &PATHS.overflow);
        world.fail(Operation::Remove, &event(1));
        world.fail(Operation::WriteText, &PATHS.marker);
        world.fail(Operation::Remove, &PATHS.marker);
    });
    let (alive, errors, last_error) = running(&brain);
    assert!(alive);
    assert_eq!(errors, 0, "{last_error:?}");
    let report = health(&brain);
    assert_eq!(report.events, 400);
    assert!(report.overflow);
    assert!(brain.host().has(&PATHS.overflow));
    assert!(brain.host().has(&event(1)), "the oldest one is left");
    assert!(!brain.host().has(&event(2)) && !brain.host().has(&event(401)));
    assert!(!brain.host().has(&PATHS.marker));
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_file(T0.0).as_str())
    );
    assert!(brain.host().logs().is_empty(), "{:?}", brain.host().logs());
    advance(&mut brain, 11_000);
    assert_eq!(running(&brain).1, 0);
    assert!(brain.host().has(&PATHS.snapshot));
    assert!(brain.host().logs().is_empty(), "{:?}", brain.host().logs());
    brain.host_mut().fail(Operation::WriteText, &PATHS.snapshot);
    brain.host_mut().fail(Operation::WriteText, &PATHS.health);
    brain.host_mut().fail(Operation::WriteText, &PATHS.names);
    let state = brain.host().text(&PATHS.snapshot).map(str::to_owned);
    brain.stop(brain.host().time());
    assert_eq!(
        brain.host().logs(),
        [(
            Level::Warn,
            format!(
                "[pacha] error 1: simulated failure: writeText {}",
                PATHS.names
            )
        )]
    );
    assert_eq!(brain.host().json(&PATHS.health), None);
    assert_eq!(brain.host().text(&PATHS.snapshot), state.as_deref());
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_file(T0.0).as_str())
    );
}
