use super::{
    A, B, C, T0, advance, bubbles, hook, new_engine, record, settings, stamp, status, utc,
};
use pacha_core::engine::{Bubble, BubbleKind, EnvironmentChange};
use pacha_core::reader::{HookEvent, Limit, ProcStat, ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use serde_json::json;

const R1: Millis = Millis(T0.0 + 3 * 3_600_000);
const R2: Millis = Millis(R1.0 + 5 * 3_600_000);
const WEEK: Millis = Millis(T0.0 + 3 * 24 * 3_600_000);

#[expect(
    clippy::unnecessary_wraps,
    reason = "the helper fills the optional field of a status line, as the JavaScript fiveHour does"
)]
fn five_hour(pct: f64, resets_at: Millis) -> Option<Limit> {
    Some(Limit {
        pct,
        resets_at: Some(stamp(resets_at)),
    })
}

fn kinds(shown: &[Bubble]) -> Vec<BubbleKind> {
    shown.iter().map(|bubble| bubble.kind).collect()
}

fn rate_limit(session_id: &str) -> HookEvent {
    HookEvent {
        error: Some("rate_limit".to_owned()),
        ..hook(session_id, "StopFailure")
    }
}

fn idle_since(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some("idle".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(session_id, pid)
    }
}

#[test]
fn the_first_quota_reading_is_the_starting_point_without_a_bubble() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(10_000))).len(), 0);
    assert_eq!(
        engine
            .view(T0 + Millis(10_000))
            .quota
            .five_hour
            .unwrap()
            .pct,
        80.0
    );
}

#[test]
fn crossing_a_quota_step_produces_a_bubble_only_once() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(40.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(51.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    let first = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&first), [BubbleKind::Quota5h]);
    assert!(first[0].lines[0].contains("51 %"));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(52.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(30_000),
    );
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(60_000))).len(), 0);
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(76.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(70_000),
    );
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(90_000))).len(), 1);
}

#[test]
fn the_high_quota_threshold_gives_an_alert_bubble() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(91.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, T0 + Millis(20_000)))),
        [BubbleKind::Quota5hHigh]
    );
}

#[test]
fn a_new_quota_window_rearms_the_steps_without_a_bubble() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(10.0, R2),
            ..status(A)
        }),
        &utc,
        R1 + Millis(60_000),
    );
    assert_eq!(
        bubbles(&advance(&mut engine, R1 + Millis(120_000))).len(),
        0
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(55.0, R2),
            ..status(A)
        }),
        &utc,
        R1 + Millis(180_000),
    );
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, R1 + Millis(240_000)))),
        [BubbleKind::Quota5h]
    );
}

#[test]
fn for_the_same_window_the_quota_kept_is_the_highest_among_the_sessions() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(20.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(35.0, R1),
            ..status(B)
        }),
        &utc,
        T0 + Millis(100),
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(25.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(200),
    );
    assert_eq!(
        engine.view(T0 + Millis(300)).quota.five_hour.unwrap().pct,
        35.0
    );
}

#[test]
fn the_stale_reading_of_an_idle_session_does_not_move_the_window_back() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(10.0, R2),
            ..status(A)
        }),
        &utc,
        R1 + Millis(60_000),
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(95.0, R1),
            ..status(B)
        }),
        &utc,
        R1 + Millis(61_000),
    );
    assert_eq!(
        engine
            .view(R1 + Millis(62_000))
            .quota
            .five_hour
            .unwrap()
            .pct,
        10.0
    );
}

#[test]
fn after_the_reset_time_the_quota_shown_is_marked_stale() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(40.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    assert!(
        !engine
            .view(T0 + Millis(1000))
            .quota
            .five_hour
            .unwrap()
            .stale
    );
    assert!(
        engine
            .view(R1 + Millis(1000))
            .quota
            .five_hour
            .unwrap()
            .stale
    );
}

#[test]
fn when_a_high_quota_resets_the_cat_says_so_at_the_reset_time() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(92.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    advance(&mut engine, T0 + Millis(60_000));
    let shown = bubbles(&advance(&mut engine, R1 + Millis(5000)));
    assert_eq!(kinds(&shown), [BubbleKind::QuotaBack]);
}

#[test]
fn a_stop_on_a_reached_quota_also_announces_the_quota_reset() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(60.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.hook_event(&rate_limit(A), T0 + Millis(1000));
    let shown = kinds(&bubbles(&advance(&mut engine, R1 + Millis(5000))));
    assert!(shown.contains(&BubbleKind::QuotaBack), "{shown:?}");
}

