use super::{
    A, R1, T0, WEEK, advance, bubbles, french, kinds, new_engine, quiet, settings, stamp, status,
    utc,
};
use crate::settings::phrases;
use pacha_core::engine::{Bubble, BubbleKind, Engine, Entry, NoticeKind};
use pacha_core::reader::{Limit, Status};
use pacha_core::settings::Phrases;
use pacha_core::time::Millis;
use serde_json::json;

pub(super) fn limit(pct: f64, resets_at: Option<Millis>) -> Limit {
    Limit {
        pct,
        resets_at: resets_at.map(stamp),
    }
}

pub(super) fn feed_five_hour(engine: &mut Engine, pct: f64, resets_at: Option<Millis>, at: Millis) {
    let line = Status {
        five_hour: Some(limit(pct, resets_at)),
        ..status(A)
    };
    engine.status_info(Some(&line), &utc, at);
}

pub(super) fn feed_seven_day(engine: &mut Engine, pct: f64, resets_at: Option<Millis>, at: Millis) {
    let line = Status {
        seven_day: Some(limit(pct, resets_at)),
        ..status(A)
    };
    engine.status_info(Some(&line), &utc, at);
}

#[test]
fn a_quota_without_a_reset_time_says_question_mark() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 40.0, None, T0);
    feed_five_hour(&mut engine, 51.0, None, T0 + Millis(1000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Quota5h]);
    assert_eq!(
        shown[0].lines,
        ["Le quota de 5 h est à 51 %. Il revient à ?."]
    );
}

#[test]
fn the_five_hour_high_quota_text_names_its_reset_time() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 80.0, Some(R1), T0);
    feed_five_hour(&mut engine, 92.0, Some(R1), T0 + Millis(1000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Quota5hHigh]);
    assert_eq!(
        shown[0].lines,
        ["Attention, s'il te plaît : quota de 5 h à 92 %. Retour à 11:00."]
    );
}

#[test]
fn the_weekly_high_quota_notice_carries_its_reset_time() {
    let mut shipped = new_engine(json!({}));
    feed_seven_day(&mut shipped, 80.0, Some(WEEK), T0);
    feed_seven_day(&mut shipped, 92.0, Some(WEEK), T0 + Millis(1000));
    let shown = bubbles(&advance(&mut shipped, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Quota7dHigh]);
    assert_eq!(
        shown[0].lines,
        ["Attention, s'il te plaît : quota de 7 jours à 92 %."]
    );
    let mut table = phrases();
    table["polite"]["quota7dHigh"] = json!("Quota de 7 jours à {pct} %, retour à {time}.");
    let (_, format) = french();
    let mut engine = Engine::new(settings(json!({})), Phrases::read(&table), format);
    feed_seven_day(&mut engine, 80.0, Some(WEEK), T0);
    feed_seven_day(&mut engine, 92.0, Some(WEEK), T0 + Millis(1000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Quota7dHigh]);
    assert_eq!(shown[0].lines, ["Quota de 7 jours à 92 %, retour à 08:00."]);
}

#[test]
fn in_quiet_mode_the_quota_back_notice_is_muted() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 80.0, Some(R1), T0);
    feed_five_hour(&mut engine, 92.0, Some(R1), T0 + Millis(1000));
    advance(&mut engine, T0 + Millis(60_000));
    engine.set_environment(&quiet(true), T0 + Millis(60_000));
    assert_eq!(
        bubbles(&advance(&mut engine, R1 + Millis(5000))),
        Vec::<Bubble>::new()
    );
    let muted: Vec<&Entry> = engine
        .journal()
        .iter()
        .filter(|entry| matches!(entry, Entry::Muted { .. }))
        .collect();
    assert_eq!(
        muted,
        [&Entry::Muted {
            at: R1,
            kind: NoticeKind::QuotaBack,
            session: None,
            why: "quiet mode",
        }]
    );
    assert_eq!(engine.stats().bubbles_muted, 1);
    engine.set_environment(&quiet(false), R1 + Millis(5000));
    assert_eq!(
        bubbles(&advance(&mut engine, R1 + Millis(60_000))),
        Vec::<Bubble>::new()
    );
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn a_later_reading_fills_the_missing_reset_time_and_its_bubble_names_it() {
    let mut engine = new_engine(json!({}));
    feed_five_hour(&mut engine, 40.0, None, T0);
    feed_five_hour(&mut engine, 51.0, Some(R1), T0 + Millis(1000));
    let shown = bubbles(&advance(&mut engine, T0 + Millis(20_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Quota5h]);
    assert_eq!(
        shown[0].lines,
        ["Le quota de 5 h est à 51 %. Il revient à 11:00."]
    );
}
