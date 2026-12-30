use super::{
    A, PATHS, act, advance, boot, count, created, deliver, english, hook, kinds, last_board,
    logged, outputs, probe_counts, record, running, session_of, views,
};
use pacha_core::basics;
use pacha_core::brain::{Action, Brain, Input, Output, Probe};
use pacha_core::director::{CatCommand, Sound};
use pacha_core::host::{ChangeKind, Level};
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};

const PURR: Output = Output::Cat(CatCommand::Sound { name: Sound::Purr });

pub(super) fn send(brain: &mut Brain<Memory>, name: u32, command: &str, argument: Option<&str>) {
    let mut text = Map::new();
    text.insert("pacha".to_owned(), json!(command));
    if let Some(argument) = argument {
        text.insert("argument".to_owned(), json!(argument));
    }
    brain.host_mut().drop_file(
        &PATHS.events,
        &format!("command-{name}.json"),
        &Value::Object(text).to_string(),
    );
    deliver(brain);
}

fn permission() -> String {
    hook(
        A,
        "PermissionRequest",
        json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
    )
}

fn after_stop(outputs: &[Output]) -> &[Output] {
    let end = outputs
        .iter()
        .position(|output| *output == Output::Stopped)
        .map_or(outputs.len(), |at| at + 1);
    outputs.get(end..).unwrap_or_default()
}

#[test]
fn commands_dropped_by_the_command_line_are_run() {
    let mut brain = boot(|_| {});
    send(&mut brain, 1, "test", None);
    advance(&mut brain, 100);
    let mut seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["test"]);
    send(&mut brain, 2, "pet", None);
    send(&mut brain, 3, "play", None);
    send(&mut brain, 4, "quiet", Some("on"));
    send(&mut brain, 5, "discreet", Some("on"));
    send(&mut brain, 6, "dump", None);
    advance(&mut brain, 100);
    seen = outputs(&mut brain);
    assert!(seen.contains(&PURR) && seen.contains(&Output::StartPlay));
    let state = &last_board(&seen).expect("a view").view;
    assert!(state.quiet);
    assert!(state.discreet);
    let health = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(health["version"], json!("test"));
    assert_eq!(health["alive"], json!(true));
    assert!(
        health["journal"].is_array() && health["view"]["sessions"].is_array(),
        "full diagnostics"
    );
    send(&mut brain, 7, "quiet", Some("off"));
    send(&mut brain, 8, "unknown", None);
    advance(&mut brain, 100);
    seen = outputs(&mut brain);
    assert!(!last_board(&seen).expect("a view").view.quiet);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn the_health_report_says_nothing_of_a_request() {
    let mut brain = boot(|_| {});
    let request = json!({
        "tool_name": "Bash", "tool_input": {"command": "rm -rf secret"}, "pacha_request": "r1-1"
    });
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "PermissionRequest", request),
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let line = session_of(&seen, A).expect("a session");
    assert!(
        line.detail.contains("secret"),
        "the panel says it: {line:?}"
    );
    send(&mut brain, 1, "dump", None);
    advance(&mut brain, 3000);
    let report = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(report["view"]["sessions"][0]["name"], json!("shop"));
    assert!(brain.host().has(&PATHS.snapshot));
    for (path, text) in brain.host().files() {
        assert!(!text.contains("secret"), "{path}: {text}");
    }
    brain.stop(brain.host().time());
}

#[test]
fn the_seen_command_clears_the_badge() {
    let mut brain = boot(|_| {});
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &permission());
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let badge = last_board(&seen).expect("a view").view.badge.as_ref();
    assert_eq!(badge.map(|badge| badge.count), Some(1));
    send(&mut brain, 1, "seen", None);
    advance(&mut brain, 100);
    let seen = outputs(&mut brain);
    assert_eq!(last_board(&seen).expect("a view").view.badge, None);
    brain.stop(brain.host().time());
}

#[test]
fn a_command_left_pending_for_too_long_is_not_run() {
    let mut brain = boot(|world| {
        world.put_at(
            &format!("{}/command-1.json", PATHS.events),
            r#"{"pacha":"test"}"#,
            T0 - Millis(60_000),
        );
        world.put_at(
            &format!("{}/command-2.json", PATHS.events),
            r#"{"pacha":"pet"}"#,
            T0 - Millis(5000),
        );
    });
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "the test from a minute ago is ignored"
    );
    assert!(seen.contains(&PURR), "the recent command is run");
    brain.stop(brain.host().time());
}

#[test]
fn a_host_reduced_to_the_essentials_is_enough() {
    let mut brain = boot(|_| {});
    let mut seen = outputs(&mut brain);
    assert!(created(&seen).is_some(), "view built");
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &permission());
    deliver(&mut brain);
    advance(&mut brain, 1000);
    seen.extend(outputs(&mut brain));
    assert_eq!(kinds(&seen), ["permission"]);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
    seen.extend(outputs(&mut brain));
    assert_eq!(count(&seen, &Output::Destroy), 1);
    assert!(!logged(&brain, Level::Warn, "[pacha] error"));
    assert_eq!(brain.host().failures().len(), 0);
}

