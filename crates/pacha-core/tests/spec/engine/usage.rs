use super::quota::rate_limit;
use super::reset_times::{feed_five_hour, feed_seven_day, limit};
use super::snapshot::copy;
use super::turns::process;
use super::{
    A, R1, T0, WEEK, advance, bubbles, hook, idle_since, kinds, new_engine, settings, status, utc,
};
use pacha_core::engine::{BubbleKind, Command, Engine, QuotaReading};
use pacha_core::reader::{ProcState, Status};
use pacha_core::time::Millis;
use serde_json::json;

type Input = (&'static str, usize, fn(&mut Engine));

const LATER: Millis = Millis(T0.0 + 1000);
const MINUTE: Millis = Millis(60_000);
const SAME_WINDOW: Millis = Millis(600_000);

fn started() -> Engine {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "SessionStart"), T0);
    engine
}

pub(super) fn feed_context(engine: &mut Engine, session_id: &str, pct: f64, at: Millis) {
    let line = Status {
        context_pct: Some(pct),
        ..status(session_id)
    };
    engine.status_info(Some(&line), &utc, at);
}

fn feed_both(engine: &mut Engine, context: f64, five_hour: f64, at: Millis) {
    let line = Status {
        context_pct: Some(context),
        five_hour: Some(limit(five_hour, Some(R1))),
        ..status(A)
    };
    engine.status_info(Some(&line), &utc, at);
}

pub(super) fn shown_until(engine: &mut Engine, until: Millis) -> Vec<BubbleKind> {
    kinds(&bubbles(&advance(engine, until)))
}

fn five_hour(engine: &Engine) -> Option<QuotaReading> {
    engine.snapshot().quota.five_hour
}

#[test]
fn a_status_line_without_a_value_keeps_the_one_known() {
    let mut engine = started();
    let full = Status {
        session_name: Some("Rewrite".to_owned()),
        cost: Some(1.25),
        context_pct: Some(43.5),
        ..status(A)
    };
    engine.status_info(Some(&full), &utc, T0);
    let known = copy(&engine)["sessions"][0].clone();
    assert_eq!(known["title"], "Rewrite");
    assert_eq!(known["cost"], 1.25);
    assert_eq!(known["contextPct"], 43.5);
    for name in [None, Some(String::new())] {
        let bare = Status {
            session_name: name,
            ..status(A)
        };
        engine.status_info(Some(&bare), &utc, T0);
        assert_eq!(copy(&engine)["sessions"][0], known);
    }
}

#[test]
fn the_last_cost_read_replaces_the_one_before() {
    let mut engine = started();
    for cost in [1.25, 2.5] {
        let line = Status {
            cost: Some(cost),
            ..status(A)
        };
        engine.status_info(Some(&line), &utc, T0);
    }
    assert_eq!(copy(&engine)["sessions"][0]["cost"], 2.5);
}

#[test]
fn both_quotas_crossed_by_one_status_line_are_said_one_after_the_other() {
    let mut engine = new_engine(json!({}));
    for (five_hour, seven_day, at) in [(40.0, 70.0, T0), (51.0, 76.0, LATER)] {
        let line = Status {
            five_hour: Some(limit(five_hour, Some(R1))),
            seven_day: Some(limit(seven_day, Some(WEEK))),
            ..status(A)
        };
        engine.status_info(Some(&line), &utc, at);
    }
    assert_eq!(
        shown_until(&mut engine, T0 + MINUTE),
        [BubbleKind::Quota5h, BubbleKind::Quota7d]
    );
}

#[test]
fn the_week_says_nothing_of_a_step_of_the_five_hour_quota() {
    let mut engine = new_engine(json!({}));
    feed_seven_day(&mut engine, 40.0, Some(WEEK), T0);
    feed_seven_day(&mut engine, 60.0, Some(WEEK), LATER);
    assert_eq!(shown_until(&mut engine, T0 + MINUTE), []);
}

