use super::decisions::ask;
use super::reset_times::limit;
use super::snapshot::copy;
use super::turns::process;
use super::{
    A, B, R1, T0, WEEK, advance, bubbles, command, idle_since, kinds, new_engine, question,
    reminders, same, status, utc,
};
use pacha_core::engine::{BubbleKind, Engine, SessionState};
use pacha_core::reader::{ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use serde_json::{Value, json};

const ASKED: Millis = Millis(T0.0 + 1000);

pub(super) fn restored(saved: &Value) -> Engine {
    let mut engine = new_engine(json!({}));
    engine.restore(saved, T0);
    engine
}

fn without(saved: &Value, key: &str) -> Value {
    let mut less = saved.clone();
    if let Some(fields) = less.as_object_mut() {
        fields.shift_remove(key);
    }
    less
}

fn full() -> Value {
    json!({
        "version": 1,
        "sessions": [{
            "id": A, "pid": 111, "procStart": "1000", "cwd": "/home/x/Dev/test",
            "derivedName": "test-11", "givenName": "Rewrite", "title": "Shop",
            "aiTitle": "The big rewrite", "tracked": true, "state": "question",
            "since": T0 - Millis(1000), "seen": true, "uncertain": true, "waitConfirmed": true,
            "detail": "Shall we go on?", "background": 2, "suspended": true,
            "forgottenAnnounced": true, "contextPct": 72.5, "contextStep": 70, "cost": 1.25,
            "shown": 1, "lastEventAt": T0 - Millis(500), "request": null
        }],
        "notices": [{
            "key": format!("attn:{A}"), "kind": "question", "dueAt": T0 + Millis(5000),
            "createdAt": T0 - Millis(900), "muted": true, "priority": 90, "sequence": 7,
            "sessionId": A, "stage": 1, "phrase": null, "vars": {}
        }],
        "quota": {
            "fiveHour": {"pct": 92.5, "resetsAt": R1, "at": T0 - Millis(300), "step": 90},
            "sevenDay": {"pct": 76, "resetsAt": WEEK, "at": T0 - Millis(200), "step": 75}
        },
        "quotaBackAt": R1, "quotaBackWanted": true, "quotaBackDoneFor": T0 - Millis(100),
        "lastForgottenAt": T0 - Millis(50), "attentionPeak": 3
    })
}

fn bare(quota: &Value, notices: &Value) -> Value {
    json!({
        "version": 1,
        "sessions": [{
            "id": A, "pid": null, "procStart": null, "cwd": null, "derivedName": null,
            "givenName": null, "title": null, "aiTitle": null, "tracked": false,
            "state": "question", "since": T0, "seen": false, "uncertain": false,
            "waitConfirmed": false, "detail": "", "background": 0, "suspended": false,
            "forgottenAnnounced": false, "contextPct": null, "contextStep": 0, "cost": null,
            "shown": 0, "lastEventAt": null, "request": null
        }],
        "notices": notices, "quota": quota,
        "quotaBackAt": null, "quotaBackWanted": false, "quotaBackDoneFor": null,
        "lastForgottenAt": null, "attentionPeak": 0
    })
}

fn save() -> Value {
    let named = RegistryEntry {
        name: Some("Rewrite".to_owned()),
        name_source: Some("user".to_owned()),
        ..idle_since(A, 111, T0)
    };
    let line = Status {
        session_name: Some("Shop".to_owned()),
        cost: Some(1.25),
        context_pct: Some(72.5),
        five_hour: Some(limit(92.5, Some(R1))),
        seven_day: Some(limit(76.0, Some(WEEK))),
        ..status(A)
    };
    let mut engine = new_engine(reminders());
    engine.registry_record(&idle_since(A, 111, T0), T0);
    engine.registry_record(&named, T0);
    engine.session_title(&A.into(), "The big rewrite", T0);
    engine.status_info(Some(&line), &utc, T0);
    engine.hook_event(&ask(B, "r1", command(), "Bash"), ASKED);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(2000)));
    assert_eq!(kinds(&shown), [BubbleKind::Permission]);
    copy(&engine)
}

#[test]
fn a_known_session_is_written_whole() {
    let expected = json!({
        "id": A, "pid": 111, "procStart": "1000", "cwd": "/home/x/Dev/test",
        "derivedName": "test-11", "givenName": "Rewrite", "title": "Shop",
        "aiTitle": "The big rewrite", "tracked": false, "state": "idle", "since": T0,
        "seen": false, "uncertain": false, "waitConfirmed": false, "detail": "",
        "background": 0, "suspended": false, "forgottenAnnounced": false, "contextPct": 72.5,
        "contextStep": 70, "cost": 1.25, "shown": 0, "lastEventAt": null, "request": null
    });
    same("sessions/0", &save()["sessions"][0], &expected);
}

