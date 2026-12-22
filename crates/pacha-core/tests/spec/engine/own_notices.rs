use super::decisions::shown_request;
use super::held::seen;
use super::snapshot::copy;
use super::turns::process;
use super::usage::{feed_context, shown_until};
use super::{
    A, B, C, T0, advance, bubbles, command, failure, hook, idle_since, kinds, new_engine,
    permission, settings, shown_at, stop,
};
use pacha_core::engine::{Action, BubbleKind, Effect, Engine};
use pacha_core::reader::ProcState;
use pacha_core::time::Millis;
use serde_json::json;

type Step = fn(&mut Engine);

fn context_step_crossed(engine: &mut Engine) {
    engine.hook_event(&hook(A, "SessionStart"), T0);
    cross_a_context_step(engine, A, T0);
}

fn cross_a_context_step(engine: &mut Engine, session_id: &str, at: Millis) {
    for pct in [60.0, 75.0] {
        feed_context(engine, session_id, pct, at);
    }
}

#[test]
fn each_session_has_its_own_notices_and_only_the_waits_are_written() {
    let mut engine = new_engine(json!({}));
    for (session_id, pid) in [(A, 111), (B, 222)] {
        engine.registry_record(&idle_since(session_id, pid, T0), T0);
        cross_a_context_step(&mut engine, session_id, T0);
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

#[test]
fn a_session_that_waits_is_never_forgotten() {
    for (event, kind) in [
        (permission(A), BubbleKind::Permission),
        (stop(A, "Shall we go on?"), BubbleKind::Question),
        (failure(A, None), BubbleKind::Failed),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        let late = T0 + settings(json!({})).forgotten_ms + Millis(60_000);
        assert_eq!(kinds(&bubbles(&advance(&mut engine, late))), [kind]);
        assert_eq!(engine.next_deadline(), None, "{kind:?}");
    }
}

#[test]
fn a_session_that_ends_or_is_seen_takes_its_own_bubble_whatever_it_says() {
    let hide = |id| Effect::HideBubble { id };
    let forget = Effect::Forget {
        session_id: A.to_owned(),
    };
    let ends: Step = |engine| engine.hook_event(&hook(A, "SessionEnd"), T0 + Millis(1000));
    let marked: Step = |engine| engine.action(&seen(A), T0 + Millis(5000));
    let behind_a_question: Step = |engine| {
        engine.hook_event(&stop(A, "Shall we go on?"), T0);
        advance(engine, shown_at());
        engine.action(&Action::BubbleClosed { id: 1 }, T0 + Millis(1000));
        cross_a_context_step(engine, A, T0 + Millis(1000));
    };
    let rows: [(&str, Step, Millis, Step, Vec<Effect>); 2] = [
        (
            "SessionEnd",
            context_step_crossed,
            shown_at(),
            ends,
            vec![hide(1), forget],
        ),
        (
            "Seen",
            behind_a_question,
            T0 + Millis(5000),
            marked,
            vec![hide(2)],
        ),
    ];
    for (what, start, until, input, left) in rows {
        let mut engine = new_engine(json!({}));
        start(&mut engine);
        let shown = shown_until(&mut engine, until);
        assert_eq!(shown, [BubbleKind::Context], "{what}");
        input(&mut engine);
        assert_eq!(engine.drain_effects(), left, "{what}");
        assert!(!engine.bubble_shown(), "{what}");
    }
}

#[test]
fn the_end_of_a_session_leaves_the_card_of_another_on_screen() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(B, "SessionStart"), T0);
    let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", engine);
    assert_eq!(kinds(&shown), [BubbleKind::Permission]);
    engine.hook_event(&hook(B, "SessionEnd"), T0 + Millis(1000));
    let forget = Effect::Forget {
        session_id: B.to_owned(),
    };
    assert_eq!(engine.drain_effects(), [forget]);
    assert!(engine.bubble_shown());
}

#[test]
fn a_new_state_leaves_the_other_bubbles_of_its_session() {
    let suspended: Step = |engine| {
        engine.registry_record(&idle_since(A, 111, T0), T0);
        engine.process_info(111, Some(&process(ProcState::Stopped, "1000")), T0);
    };
    let starts: [(Step, BubbleKind); 2] = [
        (context_step_crossed, BubbleKind::Context),
        (suspended, BubbleKind::Suspended),
    ];
    let read = vec![Effect::ReadStatus {
        session_id: A.to_owned(),
    }];
    for (start, kind) in starts {
        let mut engine = new_engine(json!({}));
        start(&mut engine);
        assert_eq!(shown_until(&mut engine, shown_at()), [kind]);
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(1000));
        assert_eq!(engine.drain_effects(), read, "{kind:?}");
        assert!(engine.bubble_shown(), "{kind:?}");
    }
}

#[test]
fn a_rest_or_a_doubt_leaves_the_other_bubbles_of_its_session() {
    let due = T0 + Millis(20_000);
    for (delay, event) in [("doneRestMs", stop(A, "Done.")), ("staleMs", permission(A))] {
        let mut engine = new_engine(json!({(delay): 20_000}));
        engine.hook_event(&event, T0);
        feed_context(&mut engine, A, 60.0, T0);
        advance(&mut engine, T0 + Millis(15_000));
        feed_context(&mut engine, A, 75.0, T0 + Millis(15_000));
        let shown = shown_until(&mut engine, due - Millis(1));
        assert_eq!(shown, [BubbleKind::Context], "{delay}");
        engine.tick(due);
        assert_eq!(engine.drain_effects(), [], "{delay}");
        assert!(engine.bubble_shown(), "{delay}");
    }
}