#[test]
fn a_higher_reading_is_dated_and_keeps_the_reset_time_of_its_window() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 60.0, Some(R1), T0);
    let mut expected = QuotaReading {
        pct: 60.0,
        resets_at: Some(R1),
        at: T0,
        step: 50.0,
    };
    assert_eq!(five_hour(&engine), Some(expected));
    feed_five_hour(&mut engine, 61.0, Some(R1 + Millis(300_000)), LATER);
    expected.pct = 61.0;
    expected.at = LATER;
    assert_eq!(five_hour(&engine), Some(expected));
}

#[test]
fn an_equal_reading_changes_nothing() {
    for resets_at in [Some(R1), None] {
        let mut engine = new_engine(json!({}));
        feed_five_hour(&mut engine, 60.0, resets_at, T0);
        feed_five_hour(&mut engine, 60.0, Some(R1), LATER);
        let expected = QuotaReading {
            pct: 60.0,
            resets_at,
            at: T0,
            step: 50.0,
        };
        assert_eq!(five_hour(&engine), Some(expected), "{resets_at:?}");
    }
}

#[test]
fn a_higher_reading_without_a_reset_time_keeps_the_one_known() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 40.0, Some(R1), T0);
    feed_five_hour(&mut engine, 51.0, None, LATER);
    let expected = QuotaReading {
        pct: 51.0,
        resets_at: Some(R1),
        at: LATER,
        step: 50.0,
    };
    assert_eq!(five_hour(&engine), Some(expected));
    let shown = bubbles(&advance(&mut engine, T0 + MINUTE));
    assert_eq!(kinds(&shown), [BubbleKind::Quota5h]);
    assert_eq!(
        shown[0].lines,
        ["Le quota de 5 h est à 51 %. Il revient à 11:00."]
    );
}

#[test]
fn a_reset_time_ten_minutes_away_is_still_the_same_window() {
    let past = Millis(1);
    for (first, second, resets_at, kept, said) in [
        (60.0, 40.0, R1 + SAME_WINDOW, (60.0, R1), vec![]),
        (
            60.0,
            40.0,
            R1 + SAME_WINDOW + past,
            (40.0, R1 + SAME_WINDOW + past),
            vec![],
        ),
        (
            40.0,
            60.0,
            R1 + SAME_WINDOW,
            (60.0, R1),
            vec![BubbleKind::Quota5h],
        ),
        (
            40.0,
            60.0,
            R1 + SAME_WINDOW + past,
            (60.0, R1 + SAME_WINDOW + past),
            vec![],
        ),
        (
            40.0,
            60.0,
            R1 - SAME_WINDOW,
            (60.0, R1),
            vec![BubbleKind::Quota5h],
        ),
        (40.0, 60.0, R1 - SAME_WINDOW - past, (40.0, R1), vec![]),
    ] {
        let mut engine = new_engine(json!({}));
        feed_five_hour(&mut engine, first, Some(R1), T0);
        feed_five_hour(&mut engine, second, Some(resets_at), LATER);
        let reading = five_hour(&engine).unwrap();
        let expected = (kept.0, Some(kept.1));
        let found = (reading.pct, reading.resets_at);
        assert_eq!(found, expected, "{first} then {second}, {resets_at:?}");
        let shown = shown_until(&mut engine, T0 + MINUTE);
        assert_eq!(shown, said, "{first} then {second}, {resets_at:?}");
    }
}

#[test]
fn the_highest_step_crossed_counts_in_whatever_order_they_are_set() {
    let steps = json!({"quotaSteps": {"fiveHour": [75, 50], "sevenDay": [75, 90]}});
    let mut engine = new_engine(steps);
    feed_five_hour(&mut engine, 60.0, Some(R1), T0);
    feed_five_hour(&mut engine, 80.0, Some(R1), LATER);
    assert_eq!(shown_until(&mut engine, T0 + MINUTE), [BubbleKind::Quota5h]);
}

#[test]
fn a_quota_and_a_context_are_said_rounded_a_half_going_up() {
    for (pct, said) in [(72.4, "72 %"), (72.5, "73 %"), (72.6, "73 %")] {
        let mut engine = started();
        feed_context(&mut engine, A, 60.0, T0);
        feed_context(&mut engine, A, pct, T0);
        let shown = bubbles(&advance(&mut engine, T0 + MINUTE));
        assert_eq!(
            shown[0].lines,
            [format!("Le contexte de test est plein à {said}.")]
        );
        let mut engine = new_engine(json!({}));
        feed_five_hour(&mut engine, 40.0, Some(R1), T0);
        feed_five_hour(&mut engine, pct, Some(R1), T0);
        let shown = bubbles(&advance(&mut engine, T0 + MINUTE));
        assert_eq!(
            shown[0].lines,
            [format!("Le quota de 5 h est à {said}. Il revient à 11:00.")]
        );
    }
}

