use super::window::{ask, drop_event, replies};
use super::{
    A, B, PATHS, advance, boot, boot_first, count, deliver, hook, kinds, last_board, logged,
    outputs, probe_counts, running, views,
};
use pacha_core::basics;
use pacha_core::brain::{Action, Brain, Input, Output};
use pacha_core::engine::Mood;
use pacha_core::host::{ChangeKind, Host, Level};
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use serde_json::json;

type Stop = (&'static str, fn(&mut Brain<Memory>));

fn gone(request_id: &str) -> (String, String) {
    (
        format!("{}/requests/{request_id}.json", PATHS.runtime),
        r#"{"decision":"gone"}"#.to_owned(),
    )
}

fn drop_prompts(brain: &mut Brain<Memory>, numbers: std::ops::RangeInclusive<u32>) {
    let prompt = hook(A, "UserPromptSubmit", json!({"prompt": "x"}));
    for n in numbers {
        brain
            .host_mut()
            .drop_file(&PATHS.events, &format!("{n}.json"), &prompt);
    }
    deliver(brain);
    advance(brain, 100);
}

#[test]
fn the_stop_file_prevents_any_start() {
    let mut brain = boot(|world| world.put(&PATHS.stop, ""));
    let seen = outputs(&mut brain);
    assert!(
        !seen
            .iter()
            .any(|output| matches!(output, Output::Create(_))),
        "no view"
    );
    let (alive, _, _) = running(&brain);
    assert!(!alive);
    assert!(!brain.host().has(&PATHS.events), "nothing is created");
    assert_eq!(brain.host().watched(), Vec::<&str>::new());
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert!(logged(&brain, Level::Info, "stopped: the file"));
}

#[test]
fn the_stop_file_dropped_while_running_stops_the_cat() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(&PATHS.config, "stop", "");
    deliver(&mut brain);
    advance(&mut brain, 300);
    let (alive, _, _) = running(&brain);
    assert!(alive, "not before the batching delay");
    advance(&mut brain, 200);
    let (alive, _, _) = running(&brain);
    assert!(!alive);
    let seen = outputs(&mut brain);
    assert!(seen.contains(&Output::Destroy));
    assert_eq!(brain.host().watched(), Vec::<&str>::new());
    let (_, alarms, _) = probe_counts(&brain);
    assert_eq!(alarms, 0, "no timer left");
    assert_eq!(brain.next_deadline(), None);
    assert_eq!(count(&seen, &Output::Stopped), 1);
    assert!(
        brain.host().json(&PATHS.health).is_some(),
        "last state written"
    );
    assert!(
        !brain.host().has(&PATHS.marker),
        "clean stop: marker removed"
    );
}

#[test]
fn the_start_marker_is_set_then_removed_after_ten_seconds() {
    let mut brain = boot(|_| {});
    assert_eq!(
        brain.host().text(&PATHS.marker),
        Some(T0.0.to_string().as_str())
    );
    advance(&mut brain, 9000);
    assert!(brain.host().has(&PATHS.marker));
    advance(&mut brain, 1500);
    assert!(!brain.host().has(&PATHS.marker));
    brain.stop(brain.host().time());
}

#[test]
fn two_tasks_due_together_both_run_in_one_round() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 2000);
    assert!(brain.host().has(&PATHS.snapshot));
    advance(&mut brain, 6000);
    brain.handle(Input::Action(Action::SeenAll), T0 + Millis(8000));
    advance(&mut brain, 1999);
    brain.host_mut().remove(&PATHS.snapshot).ok();
    assert!(brain.host().has(&PATHS.marker));
    let due = T0 + Millis(10_000);
    brain.host_mut().set_time(due);
    brain.handle(Input::Timer, due);
    assert!(!brain.host().has(&PATHS.marker), "the marker task ran");
    assert!(brain.host().has(&PATHS.snapshot), "the save task ran");
    brain.stop(due);
}

