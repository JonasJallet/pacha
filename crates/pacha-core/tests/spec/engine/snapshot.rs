use super::decisions::ask;
use super::{
    A, B, T0, advance, bubbles, command, failure, hook, kinds, new_engine, permission, record,
    reminders, reminding, session, settings, shown_at, stamp, status, stop, utc,
};
use pacha_core::engine::{Bubble, BubbleKind, Command, Engine, EnvironmentChange, SessionState};
use pacha_core::ids::SessionId;
use pacha_core::reader::{HookEvent, Limit, Line, RegistryEntry, Request, Status, Tone};
use pacha_core::time::Millis;
use serde_json::{Value, json};

#[expect(
    clippy::unwrap_used,
    reason = "a snapshot that does not serialize is a mistake the test reports"
)]
pub(super) fn copy(engine: &Engine) -> Value {
    serde_json::to_value(engine.snapshot()).unwrap()
}

fn environment(quiet: bool) -> EnvironmentChange {
    EnvironmentChange {
        quiet: Some(quiet),
        discreet: Some(false),
        ..EnvironmentChange::default()
    }
}

#[test]
fn a_saved_state_keeps_nothing_of_a_request() {
    let lines = vec![Line {
        text: "rm -rf secret".to_owned(),
        tone: Tone::Plain,
    }];
    let request = Request {
        lines: lines.clone(),
        ..command()
    };
    let asked = HookEvent {
        tool_detail: "rm -rf secret".to_owned(),
        ..ask(A, "r1", request, "Bash")
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&asked, T0);
    engine.hook_event(&failure(B, Some("overloaded")), T0);
    let saved = copy(&engine);
    assert!(!saved.to_string().contains("secret"), "{saved}");
    let session = |index: usize, key: &str| saved["sessions"][index].get(key).cloned();
    assert_eq!(session(0, "request"), Some(Value::Null));
    assert_eq!(session(0, "detail"), Some(json!("")));
    let reason = session(1, "detail");
    assert!(
        reason
            .as_ref()
            .and_then(Value::as_str)
            .is_some_and(|reason| !reason.is_empty()),
        "{reason:?}"
    );
    let shown = bubbles(&advance(&mut engine, shown_at()));
    let card = shown.first().and_then(|bubble| bubble.decision.as_ref());
    assert_eq!(card.map(|card| &card.lines), Some(&lines), "still held");
}

#[test]
fn a_restored_engine_gets_its_sessions_back() {
    let mut first = new_engine(json!({}));
    first.hook_event(&permission(A), T0);
    let mut second = new_engine(json!({}));
    second.restore(&copy(&first), T0 + Millis(20_000));
    let restored = session(&second, A, T0 + Millis(20_000)).unwrap();
    assert_eq!(restored.state, SessionState::Permission);
    assert_eq!(restored.since, T0);
}

#[test]
fn a_restored_engine_does_not_repeat_a_bubble_already_shown() {
    let mut first = new_engine(json!({}));
    first.hook_event(&permission(A), T0);
    advance(&mut first, T0 + Millis(1000));
    let mut second = new_engine(json!({}));
    second.restore(&copy(&first), T0 + Millis(20_000));
    assert_eq!(bubbles(&advance(&mut second, T0 + Millis(60_000))).len(), 0);
}