#[test]
fn a_quota_and_a_context_are_said_once_the_settle_delay_is_over() {
    let due = T0 + settings(json!({})).settle_ms;
    for (context, five_hour, said) in [
        (75.0, 40.0, BubbleKind::Context),
        (60.0, 51.0, BubbleKind::Quota5h),
    ] {
        let mut engine = started();
        feed_both(&mut engine, 60.0, 40.0, T0);
        feed_both(&mut engine, context, five_hour, T0);
        assert_eq!(shown_until(&mut engine, due - Millis(1)), []);
        assert_eq!(shown_until(&mut engine, due), [said]);
    }
}

#[test]
fn a_high_quota_comes_before_a_high_context_and_a_plain_one_before_a_plain_one() {
    for (context, five_hour, said) in [
        (75.0, 51.0, [BubbleKind::Quota5h, BubbleKind::Context]),
        (96.0, 51.0, [BubbleKind::ContextHigh, BubbleKind::Quota5h]),
        (
            96.0,
            91.0,
            [BubbleKind::Quota5hHigh, BubbleKind::ContextHigh],
        ),
    ] {
        let mut engine = started();
        feed_both(&mut engine, 60.0, 40.0, T0);
        feed_both(&mut engine, context, five_hour, T0);
        assert_eq!(shown_until(&mut engine, T0 + MINUTE), said);
    }
}

#[test]
fn what_is_asked_or_crossed_at_the_very_end_of_the_replay_is_not_said() {
    let inputs: [Input; 3] = [
        ("a question about the hookup", 1, |engine| {
            engine.command(Command::Hookup, &[], T0);
        }),
        ("a greeting", 1, |engine| {
            engine.command(Command::Hello, &[], T0);
        }),
        ("two steps and a stop", 3, |engine| {
            feed_both(engine, 60.0, 40.0, T0);
            feed_both(engine, 75.0, 51.0, T0);
            engine.process_info(111, Some(&process(ProcState::Stopped, "1000")), T0);
        }),
    ];
    for (what, queued, input) in inputs {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&idle_since(A, 111, T0), T0);
        engine.begin_replay();
        input(&mut engine);
        assert_eq!(engine.stats().notices, queued, "{what}");
        engine.end_replay(T0);
        assert_eq!(engine.stats().notices, 0, "{what}");
    }
}

#[test]
fn a_context_step_is_said_once_and_never_for_the_first_reading() {
    let mut engine = started();
    let mut said = Vec::new();
    let mut at = T0;
    for pct in [75.0, 76.0, 86.0, 86.5, 85.0] {
        feed_context(&mut engine, A, pct, at);
        at = at + MINUTE;
        said.push(shown_until(&mut engine, at - Millis(1)));
    }
    let expected = [vec![], vec![], vec![BubbleKind::Context], vec![], vec![]];
    assert_eq!(said, expected);
}

#[test]
fn a_context_is_high_as_soon_as_it_reaches_the_threshold() {
    for (pct, said) in [(94.9, BubbleKind::Context), (95.0, BubbleKind::ContextHigh)] {
        let mut engine = started();
        feed_context(&mut engine, A, 60.0, T0);
        feed_context(&mut engine, A, pct, T0);
        assert_eq!(shown_until(&mut engine, T0 + MINUTE), [said], "{pct}");
    }
}

#[test]
fn a_quota_is_high_and_its_return_planned_as_soon_as_it_reaches_the_threshold() {
    let steps = json!({"quotaSteps": {"fiveHour": [85], "sevenDay": [85]}});
    for (pct, said, back) in [
        (89.9, BubbleKind::Quota5h, vec![]),
        (90.0, BubbleKind::Quota5hHigh, vec![BubbleKind::QuotaBack]),
    ] {
        let mut engine = new_engine(steps.clone());
        feed_five_hour(&mut engine, 80.0, Some(R1), T0);
        feed_five_hour(&mut engine, pct, Some(R1), T0);
        assert_eq!(shown_until(&mut engine, R1 - Millis(1)), [said], "{pct}");
        assert_eq!(shown_until(&mut engine, R1), back, "{pct}");
    }
}