#[test]
fn after_an_interrupted_start_the_next_one_is_in_safe_mode() {
    let mut first = boot_first(|_| {});
    let mut brain = Brain::start(first.host().clone(), PATHS.clone(), "test", T0);
    let seen = outputs(&mut brain);
    let (safe, _, _) = probe_counts(&brain);
    assert!(safe);
    let created = seen.iter().find_map(|output| match output {
        Output::Create(creation) => Some(creation.safe),
        _ => None,
    });
    assert_eq!(created, Some(true));
    assert!(logged(&brain, Level::Warn, "safe mode"));
    let health = &last_board(&seen).expect("a view").health;
    assert!(health.contains("mode sans échec"), "{health}");
    brain.stop(T0);
    let mut next = Brain::start(brain.host().clone(), PATHS.clone(), "test", T0);
    let (safe, _, _) = probe_counts(&next);
    assert!(!safe, "after a clean stop, the next start is normal");
    next.stop(T0);
    first.stop(T0);
}

#[test]
fn in_safe_mode_no_hello_even_on_the_first_start() {
    let mut brain = boot_first(|world| world.put(&PATHS.marker, "1"));
    let (safe, _, _) = probe_counts(&brain);
    assert!(safe);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), Vec::<&str>::new());
    brain.stop(brain.host().time());
}

#[test]
fn five_errors_make_the_cat_sick_twenty_five_stop_it() {
    let mut brain = boot(|_| {});
    brain.host_mut().fail(Operation::Remove, &PATHS.events);
    drop_prompts(&mut brain, 1..=4);
    let mut seen = outputs(&mut brain);
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 4);
    assert!(!last_board(&seen).expect("a view").view.sick);
    drop_prompts(&mut brain, 5..=5);
    seen.extend(outputs(&mut brain));
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 5);
    let state = &last_board(&seen).expect("a view").view;
    assert!(state.sick);
    assert_eq!(state.mood, Mood::Sick);
    assert_eq!(
        kinds(&seen),
        ["sick"],
        "the cat says it cannot see well anymore"
    );
    drop_prompts(&mut brain, 6..=24);
    seen.extend(outputs(&mut brain));
    let (alive, errors, _) = running(&brain);
    assert_eq!(errors, 24);
    assert!(alive);
    drop_prompts(&mut brain, 25..=25);
    seen.extend(outputs(&mut brain));
    let (alive, errors, _) = running(&brain);
    assert_eq!(errors, 25);
    assert!(!alive);
    assert!(seen.contains(&Output::Destroy));
    assert!(logged(&brain, Level::Warn, "too many errors"));
    assert_eq!(count(&seen, &Output::Stopped), 1);
}

#[test]
fn a_failing_host_is_counted_not_propagated() {
    let mut brain = boot(|_| {});
    brain.host_mut().fail(Operation::Remove, &PATHS.events);
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", r#"{"pacha":"test"}"#);
    deliver(&mut brain);
    advance(&mut brain, 100);
    let (alive, errors, last_error) = running(&brain);
    assert_eq!(errors, 1);
    assert_eq!(
        last_error.as_deref(),
        Some("simulated failure: remove /run/pacha/events/1.json")
    );
    assert!(alive);
    brain.stop(brain.host().time());
}