#[test]
fn a_restored_engine_keeps_the_planned_reminders() {
    let first_reminder = settings(reminders()).remind.permission[0];
    let mut first = new_engine(reminders());
    first.hook_event(&permission(A), T0);
    first.registry_record(
        &RegistryEntry {
            status: Some("waiting".to_owned()),
            waiting_for: Some("dialog open".to_owned()),
            status_updated_at: Some(stamp(T0 + Millis(10))),
            ..record(A, 111)
        },
        T0 + Millis(10),
    );
    advance(&mut first, T0 + Millis(1000));
    let mut second = new_engine(reminders());
    second.restore(&copy(&first), T0 + Millis(20_000));
    let shown = bubbles(&advance(&mut second, T0 + first_reminder + Millis(1000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(steps, [(BubbleKind::Permission, 1)]);
    assert_eq!(
        shown[0].lines,
        ["Sans vouloir insister… test attend toujours ta permission (2 min)."],
        "the command is no longer quoted"
    );
}

#[test]
fn a_restored_engine_keeps_the_quota_steps_already_announced() {
    let reset = T0 + Millis(3 * 3_600_000);
    let info = |pct: f64| Status {
        five_hour: Some(Limit {
            pct,
            resets_at: Some(stamp(reset)),
        }),
        ..status(A)
    };
    let mut first = new_engine(json!({}));
    first.status_info(Some(&info(40.0)), &utc, T0);
    first.status_info(Some(&info(51.0)), &utc, T0 + Millis(1000));
    advance(&mut first, T0 + Millis(20_000));
    let mut second = new_engine(json!({}));
    second.restore(&copy(&first), T0 + Millis(30_000));
    second.status_info(Some(&info(52.0)), &utc, T0 + Millis(31_000));
    assert_eq!(bubbles(&advance(&mut second, T0 + Millis(60_000))).len(), 0);
}

#[test]
fn an_unreadable_save_is_ignored_without_error() {
    let mut engine = new_engine(json!({}));
    engine.restore(&json!({"n": "anything"}), T0);
    engine.restore(&Value::Null, T0);
    engine.restore(&json!("text"), T0);
    assert_eq!(engine.view(T0).sessions.len(), 0);
}

#[test]
fn a_save_in_another_format_is_ignored() {
    let mut first = new_engine(json!({}));
    first.hook_event(&hook(A, "UserPromptSubmit"), T0);
    let mut saved = copy(&first);
    saved["version"] = json!(999);
    let mut second = new_engine(json!({}));
    second.restore(&saved, T0);
    assert_eq!(second.view(T0).sessions.len(), 0);
}

#[test]
fn a_save_with_damaged_sessions_keeps_only_the_readable_sessions() {
    let mut first = new_engine(json!({}));
    first.hook_event(&hook(A, "UserPromptSubmit"), T0);
    let mut saved = copy(&first);
    saved["sessions"].as_array_mut().unwrap().extend([
        json!({"id": 42, "state": "unknown"}),
        Value::Null,
        json!("x"),
    ]);
    let mut second = new_engine(json!({}));
    second.restore(&saved, T0);
    let ids: Vec<SessionId> = second
        .view(T0)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, [A]);
}

#[test]
fn restoring_then_going_quiet_in_a_single_call_burns_no_reminder_stage() {
    let mut first = new_engine(json!({}));
    first.hook_event(
        &HookEvent {
            last_message: Some("Shall we go on?".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    first.set_environment(
        &EnvironmentChange {
            quiet: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    advance(&mut first, T0 + Millis(5000));
    let mut saved = copy(&first);
    for cycle in 1..=4 {
        let mut next = new_engine(json!({}));
        next.restore(&saved, T0 + Millis(cycle * 60_000));
        next.set_environment(&environment(true), T0 + Millis(cycle * 60_000));
        assert_eq!(
            bubbles(&advance(&mut next, T0 + Millis(cycle * 60_000 + 5000))).len(),
            0
        );
        saved = copy(&next);
    }
    let mut last = new_engine(json!({}));
    last.restore(&saved, T0 + Millis(300_000));
    last.set_environment(&environment(false), T0 + Millis(300_000));
    let shown = bubbles(&advance(&mut last, T0 + Millis(310_000)));
    let steps: Vec<(BubbleKind, u32)> = shown
        .iter()
        .map(|bubble| (bubble.kind, bubble.stage))
        .collect();
    assert_eq!(steps, [(BubbleKind::Question, 0)]);
}

fn decimals(value: Value) -> Value {
    match value {
        Value::Number(number) if number.is_u64() || number.is_i64() => {
            number.as_f64().map_or(Value::Null, |whole| json!(whole))
        }
        Value::Array(items) => Value::Array(items.into_iter().map(decimals).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, decimals(item)))
                .collect(),
        ),
        other => other,
    }
}

#[test]
fn a_snapshot_with_whole_numbers_written_as_decimals_is_restored() {
    let mut first = new_engine(json!({}));
    first.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "npm run build".to_owned(),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    let saved = decimals(serde_json::to_value(first.snapshot()).unwrap());
    assert!(saved.to_string().contains("1800000000000.0"));
    let mut second = new_engine(json!({}));
    second.restore(&saved, T0 + Millis(20_000));
    assert_eq!(
        serde_json::to_value(second.snapshot()).unwrap(),
        serde_json::to_value(first.snapshot()).unwrap()
    );
}

#[test]
fn a_saved_process_number_is_kept_from_zero_to_two_to_the_53() {
    let pids = [0, 9_007_199_254_740_992, 9_007_199_254_740_994_u64];
    let saved = json!({
        "version": 1,
        "sessions": pids.map(|pid| json!({"id": pid.to_string(), "state": "idle", "pid": pid}))
    });
    let mut engine = new_engine(json!({}));
    engine.restore(&saved, T0);
    let restored = copy(&engine);
    let kept: Vec<Option<u64>> = restored["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|session| session["pid"].as_u64())
        .collect();
    assert_eq!(kept, [Some(0), Some(9_007_199_254_740_992), None]);
}

#[test]
fn a_snapshot_with_absurd_numbers_restores_without_panicking() {
    let saved = json!({
        "version": 1,
        "sessions": [{
            "id": A, "state": "permission", "since": 1e300, "pid": 1e20, "background": 1e300,
            "shown": 4e9, "contextPct": 1e308, "contextStep": -1e308, "cost": 5e-324,
            "lastEventAt": -1e300
        }],
        "notices": [{"sessionId": A, "kind": "permission", "dueAt": -1e300, "createdAt": 1e300, "stage": 4e9}],
        "quota": {"fiveHour": {"pct": 1e308, "resetsAt": 1e300, "at": -1e300, "step": 1e308}},
        "quotaBackAt": 1e300, "quotaBackDoneFor": -1e300, "lastForgottenAt": 1e300, "attentionPeak": 1e300
    });
    let mut engine = new_engine(reminding(&[1000, 2000], &[], &[]));
    engine.restore(&saved, T0);
    advance(&mut engine, T0 + Millis(3_600_000));
    engine.status_info(
        Some(&Status {
            five_hour: Some(Limit {
                pct: 99.0,
                resets_at: Some(1e300),
            }),
            ..status(A)
        }),
        &utc,
        T0 + Millis(3_600_000),
    );
    advance(&mut engine, T0 + Millis(7_200_000));
    assert_eq!(engine.view(T0 + Millis(7_200_000)).sessions.len(), 1);
    assert!(serde_json::to_value(engine.snapshot()).is_ok());
}

#[test]
fn a_quiet_engine_restoring_a_due_notice_wakes_one_millisecond_later() {
    let mut first = new_engine(json!({}));
    first.hook_event(
        &HookEvent {
            last_message: Some("Shall we go on?".to_owned()),
            ..hook(A, "Stop")
        },
        T0,
    );
    let saved = copy(&first);
    let mut engine = new_engine(json!({}));
    engine.command(Command::Test, &[], T0);
    engine.set_environment(
        &EnvironmentChange {
            quiet: Some(true),
            ..EnvironmentChange::default()
        },
        T0 + Millis(20_000),
    );
    engine.restore(&saved, T0 + Millis(20_000));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(20_001)));
}

#[test]
fn a_restored_engine_counts_its_deadlines_from_the_restore_time() {
    let mut first = new_engine(json!({}));
    first.hook_event(&stop(A, "Shall we go on?"), T0);
    let saved = copy(&first);
    let mut engine = new_engine(json!({}));
    engine.restore(&saved, T0 + Millis(60_000));
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(60_001)));
}

#[test]
fn a_restored_notice_of_another_kind_than_its_session_is_dropped() {
    let mut first = new_engine(json!({}));
    first.hook_event(&stop(A, "Shall we go on?"), T0);
    let saved = copy(&first);
    assert_eq!(saved["notices"][0]["kind"], "question");
    let mut damaged = saved.clone();
    damaged["notices"][0]["kind"] = json!("permission");
    let mut kept = new_engine(json!({}));
    kept.restore(&saved, T0 + Millis(1000));
    assert_eq!(
        kinds(&bubbles(&advance(&mut kept, T0 + Millis(60_000)))),
        [BubbleKind::Question]
    );
    let mut engine = new_engine(json!({}));
    engine.restore(&damaged, T0 + Millis(1000));
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(60_000))),
        Vec::<Bubble>::new()
    );
    let mut unknown = saved.clone();
    unknown["notices"][0]["kind"] = json!("nonsense");
    let mut engine = new_engine(json!({}));
    engine.restore(&unknown, T0 + Millis(1000));
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(60_000))),
        Vec::<Bubble>::new()
    );
}
