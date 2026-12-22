use super::{
    A, B, PATHS, advance, boot, deliver, health, hook, outputs, record, running, session_of,
};
use pacha_core::brain::{Brain, Output};
use pacha_core::engine::{SessionLine, SessionState};
use pacha_core::host::{ChangeKind, Host};
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::time::Millis;
use serde_json::json;

fn event_file(name: &str) -> String {
    format!("{}/{name}", PATHS.events)
}

fn line(seen: &mut Vec<Output>, brain: &mut Brain<Memory>, id: &str) -> Option<SessionLine> {
    seen.extend(outputs(brain));
    session_of(seen, id).cloned()
}

#[test]
fn only_a_file_written_and_closed_is_read() {
    let mut brain = boot(|_| {});
    brain.host_mut().put(
        &event_file("1.json"),
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    brain
        .host_mut()
        .emit(&PATHS.events, "1.json", ChangeKind::Changed);
    deliver(&mut brain);
    advance(&mut brain, 500);
    assert_eq!(health(&brain).events, 0);
    brain
        .host_mut()
        .emit(&PATHS.events, "1.json", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 500);
    assert_eq!(health(&brain).events, 1);
    brain.stop(brain.host().time());
}

#[test]
fn a_fresh_truncated_event_is_read_again_once_a_little_later() {
    let mut brain = boot(|_| {});
    let whole = hook(
        A,
        "Stop",
        json!({"last_assistant_message": "Everything is in place. Shall I go ahead?"}),
    );
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &whole[..60]);
    deliver(&mut brain);
    assert_eq!(
        health(&brain).events,
        0,
        "not counted yet: a second read is planned"
    );
    assert!(
        brain.host().has(&event_file("1.json")),
        "the file stays in place until the second read"
    );
    brain.host_mut().put(&event_file("1.json"), &whole);
    advance(&mut brain, 200);
    assert_eq!(health(&brain).events, 1);
    assert_eq!(health(&brain).unreadable, 0);
    let mut seen = Vec::new();
    assert_eq!(
        line(&mut seen, &mut brain, A).map(|line| line.state),
        Some(SessionState::Question),
        "the end of the message, written afterwards, is read"
    );
    assert!(!brain.host().has(&event_file("1.json")));
    brain.stop(brain.host().time());
}

#[test]
fn an_unreadable_event_is_read_again_150_ms_later() {
    let mut brain = boot(|_| {});
    let whole = hook(A, "Stop", json!({"last_assistant_message": "All done."}));
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &whole[..60]);
    deliver(&mut brain);
    brain.host_mut().put(&event_file("1.json"), &whole);
    advance(&mut brain, 149);
    assert_eq!(health(&brain).events, 0, "not read again before 150 ms");
    advance(&mut brain, 1);
    assert_eq!(health(&brain).events, 1, "read again at 150 ms");
    brain.stop(brain.host().time());
}

#[test]
fn a_process_check_error_comes_after_the_event_already_waiting_in_the_chain() {
    let mut brain = boot(|world| world.fail(Operation::ProcessInfo, "101"));
    let whole = hook(A, "Stop", json!({"last_assistant_message": "All done."}));
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &whole[..60]);
    deliver(&mut brain);
    brain.host_mut().put(&event_file("1.json"), &whole);
    advance(&mut brain, 30);
    brain.host_mut().put(
        &format!("{}/101.json", PATHS.registry),
        &record(A, 101, json!({})),
    );
    brain
        .host_mut()
        .emit(&PATHS.registry, "101.json", ChangeKind::Written);
    brain
        .host_mut()
        .drop_file(&PATHS.events, "2.json", r#"{"pacha":"dump"}"#);
    deliver(&mut brain);
    advance(&mut brain, 120);
    let report = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(
        report["errors"],
        json!(0),
        "the dump comes before the error"
    );
    assert_eq!(running(&brain).1, 1);
    brain.stop(brain.host().time());
}

#[test]
fn still_truncated_the_event_is_used_for_what_it_contains() {
    let mut brain = boot(|_| {});
    let whole = hook(
        A,
        "Stop",
        json!({"last_assistant_message": "Everything is in place. Shall I go ahead?"}),
    );
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", &whole[..whole.len() - 12]);
    deliver(&mut brain);
    advance(&mut brain, 200);
    assert_eq!(health(&brain).events, 1);
    assert_eq!(health(&brain).unreadable, 0);
    let mut seen = Vec::new();
    assert!(
        line(&mut seen, &mut brain, A).is_some(),
        "the session is known despite the cut"
    );
    brain.stop(brain.host().time());
}