#[test]
fn the_7_day_quota_has_its_own_steps() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            seven_day: Some(Limit {
                pct: 70.0,
                resets_at: Some(stamp(WEEK)),
            }),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            seven_day: Some(Limit {
                pct: 76.0,
                resets_at: Some(stamp(WEEK)),
            }),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, T0 + Millis(20_000)))),
        [BubbleKind::Quota7d]
    );
}

#[test]
fn context_crossing_a_step_produces_a_bubble_for_the_session() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(
        Some(&Status {
            context_pct: Some(60.0),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            context_pct: Some(72.4),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Context]);
    assert_eq!(shown[0].session_id.as_deref(), Some(A));
    assert!(shown[0].lines[0].contains("72 %"));
}

#[test]
fn the_high_context_threshold_advises_a_summary() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(
        Some(&Status {
            context_pct: Some(80.0),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            context_pct: Some(96.0),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, T0 + Millis(20_000)))),
        [BubbleKind::ContextHigh]
    );
}

#[test]
fn after_a_compaction_the_context_steps_are_rearmed() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
    engine.status_info(
        Some(&Status {
            context_pct: Some(60.0),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            context_pct: Some(72.0),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    advance(&mut engine, T0 + Millis(20_000));
    engine.status_info(
        Some(&Status {
            context_pct: Some(20.0),
            ..status(A)
        }),
        &utc,
        T0 + Millis(30_000),
    );
    engine.status_info(
        Some(&Status {
            context_pct: Some(71.0),
            ..status(A)
        }),
        &utc,
        T0 + Millis(40_000),
    );
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(60_000))).len(), 1);
}

#[test]
fn the_context_of_a_session_unknown_to_the_cat_is_ignored() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            context_pct: Some(60.0),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            context_pct: Some(99.0),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(20_000))).len(), 0);
}

#[test]
fn a_suspended_session_is_announced_once() {
    let stopped = ProcStat {
        state: ProcState::Stopped,
        start_time: "1000".to_owned(),
        ppid: Some(1.0),
    };
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.process_info(111, Some(&stopped), T0 + Millis(100));
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, T0 + Millis(20_000)))),
        [BubbleKind::Suspended]
    );
    engine.process_info(111, Some(&stopped), T0 + Millis(30_000));
    assert_eq!(bubbles(&advance(&mut engine, T0 + Millis(60_000))).len(), 0);
}

#[test]
fn an_idle_session_is_reported_when_it_crosses_the_threshold() {
    let forgotten = settings(json!({})).forgotten_ms;
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0), T0);
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + forgotten - Millis(1000))).len(),
        0
    );
    let shown = bubbles(&advance(&mut engine, T0 + forgotten + Millis(5000)));
    assert_eq!(kinds(&shown), [BubbleKind::Forgotten]);
    assert!(shown[0].lines[0].contains("6 h"));
}

#[test]
fn several_idle_sessions_give_a_single_bubble() {
    let forgotten = settings(json!({})).forgotten_ms;
    let mut engine = new_engine(json!({}));
    for (id, pid) in [(A, 111), (B, 222), (C, 333)] {
        engine.registry_record(&idle_since(id, pid, T0), T0);
    }
    let shown = bubbles(&advance(&mut engine, T0 + forgotten + Millis(5000)));
    assert_eq!(kinds(&shown), [BubbleKind::ForgottenMany]);
    assert!(shown[0].lines[0].starts_with("3 sessions"));
}

#[test]
fn a_session_already_idle_for_a_long_time_at_the_first_reading_is_reported_only_once() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0 - Millis(8 * 3_600_000)), T0);
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, T0 + Millis(10_000)))),
        [BubbleKind::Forgotten]
    );
    assert_eq!(
        bubbles(&advance(&mut engine, T0 + Millis(5 * 3_600_000))).len(),
        0
    );
}

#[test]
fn two_idle_session_bubbles_are_spaced_by_the_set_delay() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0), T0);
    engine.registry_record(
        &idle_since(B, 222, T0 + Millis(600_000)),
        T0 + Millis(600_000),
    );
    let first = bubbles(&advance(
        &mut engine,
        T0 + defaults.forgotten_ms + Millis(5000),
    ));
    assert_eq!(first.len(), 1);
    let early = bubbles(&advance(
        &mut engine,
        T0 + defaults.forgotten_ms + Millis(700_000),
    ));
    assert_eq!(early.len(), 0);
    let later = bubbles(&advance(
        &mut engine,
        T0 + defaults.forgotten_ms + defaults.forgotten_gap_ms + Millis(10_000),
    ));
    assert_eq!(later.len(), 1);
}