#[test]
fn a_step_is_crossed_as_soon_as_it_is_reached() {
    for (pct, said) in [(49.9, vec![]), (50.0, vec![BubbleKind::Quota5h])] {
        let mut engine = new_engine(json!({}));
        feed_five_hour(&mut engine, 40.0, Some(R1), T0);
        feed_five_hour(&mut engine, pct, Some(R1), T0);
        assert_eq!(shown_until(&mut engine, T0 + MINUTE), said, "quota {pct}");
    }
    for (pct, said) in [(69.9, vec![]), (70.0, vec![BubbleKind::Context])] {
        let mut engine = started();
        feed_context(&mut engine, A, 60.0, T0);
        feed_context(&mut engine, A, pct, T0);
        let shown = shown_until(&mut engine, T0 + MINUTE);
        assert_eq!(shown, said, "context {pct}");
    }
}

#[test]
fn a_new_window_read_above_a_step_says_nothing_at_the_next_reading() {
    let next = Some(R1 + Millis(3_600_000));
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 40.0, Some(R1), T0);
    feed_five_hour(&mut engine, 60.0, next, LATER);
    feed_five_hour(&mut engine, 61.0, next, LATER + Millis(1));
    assert_eq!(shown_until(&mut engine, T0 + MINUTE), []);
}

#[test]
fn the_return_of_a_quota_already_said_is_not_planned_again_when_the_clock_goes_back() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 92.0, Some(R1), T0);
    assert_eq!(shown_until(&mut engine, R1), [BubbleKind::QuotaBack]);
    feed_five_hour(&mut engine, 95.0, Some(R1), R1 - Millis(5000));
    assert_eq!(engine.snapshot().quota_back_at, None);
}

#[test]
fn a_quota_stop_at_the_very_reset_time_waits_for_the_next_window() {
    for (stopped, back_at) in [(R1 - Millis(1), Some(R1)), (R1, None)] {
        let mut engine = new_engine(json!({}));
        feed_five_hour(&mut engine, 60.0, Some(R1), T0);
        engine.hook_event(&rate_limit(A), stopped);
        let saved = engine.snapshot();
        assert_eq!(saved.quota_back_at, back_at);
        assert_eq!(saved.quota_back_wanted, back_at.is_none());
    }
}

#[test]
fn only_a_full_week_that_resets_later_hides_the_return_of_the_five_hour_quota() {
    for (pct, resets_at, said) in [
        (99.0, Some(WEEK), true),
        (100.0, Some(WEEK), false),
        (100.0, Some(R1 - Millis(1)), true),
        (100.0, Some(R1), true),
        (100.0, Some(R1 + Millis(1)), false),
        (100.0, None, true),
    ] {
        let mut engine = new_engine(json!({}));
        feed_seven_day(&mut engine, pct, resets_at, T0);
        feed_five_hour(&mut engine, 92.0, Some(R1), T0);
        advance(&mut engine, R1 - Millis(1));
        let shown = shown_until(&mut engine, R1);
        assert_eq!(shown.len(), usize::from(said), "{pct} {resets_at:?}");
    }
}

#[test]
fn a_lower_threshold_plans_the_return_at_the_next_reading_of_the_same_window_only() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 85.0, Some(R1), T0);
    engine.configure(Some(settings(json!({"quotaHigh": 80}))), None, None);
    feed_five_hour(&mut engine, 85.0, Some(R1 - SAME_WINDOW - Millis(1)), T0);
    assert_eq!(engine.snapshot().quota_back_at, None, "an older window");
    feed_seven_day(&mut engine, 50.0, Some(WEEK), T0);
    assert_eq!(engine.snapshot().quota_back_at, None, "the week");
    feed_five_hour(&mut engine, 85.0, Some(R1), T0);
    assert_eq!(engine.snapshot().quota_back_at, Some(R1));
}
