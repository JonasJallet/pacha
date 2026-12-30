use super::{
    A, B, PATHS, advance, boot, boot_first, created, deliver, health, hook, kinds, last_board,
    outputs, process, record, running, session_of, world_without_registry,
};
use pacha_core::brain::{Brain, Output, WindowSettings};
use pacha_core::conductor::Home;
use pacha_core::engine::{BadgeTone, Pose, SessionState};
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::reader::ProcState;
use pacha_core::time::Millis;
use serde_json::json;

fn watched(brain: &Brain<Memory>) -> Vec<String> {
    let mut folders: Vec<String> = brain
        .host()
        .watched()
        .into_iter()
        .map(str::to_owned)
        .collect();
    folders.sort();
    folders
}

fn sorted(folders: &[&str]) -> Vec<String> {
    let mut folders: Vec<String> = folders.iter().map(|&folder| folder.to_owned()).collect();
    folders.sort();
    folders
}

fn state_of(outputs: &[Output], id: &str) -> Option<SessionState> {
    session_of(outputs, id).map(|line| line.state)
}

#[test]
fn on_the_first_start_it_creates_its_folders_and_the_view_and_says_hello() {
    let mut brain = boot_first(|_| {});
    for folder in [&PATHS.events, &PATHS.status, &PATHS.config, &PATHS.state] {
        assert!(brain.host().has(folder), "folder {folder}");
    }
    let mut seen = outputs(&mut brain);
    let view = created(&seen).expect("view built");
    assert_eq!(
        view.settings,
        WindowSettings {
            height: 130.0,
            margin_right: 48.0,
            margin_bottom: 0.0,
            still: false,
        }
    );
    assert_eq!(
        brain.settings().expect("settings merged")["size"],
        json!(128)
    );
    assert!(!view.safe);
    assert_eq!(view.home, None);
    assert_eq!(
        watched(&brain),
        sorted(&[&PATHS.config, &PATHS.events, &PATHS.registry])
    );
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "no bubble before the settle delay"
    );
    advance(&mut brain, 1000);
    seen.extend(outputs(&mut brain));
    assert_eq!(kinds(&seen), ["hello"]);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn no_hello_when_the_cat_has_already_run() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 5000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), Vec::<&str>::new());
    assert_eq!(last_board(&seen).expect("a view").view.pose, Pose::Hidden);
    brain.stop(brain.host().time());
}

#[test]
fn without_a_registry_folder_it_does_not_watch_it_and_says_so() {
    let mut world = world_without_registry();
    world.mkdir(&PATHS.runtime);
    let mut brain = Brain::start(world, PATHS.clone(), "test", T0);
    assert_eq!(watched(&brain), sorted(&[&PATHS.config, &PATHS.events]));
    let probe = serde_json::to_value(brain.probe()).unwrap();
    assert_eq!(probe["health"]["registryFound"], json!(false));
    let seen = outputs(&mut brain);
    let health = &last_board(&seen).expect("a view").health;
    assert!(
        health.contains("registre des sessions introuvable"),
        "{health}"
    );
    brain.stop(T0);
}

#[test]
fn unreadable_data_prevents_the_start_without_an_exception() {
    let mut brain = boot(|world| {
        world.put(&format!("{}/languages/fr.json", PATHS.data), "{broken");
    });
    let seen = outputs(&mut brain);
    assert!(created(&seen).is_none());
    let (alive, _, _) = running(&brain);
    assert!(!alive);
    let failures = brain.host().failures();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("cannot start"), "{}", failures[0]);
    assert_eq!(
        seen.iter()
            .filter(|output| matches!(output, Output::Stopped))
            .count(),
        1
    );
}

#[test]
fn the_user_settings_and_preferences_are_read_at_start() {
    let mut brain = boot(|world| {
        world.put(&PATHS.user_settings, r#"{"size":144}"#);
        world.put(
            &PATHS.prefs,
            r#"{"discreet":true,"quiet":true,"home":0.25}"#,
        );
    });
    let seen = outputs(&mut brain);
    let view = created(&seen).expect("view built");
    assert_eq!(
        brain.settings().expect("settings merged")["size"],
        json!(144)
    );
    assert_eq!(
        view.home,
        Some(Home {
            screen: None,
            fraction: 0.25
        }),
        "the old number: a fraction on the primary screen"
    );
    let state = &last_board(&seen).expect("a view").view;
    assert!(state.discreet);
    assert!(state.quiet);
    brain.stop(T0);
}

#[test]
fn the_session_title_comes_from_the_end_of_its_transcript() {
    let journal = format!("/home/.claude/projects/-home-x-Dev-private/{A}.jsonl");
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(
                A,
                101,
                json!({"cwd": "/home/x/Dev/private", "name": "private-79"}),
            ),
        );
        world.put(
            &journal,
            &format!(
                "{{\"type\":\"user\"}}\n{{\"type\":\"ai-title\",\"aiTitle\":\"Invoice redesign\",\"sessionId\":\"{A}\"}}\n"
            ),
        );
    });
    let seen = outputs(&mut brain);
    let line = session_of(&seen, A);
    assert_eq!(
        line.map(|line| line.name.as_str()),
        Some("Invoice redesign"),
        "{line:?}"
    );
    brain.stop(T0);
}

