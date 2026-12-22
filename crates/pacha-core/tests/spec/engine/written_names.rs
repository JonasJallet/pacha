use super::shapes::{bubble, card, line, view};
use pacha_core::engine::{
    Bubble, BubbleKind, DecisionCard, LoggedState, Mood, NoticeKind, QuotaView, SessionLine,
    SessionState, View,
};
use serde::Serialize;
use serde_json::json;

fn check<T: Serialize>(names: &[(T, &str)]) {
    for (value, name) in names {
        assert_eq!(serde_json::to_value(value).ok(), Some(json!(name)));
    }
}

#[test]
fn every_state_is_written_under_its_name() {
    check(&[
        (SessionState::Busy, "busy"),
        (SessionState::Permission, "permission"),
        (SessionState::Question, "question"),
        (SessionState::Done, "done"),
        (SessionState::Idle, "idle"),
        (SessionState::Failed, "failed"),
    ]);
    check(&[
        (LoggedState::Busy, "busy"),
        (LoggedState::Permission, "permission"),
        (LoggedState::Question, "question"),
        (LoggedState::Done, "done"),
        (LoggedState::Idle, "idle"),
        (LoggedState::Failed, "failed"),
        (LoggedState::Gone, "gone"),
        (LoggedState::Suspended, "suspended"),
        (LoggedState::Uncertain, "uncertain"),
    ]);
}

#[test]
fn every_notice_is_written_under_its_name_with_its_priority() {
    for (kind, name, priority) in [
        (NoticeKind::Permission, "permission", 100),
        (NoticeKind::Test, "test", 95),
        (NoticeKind::Question, "question", 90),
        (NoticeKind::Failed, "failed", 80),
        (NoticeKind::QuotaHigh, "quotaHigh", 70),
        (NoticeKind::ContextHigh, "contextHigh", 65),
        (NoticeKind::Quota, "quota", 50),
        (NoticeKind::Context, "context", 45),
        (NoticeKind::Done, "done", 40),
        (NoticeKind::QuotaBack, "quotaBack", 35),
        (NoticeKind::Suspended, "suspended", 30),
        (NoticeKind::Forgotten, "forgotten", 25),
        (NoticeKind::Say, "say", 15),
        (NoticeKind::Hookup, "hookup", 12),
        (NoticeKind::Hello, "hello", 10),
    ] {
        check(&[(kind, name)]);
        assert_eq!(kind.priority(), priority, "{name}");
    }
}

#[test]
fn every_bubble_is_written_under_its_name() {
    check(&[
        (BubbleKind::Permission, "permission"),
        (BubbleKind::Question, "question"),
        (BubbleKind::Failed, "failed"),
        (BubbleKind::Done, "done"),
        (BubbleKind::DoneMany, "doneMany"),
        (BubbleKind::Forgotten, "forgotten"),
        (BubbleKind::ForgottenMany, "forgottenMany"),
        (BubbleKind::Suspended, "suspended"),
        (BubbleKind::Decided, "decided"),
        (BubbleKind::Hookup, "hookup"),
        (BubbleKind::HookupUpdate, "hookupUpdate"),
        (BubbleKind::HookupDone, "hookupDone"),
        (BubbleKind::HookupFailed, "hookupFailed"),
        (BubbleKind::Test, "test"),
        (BubbleKind::Hello, "hello"),
        (BubbleKind::Sick, "sick"),
        (BubbleKind::Quota5h, "quota5h"),
        (BubbleKind::Quota5hHigh, "quota5hHigh"),
        (BubbleKind::Quota7d, "quota7d"),
        (BubbleKind::Quota7dHigh, "quota7dHigh"),
        (BubbleKind::QuotaBack, "quotaBack"),
        (BubbleKind::Context, "context"),
        (BubbleKind::ContextHigh, "contextHigh"),
    ]);
}

#[test]
fn every_mood_is_written_under_its_name() {
    check(&[
        (Mood::Calm, "calm"),
        (Mood::Happy, "happy"),
        (Mood::Error, "error"),
        (Mood::Waiting, "waiting"),
        (Mood::Insisting, "insisting"),
        (Mood::Shouting, "shouting"),
        (Mood::Sick, "sick"),
        (Mood::Quota, "quota"),
        (Mood::Context, "context"),
    ]);
}

#[test]
fn what_a_bubble_does_not_have_is_written_as_null() {
    let card = DecisionCard {
        choices: None,
        ..card()
    };
    let written = serde_json::to_value(card).unwrap();
    assert_eq!(written.get("choices"), Some(&json!(null)));
    let bubble = Bubble {
        choices: None,
        decision: None,
        ..bubble()
    };
    let written = serde_json::to_value(bubble).unwrap();
    for key in ["choices", "decision"] {
        assert_eq!(written.get(key), Some(&json!(null)), "{key}");
    }
}

#[test]
fn what_the_view_does_not_know_is_written_as_null() {
    let view = View {
        sessions: vec![SessionLine {
            pid: None,
            context_pct: None,
            ..line()
        }],
        badge: None,
        quota: QuotaView {
            five_hour: None,
            seven_day: None,
        },
        ..view()
    };
    let written = serde_json::to_value(view).unwrap();
    assert_eq!(written.get("badge"), Some(&json!(null)));
    assert_eq!(written["quota"].get("fiveHour"), Some(&json!(null)));
    for key in ["pid", "contextPct"] {
        assert_eq!(written["sessions"][0].get(key), Some(&json!(null)), "{key}");
    }
}
