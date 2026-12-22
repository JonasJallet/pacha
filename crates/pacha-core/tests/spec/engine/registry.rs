use super::bubbles::{busy, waiting};
use super::held::seen;
use super::hooks::known;
use super::snapshot::copy;
use super::turns::process;
use super::{
    A, B, C, T0, advance, bubbles, failure, hook, idle_since, kinds, new_engine, permission,
    record, reminders, session, settings, shown_at, stamp, stop,
};
use pacha_core::engine::{Badge, BadgeTone, BubbleKind, Effect, SessionState};
use pacha_core::reader::{HookEvent, ProcState, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

type RecordOf = fn(&str, u64, Millis) -> RegistryEntry;

fn checks(effects: &[Effect]) -> Vec<u64> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::CheckProcess { pid } => Some(*pid),
            _ => None,
        })
        .collect()
}

#[test]
fn a_session_that_changes_process_has_only_the_new_one_checked() {
    let mut engine = new_engine(json!({}));
    let mut steps = Vec::new();
    for pid in [111, 111, 112, 112] {
        engine.registry_record(&record(A, pid), T0);
        steps.push((checks(&engine.drain_effects()), known(&engine, A).pid));
    }
    assert_eq!(
        steps,
        [
            (vec![111], Some(111)),
            (vec![], Some(111)),
            (vec![112], Some(112)),
            (vec![], Some(112)),
        ]
    );
}

#[test]
fn an_empty_field_of_a_record_changes_nothing_known() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 11), T0);
    let before = known(&engine, A);
    assert_eq!(before.cwd.as_deref(), Some("/home/x/Dev/test"));
    assert_eq!(before.derived_name.as_deref(), Some("test-11"));
    for empty in [None, Some(String::new())] {
        let blank = RegistryEntry {
            cwd: empty.clone(),
            name: empty,
            ..record(A, 11)
        };
        engine.registry_record(&blank, T0);
        assert_eq!(known(&engine, A), before);
    }
}

#[test]
fn a_name_without_a_source_is_not_a_given_one() {
    for source in [None, Some(String::new())] {
        let mut engine = new_engine(json!({}));
        let named = RegistryEntry {
            name: Some("Rewrite".to_owned()),
            name_source: source.clone(),
            ..record(A, 111)
        };
        engine.registry_record(&named, T0);
        let session = known(&engine, A);
        assert_eq!(session.given_name, None, "{source:?}");
        let derived = session.derived_name.as_deref();
        assert_eq!(derived, Some("Rewrite"), "{source:?}");
    }
}

#[test]
fn a_record_without_a_date_or_dated_in_the_future_counts_from_now() {
    for date in [None, Some(stamp(T0 + Millis(5000)))] {
        let mut engine = new_engine(json!({}));
        let undated = RegistryEntry {
            status_updated_at: date,
            ..busy(A, 111, T0)
        };
        engine.registry_record(&undated, T0);
        assert_eq!(known(&engine, A).since, T0, "{date:?}");
    }
}

#[test]
fn a_wait_found_in_a_first_record_is_said_once_the_settle_delay_is_over() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&waiting(A, 111, T0 - Millis(40_000)), T0);
    let early = advance(&mut engine, shown_at() - Millis(1));
    assert_eq!(bubbles(&early).len(), 0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(kinds(&shown), [BubbleKind::Question]);
}

#[test]
fn a_record_without_a_status_leaves_the_state_alone() {
    let later = T0 + Millis(10_000);
    let silent = |session_id: &str, pid| RegistryEntry {
        status: None,
        status_updated_at: Some(stamp(later)),
        ..record(session_id, pid)
    };
    let mut engine = new_engine(json!({}));
    engine.registry_record(&busy(A, 111, T0), T0);
    engine.registry_record(&idle_since(B, 222, T0), T0);
    engine.registry_record(&silent(A, 111), later);
    engine.registry_record(&silent(B, 222), later);
    engine.registry_record(&silent(C, 333), later);
    let states = [A, B, C].map(|id| known(&engine, id).state);
    assert_eq!(
        states,
        [SessionState::Busy, SessionState::Idle, SessionState::Idle]
    );
}

