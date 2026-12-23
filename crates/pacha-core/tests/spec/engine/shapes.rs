use super::{A, T0, same};
use crate::reader::label;
use pacha_core::engine::{
    Badge, BadgeTone, Bubble, BubbleKind, Choice, ChoiceAction, DecisionCard, Effect, Entry,
    HeldRequest, LoggedState, Mood, Notice, NoticeKind, Pose, QuotaLine, QuotaReading,
    QuotaReadings, QuotaView, ReplyBody, Session, SessionLine, SessionState, Stats, View,
};
use pacha_core::reader::RequestKind;
use pacha_core::time::Millis;
use serde::Serialize;
use serde_json::{Value, json};

fn check(value: &impl Serialize, expected: &Value) {
    if let Ok(found) = serde_json::to_value(value) {
        same("", &found, expected);
    }
    let written = serde_json::to_string(value).ok();
    assert_eq!(written, Some(expected.to_string()));
}

pub(super) fn card() -> DecisionCard {
    DecisionCard {
        request_id: "r1".into(),
        kind: RequestKind::Command,
        tool: "Bash".to_owned(),
        name: "pacha".to_owned(),
        folder: None,
        lines: Vec::new(),
        choices: Some(vec![label("Oui"), label("Non")]),
        masked: true,
        truncated: false,
        text_at: None,
    }
}

pub(super) fn bubble() -> Bubble {
    Bubble {
        id: 2,
        kind: BubbleKind::Quota5hHigh,
        session_id: None,
        stage: 0,
        lines: vec!["x".to_owned()],
        mood: Mood::Quota,
        sticky: false,
        actions: true,
        hide_at: None,
        choices: Some(vec![Choice {
            label: "Plus tard".to_owned(),
            action: ChoiceAction::HookupLater,
        }]),
        decision: Some(card()),
    }
}

pub(super) fn line() -> SessionLine {
    SessionLine {
        id: A.into(),
        pid: Some(111),
        name: "pacha".to_owned(),
        nickname: None,
        folder: "pacha".to_owned(),
        state: SessionState::Done,
        label: "a fini".to_owned(),
        since: T0,
        since_text: "2 min".to_owned(),
        seen: false,
        tracked: true,
        suspended: false,
        uncertain: false,
        detail: String::new(),
        background: 0,
        context_pct: Some(43.0),
        rank: 1,
    }
}

pub(super) fn view() -> View {
    View {
        sessions: vec![line()],
        badge: Some(Badge {
            count: 1,
            tone: BadgeTone::Info,
        }),
        pose: Pose::Peek,
        mood: Mood::Happy,
        quota: QuotaView {
            five_hour: Some(QuotaLine {
                pct: 51.0,
                resets_at: None,
                stale: false,
                at: T0,
            }),
            seven_day: None,
        },
        quiet: false,
        discreet: false,
        sick: false,
    }
}

#[test]
fn effects_are_written_with_the_keys_of_javascript() {
    let effects = [
        Effect::ReadStatus {
            session_id: A.into(),
        },
        Effect::CheckProcess { pid: 111 },
        Effect::Forget {
            session_id: A.into(),
        },
        Effect::HideBubble { id: 3 },
        Effect::Reply {
            request_id: "r1".into(),
            body: ReplyBody::Gone,
        },
        Effect::Reply {
            request_id: "r1".into(),
            body: ReplyBody::Answer {
                label: "Oui".to_owned(),
            },
        },
    ];
    check(
        &effects,
        &json!([
            {"type": "readStatus", "sessionId": A},
            {"type": "checkProcess", "pid": 111},
            {"type": "forget", "sessionId": A},
            {"type": "hideBubble", "id": 3},
            {"type": "reply", "requestId": "r1", "body": {"decision": "gone"}},
            {"type": "reply", "requestId": "r1", "body": {"decision": "answer", "label": "Oui"}}
        ]),
    );
}

#[test]
fn a_bubble_is_written_with_the_keys_of_javascript() {
    check(
        &Effect::Bubble(bubble()),
        &json!({
            "type": "bubble", "id": 2, "kind": "quota5hHigh", "sessionId": null, "stage": 0,
            "lines": ["x"], "mood": "quota", "sticky": false, "actions": true, "hideAt": null,
            "choices": [{"label": "Plus tard", "action": {"type": "hookupLater"}}],
            "decision": {
                "requestId": "r1", "kind": "command", "tool": "Bash", "name": "pacha",
                "folder": null,
                "lines": [], "choices": [{"shown": "Oui", "sent": "Oui"}, {"shown": "Non", "sent": "Non"}], "masked": true, "truncated": false
            }
        }),
    );
}

#[test]
fn the_view_is_written_with_the_keys_of_javascript() {
    check(
        &view(),
        &json!({
            "sessions": [{
                "id": A, "pid": 111, "name": "pacha", "nickname": null, "folder": "pacha",
                "state": "done", "label": "a fini", "since": 1_800_000_000_000_i64,
                "sinceText": "2 min", "seen": false, "tracked": true, "suspended": false,
                "uncertain": false, "detail": "", "background": 0, "contextPct": 43, "rank": 1
            }],
            "badge": {"count": 1, "tone": "info"},
            "pose": "peek",
            "mood": "happy",
            "quota": {
                "fiveHour": {"pct": 51, "resetsAt": null, "stale": false, "at": 1_800_000_000_000_i64},
                "sevenDay": null
            },
            "quiet": false, "discreet": false, "sick": false
        }),
    );
}