#[test]
fn an_event_pending_at_start_is_never_read_twice() {
    let whole = hook(A, "Stop", json!({"last_assistant_message": "Finished."}));
    let mut brain = boot(|world| {
        world.put_at(
            &event_file("1.json"),
            &whole[..whole.len() - 5],
            T0 - Millis(5000),
        );
    });
    assert_eq!(
        health(&brain).events,
        1,
        "read at once during the disk replay"
    );
    assert_ne!(brain.next_deadline(), Some(T0 + Millis(150)));
    brain.stop(T0);
}

#[test]
fn an_unreadable_file_is_counted_and_removed() {
    let mut brain = boot(|_| {});
    brain
        .host_mut()
        .drop_file(&PATHS.events, "1.json", "not json");
    deliver(&mut brain);
    advance(&mut brain, 300);
    assert_eq!(health(&brain).unreadable, 1);
    assert!(!brain.host().has(&event_file("1.json")));
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 0);
    brain.stop(brain.host().time());
}

#[test]
fn registry_signals_are_batched_before_reading() {
    let mut brain = boot(|_| {});
    brain.host_mut().put(
        &format!("{}/101.json", PATHS.registry),
        &record(A, 101, json!({"status": "busy", "statusUpdatedAt": T0.0})),
    );
    for kind in [
        ChangeKind::Changed,
        ChangeKind::Changed,
        ChangeKind::Written,
    ] {
        brain.host_mut().emit(&PATHS.registry, "101.json", kind);
    }
    brain
        .host_mut()
        .emit(&PATHS.registry, "other.txt", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 100);
    assert_eq!(health(&brain).registry, 0, "nothing before 120 ms");
    advance(&mut brain, 50);
    assert_eq!(
        health(&brain).registry,
        1,
        "a single read for three signals"
    );
    let mut seen = Vec::new();
    assert_eq!(
        line(&mut seen, &mut brain, A).map(|line| line.state),
        Some(SessionState::Busy)
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_removed_registry_record_removes_the_session() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
    });
    let mut seen = Vec::new();
    assert!(line(&mut seen, &mut brain, A).is_some());
    brain
        .host_mut()
        .remove(&format!("{}/101.json", PATHS.registry))
        .expect("removed");
    brain
        .host_mut()
        .emit(&PATHS.registry, "101.json", ChangeKind::Deleted);
    deliver(&mut brain);
    advance(&mut brain, 200);
    assert_eq!(line(&mut seen, &mut brain, A), None);
    brain.stop(brain.host().time());
}

#[test]
fn the_status_line_copy_is_read_a_little_after_the_event() {
    let mut brain = boot(|_| {});
    brain.host_mut().put(
        &format!("{}/{A}.json", PATHS.status),
        &json!({"session_id": A, "session_name": "Migration", "context_window": {"used_percentage": 60}}).to_string(),
    );
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    let mut seen = Vec::new();
    let known = line(&mut seen, &mut brain, A).expect("the session");
    assert_eq!(known.context_pct, None, "not before 1.2 s");
    advance(&mut brain, 400);
    let known = line(&mut seen, &mut brain, A).expect("the session");
    assert_eq!(known.context_pct, Some(60.0));
    assert_eq!(known.name, "Migration");
    brain.stop(brain.host().time());
}