#[test]
fn without_a_transcript_the_session_keeps_its_folder_name() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(
                A,
                101,
                json!({"cwd": "/home/x/Dev/private", "name": "private-79"}),
            ),
        );
    });
    let seen = outputs(&mut brain);
    assert_eq!(
        session_of(&seen, A).map(|line| line.name.as_str()),
        Some("private")
    );
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 0);
    brain.stop(T0);
}

#[test]
fn after_a_stop_no_summary_the_waiting_session_gets_its_bubble() {
    let mut brain = boot(|world| {
        world.put_at(
            &format!("{}/1.json", PATHS.events),
            &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
            T0 - Millis(60_000),
        );
        world.put_at(
            &format!("{}/2.json", PATHS.events),
            &hook(A, "Stop", json!({"last_assistant_message": "Done."})),
            T0 - Millis(30_000),
        );
        world.put_at(
            &format!("{}/3.json", PATHS.events),
            &hook(
                B,
                "PermissionRequest",
                json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
            ),
            T0 - Millis(20_000),
        );
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"statusUpdatedAt": T0.0 - 30_000})),
        );
        world.put(
            &format!("{}/102.json", PATHS.registry),
            &record(
                B,
                102,
                json!({"status": "waiting", "waitingFor": "permission prompt", "statusUpdatedAt": T0.0 - 20_000}),
            ),
        );
    });
    let mut seen = outputs(&mut brain);
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "nothing comes out during the replay"
    );
    assert_eq!(health(&brain).events, 3);
    assert_eq!(
        [1, 2, 3].map(|n| brain.host().has(&format!("{}/{n}.json", PATHS.events))),
        [false, false, false],
        "events read then removed"
    );
    assert_eq!(state_of(&seen, A), Some(SessionState::Done));
    assert_eq!(state_of(&seen, B), Some(SessionState::Permission));
    advance(&mut brain, 1000);
    seen.extend(outputs(&mut brain));
    assert_eq!(kinds(&seen), ["permission"]);
    let badge = last_board(&seen).and_then(|board| board.view.badge);
    assert_eq!(badge.map(|badge| badge.count), Some(2));
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn the_fresher_registry_corrects_what_old_events_say() {
    let mut brain = boot(|world| {
        world.put_at(
            &format!("{}/1.json", PATHS.events),
            &hook(
                A,
                "PermissionRequest",
                json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
            ),
            T0 - Millis(600_000),
        );
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(
                A,
                101,
                json!({"status": "idle", "statusUpdatedAt": T0.0 - 5000}),
            ),
        );
    });
    let seen = outputs(&mut brain);
    assert_eq!(
        state_of(&seen, A),
        Some(SessionState::Done),
        "the permission from ten minutes ago is no longer pending"
    );
    brain.stop(T0);
}

#[test]
fn pending_events_are_played_from_oldest_to_newest() {
    let mut brain = boot(|world| {
        world.put_at(
            &format!("{}/9.json", PATHS.events),
            &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
            T0 - Millis(50_000),
        );
        world.put_at(
            &format!("{}/1.json", PATHS.events),
            &hook(A, "Stop", json!({"last_assistant_message": "Finished."})),
            T0 - Millis(10_000),
        );
    });
    let seen = outputs(&mut brain);
    assert_eq!(state_of(&seen, A), Some(SessionState::Done));
    brain.stop(T0);
}

#[test]
fn the_board_shows_the_backlog_only_once_it_is_all_played() {
    let mut brain = boot(|world| {
        world.put_at(
            &format!("{}/9.json", PATHS.events),
            &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
            T0 - Millis(50_000),
        );
        world.put_at(
            &format!("{}/1.json", PATHS.events),
            &hook(A, "Stop", json!({"last_assistant_message": "Finished."})),
            T0 - Millis(10_000),
        );
    });
    let seen = outputs(&mut brain);
    let boards: Vec<Option<SessionState>> = seen
        .iter()
        .filter_map(|output| match output {
            Output::View(board) => Some(board),
            _ => None,
        })
        .map(|board| {
            board
                .view
                .sessions
                .iter()
                .find(|line| line.id == A)
                .map(|line| line.state)
        })
        .collect();
    assert_eq!(boards, [Some(SessionState::Done)], "{seen:?}");
    brain.stop(T0);
}

#[test]
fn a_registry_session_whose_process_is_gone_is_forgotten() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
        world.set_process(101, Some(process(ProcState::Missing)));
    });
    let seen = outputs(&mut brain);
    assert!(last_board(&seen).is_some(), "a view");
    assert_eq!(session_of(&seen, A), None);
    brain.stop(T0);
}