#[test]
fn the_journal_and_the_counters_are_written_with_the_keys_of_javascript() {
    let journal = [
        Entry::State {
            at: T0,
            session: A.into(),
            state: LoggedState::Uncertain,
            why: "unconfirmed wait",
        },
        Entry::Skipped {
            at: T0,
            kind: None,
            session: A.into(),
            why: "event after the session ended",
        },
        Entry::Skipped {
            at: T0,
            kind: Some(NoticeKind::Permission),
            session: A.into(),
            why: "unconfirmed wait",
        },
        Entry::Muted {
            at: T0,
            kind: NoticeKind::QuotaBack,
            session: None,
            why: "quiet mode",
        },
        Entry::Bubble {
            at: T0,
            kind: BubbleKind::DoneMany,
            session: None,
            stage: 0,
        },
        Entry::Seen {
            at: T0,
            session: A.into(),
        },
    ];
    let at = 1_800_000_000_000_i64;
    let expected = json!([
        {"at": at, "what": "state", "session": A, "state": "uncertain", "why": "unconfirmed wait"},
        {"at": at, "what": "skipped", "session": A, "why": "event after the session ended"},
        {"at": at, "what": "skipped", "kind": "permission", "session": A, "why": "unconfirmed wait"},
        {"at": at, "what": "muted", "kind": "quotaBack", "session": null, "why": "quiet mode"},
        {"at": at, "what": "bubble", "kind": "doneMany", "session": null, "stage": 0},
        {"at": at, "what": "seen", "session": A}
    ]);
    assert_eq!(
        serde_json::to_string(&journal).unwrap(),
        expected.to_string(),
        "the keys in the order of _log: at, what, then the fields"
    );
    let stats = Stats {
        events: 3,
        registry: 1,
        bubbles_shown: 2,
        bubbles_muted: 0,
        sessions: 1,
        notices: 0,
    };
    check(
        &stats,
        &json!({"events": 3, "registry": 1, "bubblesShown": 2, "bubblesMuted": 0, "sessions": 1, "notices": 0}),
    );
}

#[test]
fn the_state_is_written_with_the_keys_of_javascript() {
    let session = Session {
        id: A.into(),
        pid: Some(111),
        proc_start: None,
        cwd: Some("/home/u/pacha".to_owned()),
        derived_name: None,
        given_name: None,
        title: None,
        ai_title: None,
        tracked: true,
        state: SessionState::Permission,
        since: T0,
        seen: false,
        uncertain: false,
        wait_confirmed: false,
        detail: String::new(),
        background: 0,
        suspended: false,
        forgotten_announced: false,
        context_pct: Some(43.5),
        context_step: 0.0,
        cost: None,
        shown: 0,
        last_event_at: Some(T0),
        request: Some(HeldRequest {
            id: "r1".into(),
            kind: RequestKind::Other,
            tool: String::new(),
            cwd: None,
            relative_path: false,
            lines: Vec::new(),
            questions: Vec::new(),
            truncated: false,
            text_at: None,
            since: T0,
        }),
        another_waits: true,
        of_agents: Vec::new(),
    };
    let at = 1_800_000_000_000_i64;
    check(
        &session,
        &json!({
            "id": A, "pid": 111, "procStart": null, "cwd": "/home/u/pacha", "derivedName": null,
            "givenName": null, "title": null, "aiTitle": null, "tracked": true,
            "state": "permission", "since": at, "seen": false, "uncertain": false,
            "waitConfirmed": false, "detail": "", "background": 0, "suspended": false,
            "forgottenAnnounced": false, "contextPct": 43.5, "contextStep": 0, "cost": null,
            "shown": 0, "lastEventAt": at,
            "request": {
                "id": "r1", "kind": "other", "tool": "", "lines": [], "questions": [],
                "truncated": false, "since": at
            }
        }),
    );
    let notice = Notice {
        key: format!("attn:{A}"),
        kind: NoticeKind::Permission,
        due_at: T0 + Millis(700),
        created_at: T0,
        muted: false,
        priority: NoticeKind::Permission.priority(),
        sequence: 1,
        session_id: Some(A.into()),
        stage: 0,
        phrase: None,
        vars: Vec::new(),
    };
    check(
        &notice,
        &json!({
            "key": format!("attn:{A}"), "kind": "permission", "dueAt": at + 700, "createdAt": at,
            "muted": false, "priority": 100, "sequence": 1, "sessionId": A, "stage": 0,
            "phrase": null, "vars": {}
        }),
    );
    let quota = QuotaReadings {
        five_hour: Some(QuotaReading {
            pct: 51.0,
            resets_at: None,
            at: T0,
            step: 50.0,
        }),
        seven_day: None,
    };
    check(
        &quota,
        &json!({"fiveHour": {"pct": 51, "resetsAt": null, "at": at, "step": 50}, "sevenDay": null}),
    );
}

#[test]
fn bubble_variables_are_written_under_their_names() {
    let notice = Notice {
        key: "say:hookup".to_owned(),
        kind: NoticeKind::Say,
        due_at: T0 + Millis(100),
        created_at: T0 + Millis(100),
        muted: false,
        priority: NoticeKind::Say.priority(),
        sequence: 2,
        session_id: None,
        stage: 0,
        phrase: Some(BubbleKind::HookupFailed),
        vars: vec![
            (
                "reason".to_owned(),
                "the settings file is read-only".to_owned(),
            ),
            ("n".to_owned(), "2".to_owned()),
        ],
    };
    let at = 1_800_000_000_100_i64;
    check(
        &notice,
        &json!({
            "key": "say:hookup", "kind": "say", "dueAt": at, "createdAt": at, "muted": false,
            "priority": 15, "sequence": 2, "sessionId": null, "stage": 0,
            "phrase": "hookupFailed", "vars": {"reason": "the settings file is read-only", "n": "2"}
        }),
    );
}