#[test]
fn the_end_of_a_session_removes_its_status_line_copy() {
    let mut brain = boot(|_| {});
    let status = format!("{}/{A}.json", PATHS.status);
    brain
        .host_mut()
        .put(&status, &json!({"session_id": A}).to_string());
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook(A, "SessionEnd", json!({"reason": "exit"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    assert!(!brain.host().has(&status));
    brain.stop(brain.host().time());
}

#[test]
fn events_arriving_during_a_retry_keep_their_order() {
    let mut brain = boot(|_| {});
    let first = hook(
        A,
        "UserPromptSubmit",
        json!({"prompt": "Rename the invoices."}),
    );
    let second = hook(B, "UserPromptSubmit", json!({"prompt": "Fix the build."}));
    let third = hook(B, "Stop", json!({"last_assistant_message": "Finished."}));
    let reads = brain.host().reads();
    for (name, text) in [
        ("1.json", &first[..first.len() - 8]),
        ("2.json", &second[..second.len() - 8]),
        ("3.json", third.as_str()),
    ] {
        brain.host_mut().drop_file(&PATHS.events, name, text);
        deliver(&mut brain);
    }
    assert_eq!(health(&brain).events, 0);
    assert_eq!(brain.host().reads() - reads, 1);
    brain.host_mut().put(&event_file("1.json"), &first);
    advance(&mut brain, 149);
    assert_eq!(health(&brain).events, 0);
    assert_eq!(brain.host().reads() - reads, 1);
    advance(&mut brain, 1);
    assert_eq!(health(&brain).events, 1);
    assert_eq!(brain.host().reads() - reads, 3);
    let mut seen = Vec::new();
    let a = line(&mut seen, &mut brain, A).expect("A played after its second read");
    assert_eq!((a.state, a.since), (SessionState::Busy, T0 + Millis(150)));
    assert_eq!(line(&mut seen, &mut brain, B), None);
    brain.host_mut().put(&event_file("2.json"), &second);
    advance(&mut brain, 150);
    assert_eq!(health(&brain).events, 3);
    assert_eq!(health(&brain).unreadable, 0);
    assert_eq!(brain.host().reads() - reads, 5, "each cut event read twice");
    let b = line(&mut seen, &mut brain, B).expect("B played");
    assert_eq!(
        (b.state, b.since),
        (SessionState::Done, T0 + Millis(300)),
        "the prompt of B before its end"
    );
    assert_eq!(
        [1, 2, 3].map(|n| brain.host().has(&event_file(&format!("{n}.json")))),
        [false, false, false]
    );
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 0);
    brain.stop(brain.host().time());
}

#[test]
fn a_large_truncated_event_is_not_read_again() {
    let mut brain = boot(|_| {});
    let whole = hook(
        A,
        "Stop",
        json!({"last_assistant_message": "x".repeat(300_000)}),
    );
    let cut = &whole[..whole.len() - 12];
    assert_eq!(cut.len(), 300_119);
    let reads = brain.host().reads();
    brain.host_mut().drop_file(&PATHS.events, "1.json", cut);
    deliver(&mut brain);
    assert_eq!(health(&brain).events, 1, "read at once, without a wait");
    assert_eq!(health(&brain).unreadable, 0);
    assert_eq!(brain.host().reads() - reads, 1);
    assert!(!brain.host().has(&event_file("1.json")));
    assert_ne!(brain.next_deadline(), Some(T0 + Millis(150)));
    let mut seen = Vec::new();
    assert_eq!(
        line(&mut seen, &mut brain, A).map(|line| line.state),
        Some(SessionState::Done)
    );
    brain.stop(T0);
}

#[test]
fn a_session_id_that_is_not_an_identifier_reads_no_status_file() {
    let odd = format!("{}/../x.json", PATHS.status);
    let mut brain = boot(|world| {
        world.put(&odd, r#"{"session_id":"../x"}"#);
        world.fail(Operation::ReadBounded, &PATHS.status);
        world.fail(Operation::Remove, &PATHS.status);
    });
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook("../x", "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 2000);
    let mut seen = Vec::new();
    assert_eq!(
        line(&mut seen, &mut brain, "../x").map(|line| line.state),
        Some(SessionState::Busy)
    );
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook("../x", "SessionEnd", json!({"reason": "exit"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    assert_eq!(health(&brain).events, 2);
    assert_eq!(line(&mut seen, &mut brain, "../x"), None);
    assert!(brain.host().has(&odd), "nothing removed");
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "nothing read or removed: {last_error:?}");
    brain.stop(brain.host().time());
    let report = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(
        report["timerWakeups"],
        json!(1),
        "the save only, no status timer"
    );
}

#[test]
fn a_registry_name_too_large_for_a_pid_is_ignored() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({"status": "busy"})),
        );
    });
    assert_eq!(health(&brain).registry, 0);
    brain.host_mut().emit(
        &PATHS.registry,
        "99999999999999999999.json",
        ChangeKind::Deleted,
    );
    deliver(&mut brain);
    advance(&mut brain, 200);
    let after = health(&brain);
    assert_eq!(after.registry, 1);
    assert_eq!(after.last_registry_at, Some(T0 + Millis(120)));
    let mut seen = Vec::new();
    assert_eq!(
        line(&mut seen, &mut brain, A).map(|line| line.state),
        Some(SessionState::Busy),
        "no session touched"
    );
    let (alive, errors, _) = running(&brain);
    assert!(alive);
    assert_eq!(errors, 0);
    brain.stop(brain.host().time());
}