#[test]
fn an_unknown_start_time_does_not_make_the_session_forgotten() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
        world.set_process(101, Some(process(ProcState::Running)));
    });
    let seen = outputs(&mut brain);
    assert_eq!(state_of(&seen, A), Some(SessionState::Busy));
    brain.stop(T0);
}

#[test]
fn the_state_carries_over_from_one_start_to_the_next() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    let seen = outputs(&mut brain);
    assert_eq!(state_of(&seen, A), Some(SessionState::Busy));
    let now = brain.host().time();
    brain.stop(now);
    assert!(
        brain.host().json(&PATHS.snapshot).is_some(),
        "state saved on stop"
    );
    let mut next = Brain::start(brain.host().clone(), PATHS.clone(), "test", now);
    let seen = outputs(&mut next);
    assert_eq!(state_of(&seen, A), Some(SessionState::Busy));
    next.stop(now);
}

#[test]
fn an_event_dropped_while_running_makes_the_cat_speak() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook(
            A,
            "PermissionRequest",
            json!({"tool_name": "Bash", "tool_input": {"command": "npm test"}}),
        ),
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["permission"]);
    let badge = last_board(&seen).and_then(|board| board.view.badge);
    assert_eq!(badge.map(|badge| badge.tone), Some(BadgeTone::Urgent));
    assert!(!brain.host().has(&format!("{}/1.json", PATHS.events)));
    assert_eq!(health(&brain).events, 2);
    brain.stop(brain.host().time());
}

#[test]
fn the_folders_of_the_exchange_are_private_and_the_others_are_not() {
    let mut brain = boot(|_| {});
    let requests = format!("{}/requests", PATHS.runtime);
    for folder in [&PATHS.runtime, &PATHS.events, &requests, &PATHS.status] {
        assert!(brain.host().is_private(folder), "{folder}");
    }
    for folder in [&PATHS.config, &PATHS.state] {
        assert!(!brain.host().is_private(folder), "{folder}");
    }
    brain.stop(T0);
}

fn left_after_start<'a>(files: &[(&'a str, i64)]) -> Vec<&'a str> {
    let mut brain = boot(|world| {
        for (path, age) in files {
            world.put_at(path, "rm -rf secret", T0 - Millis(*age));
        }
    });
    let left = files
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| brain.host().has(path))
        .collect();
    brain.stop(T0);
    left
}

#[test]
fn what_an_interrupted_exchange_left_is_removed_at_start() {
    let left = left_after_start(&[
        ("/run/pacha/requests/r1-1.json", 0),
        ("/run/pacha/requests/r1-2.json.9.tmp", 0),
        ("/run/pacha/events/1.json.9.tmp", 10_000),
        ("/run/pacha/status/a.json.9.tmp", 10_000),
        ("/run/pacha/events/2.json.9.tmp", 9_999),
        ("/run/pacha/health.json", 0),
    ]);
    assert_eq!(left, ["/run/pacha/events/2.json.9.tmp"]);
}

#[test]
fn a_temporary_file_goes_only_when_nobody_can_be_writing_it() {
    let left = left_after_start(&[
        ("/run/pacha/state.json.9.tmp", 10_000),
        ("/run/pacha/state.json.8.tmp", -10_000),
        ("/run/pacha/note.json", 10_000),
        ("/run/pacha/mine.tmp", 10_000),
        ("/run/pacha/requests/letter.odt", 10_000),
        ("/run/pacha/requests/letter.json", 10_000),
        ("/config/pacha/prefs.json.9.tmp", 10_000),
        ("/state/pacha/names.json.9.tmp", 10_000),
        ("/run/pacha/health.json.9.tmp", 9_999),
        ("/run/pacha/health.json.8.tmp", -9_999),
    ]);
    assert_eq!(
        left,
        [
            "/run/pacha/note.json",
            "/run/pacha/mine.tmp",
            "/run/pacha/requests/letter.odt",
            "/run/pacha/requests/letter.json",
            "/config/pacha/prefs.json.9.tmp",
            "/state/pacha/names.json.9.tmp",
            "/run/pacha/health.json.9.tmp",
            "/run/pacha/health.json.8.tmp",
        ]
    );
}

#[test]
fn nothing_is_removed_once_a_folder_of_the_exchange_is_refused() {
    let kept = ["/run/pacha/requests/r1-1.json", "/run/pacha/health.json"];
    let requests = format!("{}/requests", PATHS.runtime);
    for folder in [&PATHS.runtime, &PATHS.events, &requests, &PATHS.status] {
        let brain = boot(|world| {
            for path in kept {
                world.put(path, "mine");
            }
            world.fail(Operation::EnsureFolder, folder);
        });
        assert!(!running(&brain).0, "{folder}");
        for path in kept {
            assert_eq!(brain.host().text(path), Some("mine"), "{folder}: {path}");
        }
    }
}