#[test]
fn whatever_arrives_after_the_stop_is_ignored() {
    let mut brain = boot(|_| {});
    let mut seen = outputs(&mut brain);
    brain.host_mut().put(
        &format!("{}/101.json", PATHS.registry),
        &record(A, 101, json!({"status": "busy"})),
    );
    brain
        .host_mut()
        .emit(&PATHS.registry, "101.json", ChangeKind::Written);
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    let reads = brain.host().reads();
    brain.stop(brain.host().time());
    deliver(&mut brain);
    advance(&mut brain, 5000);
    seen.extend(outputs(&mut brain));
    assert!(!logged(&brain, Level::Warn, "[pacha] error"));
    assert_eq!(brain.host().failures().len(), 0);
    assert_eq!(views(&seen), 1, "no view update after the stop");
    assert_eq!(
        after_stop(&seen),
        Vec::<Output>::new(),
        "nothing after the stop"
    );
    assert_eq!(brain.host().reads(), reads, "nothing read");
    assert!(brain.host().has(&format!("{}/1.json", PATHS.events)));
}

#[test]
fn everything_sent_to_the_view_and_the_platform_is_made_of_plain_values() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
        let status = json!({
            "session_id": A, "session_name": "Migration", "context_window": {"used_percentage": 60},
            "rate_limits": {"five_hour": {"used_percentage": 91, "resets_at": (T0.0 + 3_600_000) / 1000}}
        });
        world.put(&format!("{}/{A}.json", PATHS.status), &status.to_string());
    });
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &permission());
    deliver(&mut brain);
    advance(&mut brain, 3000);
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", r#"{"size":144}"#);
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    assert!(created(&seen).is_some());
    assert!(
        seen.iter()
            .any(|output| matches!(output, Output::ShowBubble(_)))
    );
    assert!(
        seen.iter()
            .any(|output| matches!(output, Output::Settings(_)))
    );
    for output in &seen {
        serde_json::to_value(output).expect("plain values");
    }
    let prefs = brain
        .host()
        .text(&PATHS.prefs)
        .map_or(Some(json!({})), basics::parse);
    assert!(prefs.is_some_and(|prefs| prefs.is_object()), "preferences");
    for (path, text) in brain.host().files() {
        assert!(basics::parse(&text).is_some(), "{path}");
    }
    brain.stop(brain.host().time());
}

#[test]
fn the_view_shares_no_object_with_the_engine() {
    let mut brain = boot(|world| {
        world.put(
            &PATHS.user_settings,
            r#"{"remind":{"permission":[120000,600000]}}"#,
        );
    });
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &permission());
    brain.host_mut().drop_file(
        &PATHS.registry,
        "101.json",
        &record(
            A,
            101,
            json!({"status": "waiting", "waitingFor": "permission prompt", "statusUpdatedAt": T0.0}),
        ),
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let mut seen = outputs(&mut brain);
    let before = brain.settings().cloned();
    for output in &mut seen {
        match output {
            Output::ShowBubble(bubble) => {
                bubble.lines.clear();
                bubble.hide_at = Some(Millis(0));
            }
            Output::View(board) => {
                board.view.sessions.clear();
                if let Some(badge) = board.view.badge.as_mut() {
                    badge.count = 99;
                }
            }
            _ => {}
        }
    }
    assert_eq!(brain.settings().cloned(), before);
    brain.host_mut().drop_file(
        &PATHS.config,
        "settings.json",
        r#"{"bubbleMs":7001,"remind":{"permission":[120000,600000]}}"#,
    );
    deliver(&mut brain);
    advance(&mut brain, 500);
    let reloaded = outputs(&mut brain);
    assert!(
        reloaded
            .iter()
            .any(|output| matches!(output, Output::Settings(_))),
        "settings sent"
    );
    let settings = brain.settings().expect("settings merged");
    assert_eq!(settings["size"], json!(128));
    assert_eq!(settings["remind"]["permission"], json!([120_000, 600_000]));
    let state = &last_board(&reloaded).expect("a view").view;
    assert_eq!(state.sessions.len(), 1);
    assert_eq!(state.badge.as_ref().map(|badge| badge.count), Some(1));
    seen.extend(reloaded);
    advance(&mut brain, 130_000);
    seen.extend(outputs(&mut brain));
    assert_eq!(
        kinds(&seen)
            .into_iter()
            .filter(|kind| *kind == "permission")
            .count(),
        2,
        "the reminder still comes out"
    );
    let last = seen.iter().rev().find_map(|output| match output {
        Output::ShowBubble(bubble) => Some(bubble),
        _ => None,
    });
    assert!(last.is_some_and(|bubble| !bubble.lines.is_empty()));
    brain.stop(brain.host().time());
}