#[test]
fn a_wait_without_a_reason_is_a_question() {
    let mut engine = new_engine(json!({}));
    let unexplained = RegistryEntry {
        waiting_for: None,
        ..waiting(A, 111, T0)
    };
    engine.registry_record(&unexplained, T0);
    assert_eq!(known(&engine, A).state, SessionState::Question);
}

#[test]
fn a_permission_or_a_sandbox_is_read_whatever_its_capital_letters() {
    for reason in ["Waiting for Permission", "Run outside the SANDBOX?"] {
        let mut engine = new_engine(json!({}));
        let asks = RegistryEntry {
            waiting_for: Some(reason.to_owned()),
            ..waiting(A, 111, T0)
        };
        engine.registry_record(&asks, T0);
        assert_eq!(
            known(&engine, A).state,
            SessionState::Permission,
            "{reason}"
        );
    }
}

#[test]
fn only_a_newer_record_replaces_the_state_and_dates_it() {
    let at = T0 + Millis(10_000);
    let start = hook(A, "SessionStart");
    let prompt = hook(A, "UserPromptSubmit");
    let done = stop(A, "Done.");
    let asks = stop(A, "Shall we go on?");
    let failed = failure(A, None);
    let steps: [(&HookEvent, RecordOf, SessionState, SessionState); 8] = [
        (&prompt, waiting, SessionState::Busy, SessionState::Question),
        (&prompt, idle_since, SessionState::Busy, SessionState::Done),
        (&done, busy, SessionState::Done, SessionState::Busy),
        (&start, busy, SessionState::Idle, SessionState::Busy),
        (&start, waiting, SessionState::Idle, SessionState::Question),
        (&failed, busy, SessionState::Failed, SessionState::Busy),
        (
            &failed,
            waiting,
            SessionState::Failed,
            SessionState::Question,
        ),
        (&asks, busy, SessionState::Question, SessionState::Busy),
    ];
    for (start, next, before, after) in steps {
        for (age, state) in [(0, before), (1, after)] {
            let mut engine = new_engine(json!({}));
            engine.hook_event(start, at);
            let date = at + Millis(age);
            engine.registry_record(&next(A, 111, date), at + Millis(3000));
            let line = session(&engine, A, at).unwrap();
            let row = format!("{before:?} to {after:?}, {age} ms later");
            assert_eq!((line.state, line.since), (state, date), "{row}");
        }
    }
}

#[test]
fn a_state_read_in_the_registry_is_said_from_the_time_it_is_read() {
    let read = T0 + Millis(30_000);
    let date = T0 + Millis(10_000);
    let steps: [(RecordOf, &str); 2] = [(waiting, "question"), (idle_since, "done")];
    for (next, kind) in steps {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
        engine.registry_record(&next(A, 111, date), read);
        let saved = copy(&engine);
        assert_eq!(saved["sessions"][0]["since"], json!(date));
        let notice = &saved["notices"][0];
        assert_eq!(notice["kind"], kind);
        assert_eq!(notice["createdAt"], json!(read));
        assert_eq!(notice["dueAt"], json!(read + settings(json!({})).settle_ms));
    }
}

#[test]
fn a_first_record_with_an_unknown_status_is_dated_from_the_record() {
    let date = T0 - Millis(5000);
    for status in [None, Some("future-status".to_owned())] {
        let mut engine = new_engine(json!({}));
        let unknown = RegistryEntry {
            status: status.clone(),
            ..idle_since(A, 111, date)
        };
        engine.registry_record(&unknown, T0);
        let known = known(&engine, A);
        let expected = (SessionState::Idle, date);
        assert_eq!((known.state, known.since), expected, "{status:?}");
    }
}