#[test]
fn a_new_session_and_its_held_request_are_written_whole() {
    let expected = json!({
        "id": B, "pid": null, "procStart": null, "cwd": "/home/x/Dev/test",
        "derivedName": null, "givenName": null, "title": null, "aiTitle": null, "tracked": true,
        "state": "permission", "since": ASKED, "seen": false, "uncertain": false,
        "waitConfirmed": false, "detail": "Bash : git push", "background": 0,
        "suspended": false, "forgottenAnnounced": false, "contextPct": null, "contextStep": 0,
        "cost": null, "shown": 1, "lastEventAt": ASKED,
        "request": {
            "id": "r1", "kind": "command", "tool": "Bash",
            "lines": [{"text": "git push", "tone": "plain"}], "questions": [],
            "truncated": false, "since": ASKED
        }
    });
    same("sessions/1", &save()["sessions"][1], &expected);
}

#[test]
fn a_held_question_is_written_with_its_labels() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", question(), "AskUserQuestion"), T0);
    let expected = json!({
        "id": "r1", "kind": "question", "tool": "AskUserQuestion", "lines": [],
        "questions": [{
            "question": "Je crée salut.txt ?",
            "labels": [{"shown": "Oui", "sent": "Oui"}, {"shown": "Non", "sent": "Non"}],
            "multiSelect": false
        }],
        "truncated": false, "since": T0
    });
    same(
        "request",
        &copy(&engine)["sessions"][0]["request"],
        &expected,
    );
}

#[test]
fn the_next_reminder_is_written_with_its_stage() {
    let expected = json!([{
        "key": format!("attn:{B}"), "kind": "permission", "dueAt": T0 + Millis(121_700),
        "createdAt": T0 + Millis(1700), "muted": false, "priority": 100, "sequence": 2,
        "sessionId": B, "stage": 1, "phrase": null, "vars": {}
    }]);
    same("notices", &save()["notices"], &expected);
}

#[test]
fn the_quotas_and_the_planned_return_are_written() {
    let mut saved = save();
    for part in ["sessions", "notices"] {
        assert_eq!(saved[part].as_array().map(Vec::is_empty), Some(false));
        saved[part] = json!([]);
    }
    let expected = json!({
        "version": 1, "sessions": [], "notices": [],
        "quota": {
            "fiveHour": {"pct": 92.5, "resetsAt": R1, "at": T0, "step": 90},
            "sevenDay": {"pct": 76, "resetsAt": WEEK, "at": T0, "step": 75}
        },
        "quotaBackAt": R1, "quotaBackWanted": false, "quotaBackDoneFor": null,
        "lastForgottenAt": null, "attentionPeak": 1
    });
    same("", &saved, &expected);
}

#[test]
fn a_save_with_a_held_request_is_read_back_without_it() {
    let saved = save();
    let mut engine = new_engine(json!({}));
    engine.restore(&saved, T0 + Millis(60_000));
    let mut expected = saved;
    expected["sessions"][0]["aiTitle"] = Value::Null;
    expected["sessions"][1]["request"] = Value::Null;
    expected["notices"][0]["sequence"] = json!(1);
    same("", &copy(&engine), &expected);
}

#[test]
fn a_save_is_read_back_but_for_the_journal_title_and_the_state_of_its_notices() {
    let mut expected = full();
    expected["sessions"][0]["aiTitle"] = Value::Null;
    expected["notices"][0]["muted"] = json!(false);
    expected["notices"][0]["sequence"] = json!(1);
    same("", &copy(&restored(&full())), &expected);
}

#[test]
fn what_a_save_does_not_say_starts_empty() {
    let saved = json!({
        "version": 1,
        "sessions": [{"id": A, "state": "question"}],
        "notices": [{"sessionId": A, "kind": "question", "dueAt": T0 + Millis(5000)}],
        "quota": {"fiveHour": {"pct": 51}, "sevenDay": {"pct": 76}}
    });
    let quota = json!({
        "fiveHour": {"pct": 51, "resetsAt": null, "at": T0, "step": 0},
        "sevenDay": {"pct": 76, "resetsAt": null, "at": T0, "step": 0}
    });
    let notices = json!([{
        "key": format!("attn:{A}"), "kind": "question", "dueAt": T0 + Millis(5000),
        "createdAt": T0, "muted": false, "priority": 90, "sequence": 1, "sessionId": A,
        "stage": 0, "phrase": null, "vars": {}
    }]);
    same("", &copy(&restored(&saved)), &bare(&quota, &notices));
}