#[test]
fn the_state_sent_to_the_view_carries_the_diagnostics_line() {
    let mut brain = boot(|_| {});
    let seen = outputs(&mut brain);
    assert_eq!(
        last_board(&seen).expect("a view").health,
        "aucun événement reçu · aucune erreur"
    );
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    let seen = outputs(&mut brain);
    assert_eq!(
        last_board(&seen).expect("a view").health,
        "dernier événement : à l'instant · aucune erreur"
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_gesture_after_the_stop_changes_nothing() {
    let mut brain = boot(|_| {});
    outputs(&mut brain);
    act(&mut brain, Action::Play);
    assert!(outputs(&mut brain).contains(&Output::StartPlay));
    let (alive, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    assert!(alive);
    brain.stop(brain.host().time());
    outputs(&mut brain);
    act(&mut brain, Action::SeenAll);
    act(&mut brain, Action::Play);
    assert_eq!(outputs(&mut brain), Vec::<Output>::new());
    assert_eq!(brain.probe(), Probe::Gone);
}

#[test]
fn it_is_used_only_once() {
    let mut brain = boot(|_| {});
    brain
        .host_mut()
        .drop_file(&PATHS.config, "settings.json", r#"{"size":144}"#);
    brain.stop(brain.host().time());
    let reads = brain.host().reads();
    let now = brain.host().time();
    brain.handle(Input::Timer, now);
    act(&mut brain, Action::SeenAll);
    deliver(&mut brain);
    advance(&mut brain, 500);
    brain.stop(now);
    let seen = outputs(&mut brain);
    assert_eq!(brain.probe(), Probe::Gone);
    assert_eq!(
        brain.host().reads(),
        reads,
        "the settings are not read again"
    );
    assert_eq!(
        seen.iter()
            .filter(|output| matches!(output, Output::Create(_)))
            .count(),
        1
    );
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert_eq!(after_stop(&seen), Vec::<Output>::new());

    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(&PATHS.config, "stop", "");
    deliver(&mut brain);
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    advance(&mut brain, 500);
    let (alive, errors, last_error) = running(&brain);
    assert!(!alive, "stopped by the stop file");
    assert_eq!(errors, 0, "{last_error:?}");
    let reads = brain.host().reads();
    deliver(&mut brain);
    act(&mut brain, Action::Play);
    brain.stop(brain.host().time());
    let seen = outputs(&mut brain);
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert_eq!(after_stop(&seen), Vec::<Output>::new());
    assert_eq!(brain.host().reads(), reads, "nothing read");
    assert!(brain.host().has(&format!("{}/1.json", PATHS.events)));
    assert_eq!(
        brain.host().logs(),
        [(
            Level::Info,
            "[pacha] stop requested by the stop file".to_owned()
        )]
    );

    let mut brain = boot(|_| {});
    brain.host_mut().fail(Operation::WriteText, &PATHS.prefs);
    for _ in 0..25 {
        english(&mut brain);
    }
    let (alive, errors, _) = running(&brain);
    assert!(!alive, "stopped by the 25th error");
    assert_eq!(errors, 25);
    brain.stop(brain.host().time());
    let seen = outputs(&mut brain);
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert_eq!(after_stop(&seen), Vec::<Output>::new());
    assert!(logged(&brain, Level::Warn, "too many errors"));
}

#[test]
fn the_state_is_saved_two_seconds_after_a_change() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 1500);
    assert_eq!(brain.host().json(&PATHS.snapshot), None);
    advance(&mut brain, 700);
    assert!(brain.host().json(&PATHS.snapshot).is_some());
    brain.stop(brain.host().time());
}

fn rests_for_an_hour(
    settings: Option<&str>,
    alarms: usize,
    deadline: Option<Millis>,
    later: Option<Millis>,
) {
    let mut brain = boot(|world| {
        if let Some(settings) = settings {
            world.put(&PATHS.user_settings, settings);
        }
    });
    advance(&mut brain, 15_000);
    let reads = brain.host().reads();
    assert_eq!(brain.next_deadline(), deadline, "{settings:?}");
    assert_eq!(probe_counts(&brain).1, alarms, "{settings:?}");
    advance(&mut brain, 3_600_000);
    assert_eq!(brain.next_deadline(), later, "{settings:?}");
    assert_eq!(brain.host().reads(), reads, "{settings:?}");
    brain.stop(brain.host().time());
    let wakeups = brain
        .host()
        .json(&PATHS.health)
        .and_then(|health| health.get("timerWakeups").cloned());
    assert_eq!(wakeups, Some(json!(2)), "{settings:?}");
}

#[test]
fn at_rest_no_timer_runs_and_nothing_is_read() {
    rests_for_an_hour(Some(r#"{"life":"frozen"}"#), 0, None, None);
    rests_for_an_hour(
        None,
        1,
        Some(T0 + Millis(18_667)),
        Some(T0 + Millis(3_629_164)),
    );
}

#[test]
fn the_stop_releases_everything_only_once() {
    let mut brain = boot(|_| {});
    brain.stop(brain.host().time());
    brain.stop(brain.host().time());
    let seen = outputs(&mut brain);
    assert_eq!(count(&seen, &Output::Destroy), 1);
    assert_eq!(brain.probe(), Probe::Gone);
    assert_eq!(brain.host().watched(), Vec::<&str>::new());
    assert_eq!(brain.next_deadline(), None);
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert!(!brain.host().has(&PATHS.marker));
    let health = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(health["alive"], json!(false));
    assert_eq!(health["errors"], json!(0));
}