#[test]
fn the_quota_reset_is_announced_only_once_even_if_old_readings_come_back() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(92.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    advance(&mut engine, T0 + Millis(60_000));
    assert_eq!(
        kinds(&bubbles(&advance(&mut engine, R1 + Millis(5000)))),
        [BubbleKind::QuotaBack]
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(92.0, R1),
            ..status(A)
        }),
        &utc,
        R1 + Millis(60_000),
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(95.0, R1),
            ..status(B)
        }),
        &utc,
        R1 + Millis(120_000),
    );
    assert_eq!(
        bubbles(&advance(&mut engine, R1 + Millis(600_000))).len(),
        0
    );
}

#[test]
fn a_stop_on_a_reached_quota_does_not_announce_the_reset_of_a_window_already_past() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(60.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.hook_event(&rate_limit(A), R1 + Millis(60_000));
    let kinds = kinds(&bubbles(&advance(&mut engine, R1 + Millis(120_000))));
    assert!(!kinds.contains(&BubbleKind::QuotaBack), "{kinds:?}");
}

#[test]
fn after_a_quota_stop_the_reset_is_announced_at_the_time_given_by_the_next_reading() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(60.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.hook_event(&rate_limit(A), R1 + Millis(60_000));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(100.0, R2),
            ..status(A)
        }),
        &utc,
        R1 + Millis(61_000),
    );
    let kinds = kinds(&bubbles(&advance(&mut engine, R2 + Millis(5000))));
    assert_eq!(
        kinds
            .iter()
            .filter(|&&kind| kind == BubbleKind::QuotaBack)
            .count(),
        1,
        "{kinds:?}"
    );
}

#[test]
fn a_quota_reset_that_happened_while_the_screen_was_locked_is_announced_on_return() {
    let mut first = new_engine(json!({}));
    first.status_info(
        Some(&Status {
            five_hour: five_hour(80.0, R1),
            ..status(A)
        }),
        &utc,
        T0,
    );
    first.status_info(
        Some(&Status {
            five_hour: five_hour(96.0, R1),
            ..status(A)
        }),
        &utc,
        T0 + Millis(1000),
    );
    advance(&mut first, T0 + Millis(60_000));
    let saved = serde_json::to_value(first.snapshot()).unwrap();
    let mut second = new_engine(json!({}));
    second.restore(&saved, R1 + Millis(900_000));
    second.begin_replay();
    second.set_environment(
        &EnvironmentChange {
            quiet: Some(false),
            discreet: Some(false),
            ..EnvironmentChange::default()
        },
        R1 + Millis(900_000),
    );
    second.end_replay(R1 + Millis(900_000));
    assert_eq!(
        kinds(&bubbles(&advance(&mut second, R1 + Millis(960_000)))),
        [BubbleKind::QuotaBack]
    );
}

#[test]
fn when_the_7_day_quota_is_the_one_blocking_the_cat_does_not_announce_the_5_hour_quota_reset() {
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(30.0, R1),
            seven_day: Some(Limit {
                pct: 100.0,
                resets_at: Some(stamp(WEEK)),
            }),
            ..status(A)
        }),
        &utc,
        T0,
    );
    engine.hook_event(&rate_limit(A), T0 + Millis(1000));
    let kinds = kinds(&bubbles(&advance(&mut engine, R1 + Millis(60_000))));
    assert!(!kinds.contains(&BubbleKind::QuotaBack), "{kinds:?}");
}

#[test]
fn the_quota_reset_time_uses_the_offset_at_that_instant() {
    let reset = T0 + Millis(3 * 3_600_000);
    let offset = move |instant: Millis| if instant == reset { 60 } else { 0 };
    let mut engine = new_engine(json!({}));
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(40.0, reset),
            ..status(A)
        }),
        &offset,
        T0,
    );
    engine.status_info(
        Some(&Status {
            five_hour: five_hour(51.0, reset),
            ..status(A)
        }),
        &offset,
        T0 + Millis(1000),
    );
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(
        shown[0].lines,
        ["Le quota de 5 h est à 51 %. Il revient à 12:00."]
    );
}