#[test]
fn a_permission_read_in_the_registry_stays_certain() {
    let asks = RegistryEntry {
        waiting_for: Some("permission prompt".to_owned()),
        ..waiting(A, 111, T0)
    };
    for first in [true, false] {
        let mut engine = new_engine(json!({}));
        if !first {
            engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(1));
        }
        engine.registry_record(&asks, T0);
        let stale = T0 + settings(json!({})).stale_ms;
        advance(&mut engine, stale);
        let known = known(&engine, A);
        assert_eq!(known.state, SessionState::Permission, "first: {first}");
        assert!(known.wait_confirmed, "first: {first}");
        assert!(!known.uncertain, "first: {first}");
        let badge = Badge {
            count: 1,
            tone: BadgeTone::Urgent,
        };
        assert_eq!(engine.view(stale).badge, Some(badge), "first: {first}");
    }
}

#[test]
fn a_question_becomes_a_permission_when_a_newer_record_says_so() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Shall we go on?"), T0);
    let asks = RegistryEntry {
        waiting_for: Some("permission prompt".to_owned()),
        ..waiting(A, 111, T0 + Millis(1000))
    };
    engine.registry_record(&asks, T0 + Millis(1000));
    assert_eq!(known(&engine, A).state, SessionState::Permission);
}

#[test]
fn a_record_confirms_a_wait_up_to_five_seconds_younger_than_itself() {
    for start in [permission(A), stop(A, "Shall we go on?")] {
        for (age, confirmed) in [(5000, true), (5001, false)] {
            let mut engine = new_engine(json!({}));
            engine.hook_event(&start, T0);
            engine.registry_record(&waiting(A, 111, T0 - Millis(age)), T0 + Millis(100));
            let session = known(&engine, A);
            assert_eq!(session.wait_confirmed, confirmed, "{} {age}", start.event);
            assert_eq!(session.since, T0);
        }
    }
}

#[test]
fn an_idle_record_ends_only_a_turn_that_can_have_ended() {
    let ends = |state: &str, tracked: bool, confirmed: bool, replay: bool, age: i64| {
        let mut engine = new_engine(json!({}));
        let saved = json!({"version": 1, "sessions": [{
            "id": A, "pid": 111, "state": state, "since": T0, "tracked": tracked,
            "waitConfirmed": confirmed
        }]});
        let at = T0 + Millis(age);
        engine.restore(&saved, at);
        if replay {
            engine.begin_replay();
        }
        engine.registry_record(&idle_since(A, 111, at), at);
        known(&engine, A).state == SessionState::Done
    };
    assert!(ends("busy", true, false, false, 1));
    assert!(ends("permission", true, false, false, 1));
    assert!(ends("question", true, true, false, 1));
    assert!(ends("question", false, false, false, 1));
    assert!(!ends("question", true, false, false, 60_000));
    assert!(!ends("question", true, false, true, 5000));
    assert!(ends("question", true, false, true, 5001));
    assert!(!ends("idle", true, true, true, 60_000));
    assert!(!ends("failed", true, true, true, 60_000));
}

#[test]
fn a_scan_removes_a_session_without_a_process_only_after_the_rest_delay() {
    let rest = settings(json!({})).done_rest_ms;
    for (silence, left) in [(rest, 1), (rest + Millis(1), 0)] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
        engine.registry_sync(&[], T0 + silence);
        assert_eq!(engine.stats().sessions, left, "{silence:?}");
    }
    let mut engine = new_engine(json!({}));
    let saved = json!({"version": 1, "sessions": [{"id": A, "state": "idle", "since": T0}]});
    engine.restore(&saved, T0);
    engine.registry_sync(&[], T0);
    assert_eq!(engine.stats().sessions, 0, "no event at all");
}

#[test]
fn a_session_heard_since_is_kept_by_the_scan() {
    let rest = settings(json!({})).done_rest_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "SessionStart"), T0);
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + rest);
    engine.registry_sync(&[], T0 + rest + Millis(1));
    assert_eq!(engine.stats().sessions, 1);
}

