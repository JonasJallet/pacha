use super::shapes::{bubble, card, line, view};
use pacha_core::engine::{Bubble, DecisionCard, Mood, NoticeKind, QuotaView, SessionLine, View};
use serde::Serialize;
use serde_json::json;

fn check<T: Serialize>(names: &[(T, &str)]) {
    for (value, name) in names {
        assert_eq!(serde_json::to_value(value).ok(), Some(json!(name)));
    }
}

#[test]
fn every_notice_has_its_priority() {
    for (kind, priority) in [
        (NoticeKind::Permission, 100),
        (NoticeKind::Test, 95),
        (NoticeKind::Question, 90),
        (NoticeKind::Failed, 80),
        (NoticeKind::QuotaHigh, 70),
        (NoticeKind::ContextHigh, 65),
        (NoticeKind::Quota, 50),
        (NoticeKind::Context, 45),
        (NoticeKind::Done, 40),
        (NoticeKind::QuotaBack, 35),
        (NoticeKind::Suspended, 30),
        (NoticeKind::Forgotten, 25),
        (NoticeKind::Say, 15),
        (NoticeKind::Hookup, 12),
        (NoticeKind::Hello, 10),
    ] {
        assert_eq!(kind.priority(), priority, "{kind:?}");
    }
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