#[test]
fn a_last_error_cut_inside_a_character_ends_with_a_replacement_character() {
    let mut brain = boot(|_| {});
    brain.host_mut().fail(Operation::Remove, &PATHS.events);
    let name = format!("{}\u{1F600}.json", "x".repeat(255));
    brain
        .host_mut()
        .drop_file(&PATHS.events, &name, r#"{"pacha":"test"}"#);
    deliver(&mut brain);
    advance(&mut brain, 100);
    let cut = format!(
        "simulated failure: remove /run/pacha/events/{}\u{FFFD}",
        "x".repeat(255)
    );
    assert_eq!(basics::utf16_len(&cut), 300);
    let (alive, errors, last_error) = running(&brain);
    assert_eq!(errors, 1);
    assert_eq!(last_error.as_deref(), Some(cut.as_str()));
    assert!(alive);
    let warning = brain
        .host()
        .logs()
        .iter()
        .rev()
        .find(|(level, _)| *level == Level::Warn)
        .map(|(_, line)| line.as_str());
    assert_eq!(warning, Some(format!("[pacha] error 1: {cut}").as_str()));
    brain.stop(brain.host().time());
}

#[test]
fn a_burst_of_close_deadlines_slows_the_engine_down() {
    let mut brain = boot(|world| world.put(&PATHS.user_settings, r#"{"settleMs":10}"#));
    let stops = |brain: &mut Brain<Memory>, numbers: std::ops::RangeInclusive<u32>| {
        let stop = hook(A, "Stop", json!({}));
        for n in numbers {
            brain
                .host_mut()
                .drop_file(&PATHS.events, &format!("{n}.json"), &stop);
        }
        deliver(brain);
    };
    stops(&mut brain, 1..=20);
    brain.host_mut().drop_file(
        &PATHS.events,
        "prompt.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(
        errors, 0,
        "a pump without a deadline starts the count again: {last_error:?}"
    );
    stops(&mut brain, 21..=40);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    stops(&mut brain, 41..=41);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 1);
    assert_eq!(
        last_error.as_deref(),
        Some("deadlines too close together: engine slowed down")
    );
    stops(&mut brain, 42..=42);
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 1, "the next close pump adds no error");
    outputs(&mut brain);
    advance(&mut brain, 4900);
    assert_eq!(
        views(&outputs(&mut brain)),
        0,
        "the engine waits five seconds, after the next close pump too"
    );
    advance(&mut brain, 200);
    assert_eq!(views(&outputs(&mut brain)), 1);
    brain.stop(brain.host().time());
}

#[test]
fn a_stop_right_after_the_start_is_not_an_error() {
    let mut brain = boot(|_| {});
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(T0);
    let seen = outputs(&mut brain);
    assert!(!logged(&brain, Level::Warn, "[pacha] error"));
    assert_eq!(brain.host().failures().len(), 0);
    assert_eq!(count(&seen, &Output::Stopped), 1);
}

#[test]
fn a_brain_that_stops_hands_back_the_requests_it_holds() {
    let stops: [Stop; 2] = [
        ("stop", |brain| brain.stop(brain.host().time())),
        ("stop file", |brain| {
            brain.host_mut().drop_file(&PATHS.config, "stop", "");
            deliver(brain);
            advance(brain, 500);
        }),
    ];
    for (name, stop) in stops {
        let mut brain = boot(|_| {});
        ask(&mut brain, "Bash", &json!({"command": "git push"}));
        let queued =
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "pacha_request": "r1-2"});
        drop_event(&mut brain, "2.json", &hook(B, "PermissionRequest", queued));
        assert_eq!(replies(&brain), [], "{name}");
        stop(&mut brain);
        assert_eq!(replies(&brain), [gone("r1-1"), gone("r1-2")], "{name}");
        assert!(!logged(&brain, Level::Warn, "[pacha] error"), "{name}");
    }
}

#[test]
fn a_start_that_fails_hands_back_the_requests_it_replayed() {
    let mut brain = boot(|world| {
        let request = |id: &str| json!({"tool_name": "Bash", "tool_input": {"command": "git push"}, "pacha_request": id});
        for (name, text) in [
            (
                "1.json",
                hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
            ),
            ("2.json", hook(A, "PermissionRequest", request("r1-1"))),
            ("3.json", hook(B, "SessionEnd", json!({}))),
            ("4.json", hook(B, "PermissionRequest", request("r1-2"))),
        ] {
            world.put(&format!("{}/{name}", PATHS.events), &text);
        }
        world.fail(Operation::List, &PATHS.registry);
    });
    let (alive, _, _) = running(&brain);
    assert!(!alive);
    assert_eq!(replies(&brain), [gone("r1-1"), gone("r1-2")]);
    assert_eq!(kinds(&outputs(&mut brain)), Vec::<&str>::new());
    assert_eq!(brain.next_deadline(), None);
}

#[test]
fn a_watched_folder_that_disappears_is_no_longer_watched() {
    let mut brain = boot(|_| {});
    assert!(brain.host().watched().contains(&PATHS.registry.as_str()));
    let (_, _, watches) = probe_counts(&brain);
    assert_eq!(watches, 3);
    brain.host_mut().rmdir(&PATHS.registry);
    brain
        .host_mut()
        .emit(&PATHS.registry, "sessions", ChangeKind::Gone);
    deliver(&mut brain);
    assert!(!brain.host().watched().contains(&PATHS.registry.as_str()));
    let (_, _, watches) = probe_counts(&brain);
    assert_eq!(watches, 2);
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 0);
    brain.stop(brain.host().time());
}
