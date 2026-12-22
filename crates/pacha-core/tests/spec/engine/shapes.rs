use super::{A, T0};
use pacha_core::engine::{
    Badge, BadgeTone, Bubble, BubbleKind, Choice, ChoiceAction, DecisionCard, Effect, Entry,
    HeldRequest, LoggedState, Mood, Notice, NoticeKind, Pose, QuotaLine, QuotaReading,
    QuotaReadings, QuotaView, ReplyBody, Session, SessionLine, SessionState, Stats, View,
};
use pacha_core::reader::RequestKind;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn effects_are_written_with_the_keys_of_javascript() {
    let effects = [
        Effect::ReadStatus {
            session_id: A.to_owned(),
        },
        Effect::CheckProcess { pid: 111 },
        Effect::Forget {
            session_id: A.to_owned(),
        },
        Effect::HideBubble { id: 3 },
        Effect::Reply {
            request_id: "r1".to_owned(),
            body: ReplyBody::Gone,
        },
        Effect::Reply {
            request_id: "r1".to_owned(),
            body: ReplyBody::Answer {
                label: "Oui".to_owned(),
            },
        },
    ];
    assert_eq!(
        serde_json::to_value(effects).unwrap(),
        json!([
            {"type": "readStatus", "sessionId": A},
            {"type": "checkProcess", "pid": 111},
            {"type": "forget", "sessionId": A},
            {"type": "hideBubble", "id": 3},
            {"type": "reply", "requestId": "r1", "body": {"decision": "gone"}},
            {"type": "reply", "requestId": "r1", "body": {"decision": "answer", "label": "Oui"}}
        ])
    );
}

#[test]
fn a_bubble_is_written_with_the_keys_of_javascript() {
    let bubble = Effect::Bubble(Bubble {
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
        decision: Some(DecisionCard {
            request_id: "r1".to_owned(),
            kind: RequestKind::Command,
            tool: "Bash".to_owned(),
            name: "pacha".to_owned(),
            lines: Vec::new(),
            choices: Some(vec!["Oui".to_owned(), "Non".to_owned()]),
            masked: true,
            truncated: false,
        }),
    });
    assert_eq!(
        serde_json::to_value(bubble).unwrap(),
        json!({
            "type": "bubble", "id": 2, "kind": "quota5hHigh", "sessionId": null, "stage": 0,
            "lines": ["x"], "mood": "quota", "sticky": false, "actions": true, "hideAt": null,
            "choices": [{"label": "Plus tard", "action": {"type": "hookupLater"}}],
            "decision": {
                "requestId": "r1", "kind": "command", "tool": "Bash", "name": "pacha",
                "lines": [], "choices": ["Oui", "Non"], "masked": true, "truncated": false
            }
        })
    );
}

#[test]
fn the_view_is_written_with_the_keys_of_javascript() {
    let view = View {
        sessions: vec![SessionLine {
            id: A.to_owned(),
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
        }],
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
    };
    assert_eq!(
        serde_json::to_value(view).unwrap(),
        json!({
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
        })
    );
}

#[test]
fn the_journal_and_the_counters_are_written_with_the_keys_of_javascript() {
    let journal = [
        Entry::State {
            at: T0,
            session: A.to_owned(),
            state: LoggedState::Uncertain,
            why: "unconfirmed wait",
        },
        Entry::Skipped {
            at: T0,
            kind: None,
            session: A.to_owned(),
            why: "event after the session ended",
        },
        Entry::Skipped {
            at: T0,
            kind: Some(NoticeKind::Permission),
            session: A.to_owned(),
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
            session: A.to_owned(),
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
    assert_eq!(
        serde_json::to_value(stats).unwrap(),
        json!({"events": 3, "registry": 1, "bubblesShown": 2, "bubblesMuted": 0, "sessions": 1, "notices": 0})
    );
}

#[test]
fn the_state_is_written_with_the_keys_of_javascript() {
    let session = Session {
        id: A.to_owned(),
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
            id: "r1".to_owned(),
            kind: RequestKind::Other,
            tool: String::new(),
            lines: Vec::new(),
            questions: Vec::new(),
            truncated: false,
            since: T0,
        }),
    };
    let at = 1_800_000_000_000_i64;
    assert_eq!(
        serde_json::to_value(session).unwrap(),
        json!({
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
        })
    );
    let notice = Notice {
        key: format!("attn:{A}"),
        kind: NoticeKind::Permission,
        due_at: T0 + Millis(700),
        created_at: T0,
        muted: false,
        priority: NoticeKind::Permission.priority(),
        sequence: 1,
        session_id: Some(A.to_owned()),
        stage: 0,
        phrase: None,
        vars: Vec::new(),
    };
    assert_eq!(
        serde_json::to_value(notice).unwrap(),
        json!({
            "key": format!("attn:{A}"), "kind": "permission", "dueAt": at + 700, "createdAt": at,
            "muted": false, "priority": 100, "sequence": 1, "sessionId": A, "stage": 0,
            "phrase": null, "vars": {}
        })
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
    assert_eq!(
        serde_json::to_value(quota).unwrap(),
        json!({"fiveHour": {"pct": 51, "resetsAt": null, "at": at, "step": 50}, "sevenDay": null})
    );
    assert_eq!(NoticeKind::Test.priority(), 95);
    assert_eq!(NoticeKind::QuotaBack.priority(), 35);
    assert_eq!(NoticeKind::Hello.priority(), 10);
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
        vars: vec![(
            "reason".to_owned(),
            "the settings file is read-only".to_owned(),
        )],
    };
    let at = 1_800_000_000_100_i64;
    assert_eq!(
        serde_json::to_value(notice).unwrap(),
        json!({
            "key": "say:hookup", "kind": "say", "dueAt": at, "createdAt": at, "muted": false,
            "priority": 15, "sequence": 2, "sessionId": null, "stage": 0,
            "phrase": "hookupFailed", "vars": {"reason": "the settings file is read-only"}
        })
    );
}

#[test]
fn the_weekly_quota_kinds_are_written_in_camel_case() {
    assert_eq!(
        serde_json::to_value([BubbleKind::Quota7d, BubbleKind::Quota7dHigh]).unwrap(),
        json!(["quota7d", "quota7dHigh"])
    );
}
