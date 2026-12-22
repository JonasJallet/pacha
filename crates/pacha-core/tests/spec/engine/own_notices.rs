use super::snapshot::copy;
use super::turns::process;
use super::usage::feed_context;
use super::{A, B, C, T0, advance, bubbles, idle_since, kinds, new_engine, stop};
use pacha_core::engine::BubbleKind;
use pacha_core::reader::ProcState;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn each_session_has_its_own_notices_and_only_the_waits_are_written() {
    let mut engine = new_engine(json!({}));
    for (session_id, pid) in [(A, 111), (B, 222)] {
        engine.registry_record(&idle_since(session_id, pid, T0), T0);
        for pct in [60.0, 75.0] {
            feed_context(&mut engine, session_id, pct, T0);
        }
        engine.process_info(pid, Some(&process(ProcState::Stopped, "1000")), T0);
    }
    engine.hook_event(&stop(C, "Shall we go on?"), T0);
    assert_eq!(engine.stats().notices, 5);
    let saved = copy(&engine);
    let written = saved["notices"].as_array().unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["key"], format!("attn:{C}"));
}

#[test]
fn a_finished_session_is_not_forgotten_as_long_as_it_rests() {
    let rest = Millis(8 * 3_600_000);
    let mut engine = new_engine(json!({"doneRestMs": rest}));
    engine.hook_event(&stop(A, "Done."), T0);
    let shown = bubbles(&advance(&mut engine, T0 + rest - Millis(1)));
    assert_eq!(kinds(&shown), [BubbleKind::Done]);
    let shown = bubbles(&advance(&mut engine, T0 + rest + Millis(60_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Forgotten]);
}