#[test]
fn a_saved_value_of_the_wrong_type_counts_as_absent() {
    let saved = json!({
        "version": 1,
        "sessions": [{
            "id": A, "state": "question", "pid": 1.5, "procStart": 1000, "cwd": 7,
            "derivedName": 7, "givenName": 7, "title": 7, "tracked": 1, "since": "x",
            "seen": "true", "uncertain": 1, "waitConfirmed": 1, "detail": 7, "background": "2",
            "suspended": 1, "forgottenAnnounced": 1, "contextPct": "72", "contextStep": "70",
            "cost": "1", "shown": "1", "lastEventAt": "x"
        }],
        "quota": {"fiveHour": {"pct": "51"}, "sevenDay": {"resetsAt": WEEK}},
        "quotaBackAt": "x", "quotaBackWanted": 1, "quotaBackDoneFor": "x",
        "lastForgottenAt": "x", "attentionPeak": "3"
    });
    let expected = bare(&json!({"fiveHour": null, "sevenDay": null}), &json!([]));
    same("", &copy(&restored(&saved)), &expected);
}

#[test]
fn nothing_is_read_from_a_save_without_a_version_or_without_sessions() {
    let untouched = copy(&new_engine(json!({})));
    for key in ["version", "sessions"] {
        let engine = restored(&without(&full(), key));
        same(key, &copy(&engine), &untouched);
    }
}

#[test]
fn a_saved_notice_needs_its_session_its_kind_and_its_due_time() {
    let notice = &full()["notices"][0];
    let kept = |notice: Value| {
        let mut saved = full();
        saved["notices"] = json!([notice]);
        restored(&saved).stats().notices
    };
    assert_eq!(kept(notice.clone()), 1);
    for key in ["sessionId", "kind", "dueAt"] {
        assert_eq!(kept(without(notice, key)), 0, "{key}");
    }
}

#[test]
fn each_saved_state_is_read_back() {
    for state in ["busy", "permission", "question", "done", "idle", "failed"] {
        let saved = json!({"version": 1, "sessions": [{"id": A, "state": state}]});
        assert_eq!(copy(&restored(&saved))["sessions"][0]["state"], state);
    }
}

#[test]
fn a_session_saved_twice_is_read_once_as_it_was_last_written() {
    let saved = json!({"version": 1, "sessions": [
        {"id": A, "state": "busy"}, {"id": B, "state": "busy"}, {"id": A, "state": "idle"}
    ]});
    let known: Vec<_> = restored(&saved)
        .snapshot()
        .sessions
        .into_iter()
        .map(|session| (session.id, session.state))
        .collect();
    let expected = [(A, SessionState::Idle), (B, SessionState::Busy)];
    assert_eq!(known, expected.map(|(id, state)| (id.into(), state)));
}

#[test]
fn a_saved_number_out_of_bounds_is_brought_back_or_left_out() {
    for (background, kept) in [
        (-3.0, 0),
        (2.5, 2),
        (4_294_967_294.0, u32::MAX - 1),
        (4_294_967_296.0, u32::MAX),
        (1e300, u32::MAX),
    ] {
        let saved = json!({"version": 1, "sessions": [
            {"id": A, "state": "busy", "background": background, "pid": -5}
        ]});
        let session = restored(&saved).snapshot().sessions.remove(0);
        assert_eq!((session.background, session.pid), (kept, None));
    }
}

#[test]
fn of_two_sessions_saved_with_one_process_the_first_one_has_it() {
    let saved = json!({"version": 1, "sessions": [
        {"id": A, "state": "busy", "pid": 111}, {"id": B, "state": "busy", "pid": 111}
    ]});
    let mut engine = restored(&saved);
    engine.process_info(111, Some(&process(ProcState::Missing, "")), T0);
    assert_eq!(engine.snapshot().sessions.len(), 1);
    assert_eq!(engine.snapshot().sessions[0].id, B);
}

#[test]
fn a_session_saved_with_an_empty_id_is_never_announced() {
    let waiting = json!({"version": 1,
        "sessions": [{"id": "", "state": "permission"}],
        "notices": [{"sessionId": "", "kind": "permission", "dueAt": T0}]
    });
    let mut engine = restored(&waiting);
    assert_eq!(engine.snapshot().sessions.len(), 1);
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(5000))), []);
    let done = json!({"version": 1,
        "sessions": [{"id": "", "state": "done"}, {"id": A, "state": "done"}],
        "notices": [
            {"sessionId": A, "kind": "done", "dueAt": T0},
            {"sessionId": "", "kind": "done", "dueAt": T0}
        ]
    });
    let mut engine = restored(&done);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(5000)));
    assert_eq!(kinds(&shown), [BubbleKind::DoneMany]);
    let seen: Vec<u32> = engine
        .snapshot()
        .sessions
        .into_iter()
        .map(|session| session.shown)
        .collect();
    assert_eq!(seen, [0, 1]);
}