#[test]
fn a_record_gone_removes_the_session_of_its_process_only() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    engine.registry_record(&record(B, 222), T0);
    engine.registry_gone(111, T0);
    let left = engine.snapshot().sessions.into_iter();
    assert_eq!(left.map(|session| session.id).collect::<Vec<_>>(), [B]);
}

#[test]
fn a_start_time_that_is_not_known_never_means_another_program() {
    for (known, read) in [
        (Some("1000"), ""),
        (Some(""), "1000"),
        (None, "1000"),
        (Some("1000"), "1000"),
    ] {
        let mut engine = new_engine(json!({}));
        let started = RegistryEntry {
            proc_start: known.map(str::to_owned),
            ..record(A, 111)
        };
        engine.registry_record(&started, T0);
        engine.process_info(111, Some(&process(ProcState::Running, read)), T0);
        assert_eq!(engine.stats().sessions, 1, "{known:?} {read:?}");
    }
}

#[test]
fn a_stopped_program_is_said_after_the_settle_delay_unless_it_resumes_before() {
    let stopped = process(ProcState::Stopped, "1000");
    let running = process(ProcState::Running, "1000");
    let mut engine = new_engine(json!({}));
    engine.registry_record(&idle_since(A, 111, T0), T0);
    engine.process_info(111, Some(&stopped), T0);
    assert_eq!(engine.next_deadline(), Some(shown_at()));
    engine.process_info(111, Some(&running), T0 + Millis(100));
    let forgotten = T0 + settings(json!({})).forgotten_ms;
    assert_eq!(engine.next_deadline(), Some(forgotten));
    assert_eq!(engine.stats().notices, 0);
}

#[test]
fn a_wait_seen_before_it_turned_uncertain_is_not_said_again_when_confirmed() {
    let stale = T0 + settings(json!({})).stale_ms;
    for (marked, said) in [(false, 1), (true, 0)] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&permission(A), T0);
        advance(&mut engine, shown_at());
        if marked {
            engine.action(&seen(A), shown_at() + Millis(1000));
        }
        advance(&mut engine, stale);
        assert!(known(&engine, A).uncertain);
        engine.registry_record(&waiting(A, 111, T0), stale + Millis(1000));
        assert_eq!(engine.stats().notices, said, "seen: {marked}");
    }
}

#[test]
fn a_wait_certain_again_goes_on_with_its_next_reminder() {
    let stale = T0 + settings(reminders()).stale_ms;
    let mut engine = new_engine(reminders());
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, stale);
    let at = stale + Millis(1000);
    engine.registry_record(&waiting(A, 111, T0), at);
    let saved = copy(&engine);
    let notice = &saved["notices"][0];
    assert_eq!(notice["stage"], 1);
    assert_eq!(notice["createdAt"], json!(at));
    assert_eq!(notice["dueAt"], json!(at + settings(json!({})).settle_ms));
}

#[test]
fn a_certain_wait_confirmed_again_is_not_said_again() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    advance(&mut engine, shown_at());
    for after in [1000, 2000] {
        let at = shown_at() + Millis(after);
        engine.registry_record(&waiting(A, 111, at), at);
        assert_eq!(engine.stats().notices, 0);
    }
}

#[test]
fn a_wait_already_said_before_a_stop_is_not_said_again_when_the_replay_confirms_it() {
    let at = T0 + Millis(60_000);
    for (shown, said) in [(0, 1), (1, 0)] {
        let saved = json!({"version": 1, "sessions": [{
            "id": A, "pid": 111, "state": "permission", "since": T0, "tracked": true,
            "uncertain": true, "shown": shown
        }]});
        let mut engine = new_engine(json!({}));
        engine.restore(&saved, at);
        engine.begin_replay();
        engine.registry_record(&waiting(A, 111, T0), at);
        engine.end_replay(at);
        let effects = advance(&mut engine, at + Millis(60_000));
        assert_eq!(bubbles(&effects).len(), said, "shown: {shown}");
    }
}
