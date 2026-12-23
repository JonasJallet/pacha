use super::bubbles::{busy, waiting};
use super::decisions::{ask, reply, shown_request};
use super::held::seen;
use super::quota::rate_limit;
use super::reset_times::feed_five_hour;
use super::snapshot::copy;
use super::turns::process;
use super::usage::feed_context;
use super::{
    A, B, C, R1, T0, advance, bash, bubbles, close, command, failure, hook, idle_since, kinds,
    new_engine, permission, plan, record, replies, session, settings, shown_at, speaking, status,
    stop, utc,
};
use pacha_core::engine::{
    BubbleClose, BubbleKind, Effect, Engine, ReplyBody, Session, SessionState,
};
use pacha_core::reader::{Hook, HookEvent, ProcState, RegistryEntry, Status, parse_hook};
use pacha_core::time::Millis;
use serde_json::{Value, json};

pub(super) type Input = (&'static str, fn(&mut Engine, Millis));

#[expect(
    clippy::unwrap_used,
    reason = "a session that is not known is a mistake the test reports"
)]
pub(super) fn known(engine: &Engine, session_id: &str) -> Session {
    let mut sessions = engine.snapshot().sessions.into_iter();
    sessions.find(|session| session.id == session_id).unwrap()
}

pub(super) fn notification(kind: &str) -> HookEvent {
    HookEvent {
        notification_type: Some(kind.to_owned()),
        message: Some("Claude needs\n  you".to_owned()),
        ..hook(A, "Notification")
    }
}

#[test]
fn whatever_comes_in_what_is_due_is_said_at_once() {
    let inputs: [Input; 9] = [
        ("RequestEnd", |engine, at| {
            engine.hook_event(&hook(B, "RequestEnd"), at);
        }),
        ("SessionEnd", |engine, at| {
            engine.hook_event(&hook(B, "SessionEnd"), at);
        }),
        ("an unknown event", |engine, at| {
            engine.hook_event(&hook(B, "FutureEvent"), at);
        }),
        ("a record", |engine, at| {
            engine.registry_record(&record(B, 222), at);
        }),
        ("a record gone", |engine, at| engine.registry_gone(222, at)),
        ("a scan", |engine, at| engine.registry_sync(&[111], at)),
        ("a process", |engine, at| {
            engine.process_info(111, Some(&process(ProcState::Running, "1000")), at);
        }),
        ("a status line", |engine, at| {
            engine.status_info(Some(&status(B)), &utc, at);
        }),
        ("a title", |engine, at| {
            engine.session_title(&A.into(), "Rewrite", at);
        }),
    ];
    for (what, input) in inputs {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&idle_since(A, 111, T0 - Millis(1000)), T0 - Millis(1000));
        engine.hook_event(&permission(A), T0);
        engine.drain_effects();
        input(&mut engine, shown_at());
        let shown = bubbles(&engine.drain_effects());
        assert_eq!(kinds(&shown), [BubbleKind::Permission], "{what}");
    }
}

#[test]
fn what_concerns_no_known_session_or_says_nothing_wakes_nothing() {
    let inputs: [Input; 4] = [
        ("an event after the end", |engine, at| {
            engine.hook_event(&hook(B, "UserPromptSubmit"), at);
        }),
        ("an unknown pid", |engine, at| {
            engine.process_info(999, Some(&process(ProcState::Missing, "1000")), at);
        }),
        ("a process without news", |engine, at| {
            engine.process_info(111, None, at);
        }),
        ("an unreadable status line", |engine, at| {
            engine.status_info(None, &utc, at);
        }),
    ];
    for (what, input) in inputs {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&idle_since(A, 111, T0 - Millis(1000)), T0 - Millis(1000));
        engine.hook_event(&hook(B, "SessionEnd"), T0);
        engine.hook_event(&permission(A), T0);
        engine.drain_effects();
        input(&mut engine, shown_at());
        assert_eq!(engine.drain_effects(), Vec::<Effect>::new(), "{what}");
        assert_eq!(engine.stats().sessions, 1, "{what}");
    }
}

#[test]
fn the_end_of_an_unknown_session_leaves_no_trace() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&hook(A, "SessionEnd"), T0);
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert_eq!(engine.journal(), []);
}

#[test]
fn a_session_that_ends_leaves_nothing_to_say() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 111), T0);
    feed_context(&mut engine, A, 60.0, T0);
    feed_context(&mut engine, A, 75.0, T0);
    engine.process_info(111, Some(&process(ProcState::Stopped, "1000")), T0);
    engine.hook_event(&permission(A), T0);
    assert_eq!(engine.stats().notices, 3);
    engine.hook_event(&hook(A, "SessionEnd"), T0 + Millis(100));
    assert_eq!(engine.stats().notices, 0);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn an_event_is_too_late_during_the_whole_minute_after_the_end() {
    for (after, sessions) in [(59_999, 0), (60_000, 1)] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&hook(A, "SessionEnd"), T0);
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(after));
        assert_eq!(engine.stats().sessions, sessions, "{after}");
    }
}

fn ends(engine: &mut Engine, names: &[String], at: Millis) {
    for name in names {
        engine.hook_event(&hook(name, "SessionEnd"), at);
    }
}

fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|index| format!("s{index:03}")).collect()
}

#[test]
fn ends_more_than_a_minute_old_make_room_for_the_recent_ones() {
    for (after, remembered) in [(60_000, false), (60_001, true)] {
        let mut engine = new_engine(json!({}));
        ends(&mut engine, &numbered(99), T0);
        ends(&mut engine, &["s000".to_owned()], T0 + Millis(59_000));
        let at = T0 + Millis(after);
        ends(&mut engine, &[A.to_owned(), B.to_owned()], at);
        engine.hook_event(&hook("s000", "UserPromptSubmit"), at);
        assert_eq!(
            session(&engine, "s000", at).is_none(),
            remembered,
            "{after}"
        );
    }
}

#[test]
fn an_empty_field_of_a_hook_changes_nothing_known() {
    let mut engine = new_engine(json!({}));
    let first = HookEvent {
        title: Some("Rewrite".to_owned()),
        ..hook(A, "SessionStart")
    };
    engine.hook_event(&first, T0);
    for empty in [None, Some(String::new())] {
        let blank = HookEvent {
            cwd: empty.clone(),
            title: empty,
            ..hook(A, "SessionStart")
        };
        engine.hook_event(&blank, T0);
        let known = known(&engine, A);
        assert_eq!(known.cwd.as_deref(), Some("/home/x/Dev/test"));
        assert_eq!(known.title.as_deref(), Some("Rewrite"));
    }
}

#[test]
fn every_name_of_a_session_is_kept_on_one_line() {
    let long = || Some(" The\n big\t\trewrite ".to_owned());
    let named = |source: &str| RegistryEntry {
        name: long(),
        name_source: Some(source.to_owned()),
        ..record(A, 111)
    };
    let mut engine = new_engine(json!({}));
    let titled = HookEvent {
        title: long(),
        ..hook(A, "SessionStart")
    };
    engine.hook_event(&titled, T0);
    assert_eq!(known(&engine, A).title.as_deref(), Some("The big rewrite"));
    engine.registry_record(&named("user"), T0);
    engine.registry_record(&named("derived"), T0);
    engine.session_title(&A.into(), &long().unwrap(), T0);
    let renamed = Status {
        session_name: Some("Its\nnew name".to_owned()),
        ..status(A)
    };
    engine.status_info(Some(&renamed), &utc, T0);
    let known = known(&engine, A);
    assert_eq!(known.given_name.as_deref(), Some("The big rewrite"));
    assert_eq!(known.derived_name.as_deref(), Some("The big rewrite"));
    assert_eq!(known.ai_title.as_deref(), Some("The big rewrite"));
    assert_eq!(known.title.as_deref(), Some("Its new name"));
}

#[test]
fn the_detail_of_a_request_leaves_out_what_is_empty() {
    for (tool, command, detail) in [
        (Some("Bash"), "npm test", "Bash : npm test"),
        (Some("Bash"), "", "Bash"),
        (Some(""), "npm test", "npm test"),
        (None, "npm test", "npm test"),
    ] {
        let mut engine = new_engine(json!({}));
        let asks = HookEvent {
            tool: tool.map(str::to_owned),
            ..bash(A, command)
        };
        engine.hook_event(&asks, T0);
        assert_eq!(session(&engine, A, T0).unwrap().detail, detail);
    }
}

#[test]
fn a_request_is_a_new_one_after_five_seconds_or_for_another_command() {
    let asks = |detail: &str| HookEvent {
        tool: None,
        ..bash(A, detail)
    };
    for (first, second, after, since, detail) in [
        ("a", "a", 5000, 0, "a"),
        ("a", "a", 5001, 5001, "a"),
        ("a", "b", 1, 1, "b"),
        ("a", "", 1, 0, "a"),
        ("", "b", 1, 0, "b"),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&asks(first), T0);
        engine.hook_event(&asks(second), T0 + Millis(after));
        let line = session(&engine, A, T0 + Millis(after)).unwrap();
        let expected = (T0 + Millis(since), detail);
        let found = (line.since, line.detail.as_str());
        assert_eq!(found, expected, "{first:?} then {second:?}, {after}");
    }
}

#[test]
fn a_new_request_is_confirmed_only_if_the_one_before_was() {
    let later = T0 + Millis(10_000);
    for confirmed in [false, true] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&bash(A, "npm test"), T0);
        if confirmed {
            engine.registry_record(&waiting(A, 111, T0), T0);
        }
        engine.hook_event(&bash(A, "git push"), later);
        let known = known(&engine, A);
        assert_eq!(known.wait_confirmed, confirmed);
        assert_eq!(known.since, later, "confirmed: {confirmed}");
    }
}

#[test]
fn a_permission_after_a_confirmed_question_has_yet_to_be_confirmed() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&waiting(A, 111, T0), T0);
    let asked = known(&engine, A);
    assert_eq!(asked.state, SessionState::Question);
    assert!(asked.wait_confirmed);
    engine.hook_event(&permission(A), T0 + Millis(10_000));
    let known = known(&engine, A);
    assert_eq!(known.state, SessionState::Permission);
    assert!(!known.wait_confirmed);
}

#[test]
fn an_empty_request_id_is_no_request() {
    let source = json!({
        "session_id": A, "hook_event_name": "PermissionRequest", "tool_name": "Bash",
        "tool_input": {"command": "git push"}, "pacha_request": "",
    });
    let Some(Hook::Event(asked)) = parse_hook(&source.to_string()) else {
        panic!("a permission request is read as an event");
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&asked, T0);
    let effects = advance(&mut engine, shown_at());
    assert_eq!(bubbles(&effects)[0].decision, None);
    engine.hook_event(&hook(A, "SessionEnd"), shown_at());
    engine.drain_effects();
    engine.hook_event(&asked, shown_at());
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
}

#[test]
fn a_request_is_handed_back_when_another_bubble_of_its_session_takes_its_place() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::Never), T0);
    engine.hook_event(&ask(A, "r1", plan(), "ExitPlanMode"), T0);
    feed_context(&mut engine, A, 60.0, T0);
    assert_eq!(bubbles(&advance(&mut engine, shown_at())).len(), 1);
    feed_context(&mut engine, A, 75.0, shown_at());
    let effects = advance(&mut engine, shown_at() + settings(json!({})).settle_ms);
    assert_eq!(kinds(&bubbles(&effects)), [BubbleKind::Context]);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn every_notification_that_asks_makes_a_question_of_its_message() {
    for kind in [
        "agent_needs_input",
        "elicitation_dialog",
        "elicitation_dialog_form",
        "elicitation_url_dialog",
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&notification(kind), T0);
        let known = known(&engine, A);
        assert_eq!(known.state, SessionState::Question, "{kind}");
        assert_eq!(known.detail, "Claude needs you", "{kind}");
    }
}

#[test]
fn the_message_of_a_notification_writes_out_what_is_hidden() {
    for kind in ["permission_prompt", "agent_needs_input"] {
        let event = HookEvent {
            message: Some("a\u{feff}b\u{202e}\n c\u{feff}".to_owned()),
            ..notification(kind)
        };
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        assert_eq!(
            session(&engine, A, T0).unwrap().detail,
            "a‹U+FEFF›b‹U+202E› c‹U+FEFF›",
            "{kind}"
        );
    }
}

#[test]
fn a_notification_that_asks_nothing_leaves_the_session_at_work() {
    for kind in [
        "elicitation_complete",
        "elicitation_response",
        "auth_success",
        "permission_prompt_closed",
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0);
        engine.hook_event(&notification(kind), T0 + Millis(1000));
        let known = known(&engine, A);
        let expected = (SessionState::Busy, T0);
        assert_eq!((known.state, known.since), expected, "{kind}");
    }
}

#[test]
fn an_idle_notification_ends_nothing_but_a_session_at_work() {
    for (start, state) in [
        (hook(A, "SessionStart"), SessionState::Idle),
        (permission(A), SessionState::Permission),
        (stop(A, "Shall we go on?"), SessionState::Question),
        (failure(A, None), SessionState::Failed),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&start, T0);
        engine.hook_event(&notification("idle_prompt"), T0 + Millis(1000));
        assert_eq!(known(&engine, A).state, state);
    }
}

#[test]
fn a_truncated_end_of_turn_does_not_count_its_agents() {
    let mut engine = new_engine(json!({}));
    let cut = HookEvent {
        background_agents: 2,
        partial: true,
        ..stop(A, "Done.")
    };
    engine.hook_event(&cut, T0);
    assert_eq!(known(&engine, A).state, SessionState::Done);
}

#[test]
fn an_end_of_turn_with_agents_running_has_the_status_line_read() {
    let mut engine = new_engine(json!({}));
    let running = HookEvent {
        background_agents: 1,
        ..stop(A, "Done.")
    };
    engine.hook_event(&running, T0);
    assert_eq!(known(&engine, A).state, SessionState::Busy);
    let read = Effect::ReadStatus {
        session_id: A.into(),
    };
    assert_eq!(engine.drain_effects(), [read]);
}

#[test]
fn a_wait_or_a_failure_keeps_the_background_tasks() {
    let asks = HookEvent {
        background_tasks: 2,
        ..stop(A, "Shall we go on?")
    };
    let mut engine = new_engine(json!({}));
    for (event, after, state) in [
        (asks, 0, SessionState::Question),
        (permission(A), 10_000, SessionState::Permission),
        (failure(A, None), 20_000, SessionState::Failed),
    ] {
        engine.hook_event(&event, T0 + Millis(after));
        let known = known(&engine, A);
        assert_eq!((known.state, known.background), (state, 2));
    }
}

#[test]
fn a_turn_ended_after_a_permission_still_counts_its_tasks() {
    let mut engine = new_engine(json!({}));
    let done = HookEvent {
        background_tasks: 2,
        ..stop(A, "Done.")
    };
    engine.hook_event(&done, T0);
    advance(&mut engine, T0 + Millis(20_000));
    engine.hook_event(&permission(A), T0 + Millis(30_000));
    let ended = T0 + Millis(31_000);
    engine.registry_record(&idle_since(A, 111, ended), ended);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(90_000)));
    assert_eq!(kinds(&shown), [BubbleKind::Done]);
    assert_eq!(
        shown[0].lines,
        ["test a fini son tour. 2 tâche(s) de fond tournent encore."]
    );
}

fn failed_without_an_error(reasons: Value) -> String {
    let mut engine = speaking(
        |table| {
            table.insert("reasons".to_owned(), reasons);
        },
        json!({}),
    );
    engine.hook_event(&failure(A, None), T0);
    known(&engine, A).detail
}

#[test]
fn a_failure_without_an_error_reads_the_reason_null_as_javascript_does() {
    let reasons = json!({"null": "no reason given", "unknown": "unknown"});
    assert_eq!(failed_without_an_error(reasons), "no reason given");
}

#[test]
fn a_failure_without_any_reason_in_the_language_says_error() {
    assert_eq!(failed_without_an_error(json!({})), "error");
}

#[test]
fn only_a_quota_stop_has_the_return_of_the_quota_said() {
    for (stopped, said) in [
        (rate_limit(A), vec![BubbleKind::QuotaBack]),
        (failure(A, Some("server_error")), vec![]),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&stopped, T0);
        feed_five_hour(&mut engine, 60.0, Some(R1), T0 + Millis(1000));
        advance(&mut engine, R1 - Millis(1));
        let shown = bubbles(&advance(&mut engine, R1));
        assert_eq!(kinds(&shown), said, "{:?}", stopped.error);
    }
}

#[test]
fn a_new_state_forgets_the_old_one_but_an_end_of_turn_keeps_the_tasks() {
    let at = T0 + Millis(10_000);
    let saved = json!({"version": 1, "sessions": [{
        "id": A, "pid": 111, "procStart": "1000", "cwd": "/home/x/Dev/test",
        "derivedName": "test-11", "tracked": true, "state": "permission", "since": T0,
        "seen": true, "uncertain": true, "waitConfirmed": true, "detail": "Bash : npm test",
        "background": 3, "forgottenAnnounced": true, "shown": 2
    }]});
    for (next, state, background) in [
        (busy(A, 111, at), SessionState::Busy, 0),
        (idle_since(A, 111, at), SessionState::Done, 3),
    ] {
        let mut engine = new_engine(json!({}));
        engine.restore(&saved, at);
        let old = known(&engine, A);
        engine.registry_record(&next, at);
        assert_eq!(
            known(&engine, A),
            Session {
                state,
                since: at,
                seen: false,
                uncertain: false,
                wait_confirmed: false,
                detail: String::new(),
                background,
                shown: 0,
                forgotten_announced: false,
                derived_name: Some("test-11".to_owned()),
                ..old
            }
        );
    }
}

#[test]
fn the_peak_counts_the_waits_until_none_is_left() {
    let mut engine = new_engine(json!({}));
    let mut peaks = Vec::new();
    let mut feed = |event: &HookEvent| {
        engine.hook_event(event, T0);
        peaks.push(copy(&engine)["attentionPeak"].clone());
    };
    feed(&permission(A));
    feed(&stop(B, "Shall we go on?"));
    feed(&failure(C, Some("server_error")));
    feed(&hook(A, "UserPromptSubmit"));
    feed(&hook(B, "UserPromptSubmit"));
    feed(&hook(C, "SessionEnd"));
    feed(&permission(A));
    assert_eq!(peaks, [1, 2, 3, 3, 3, 0, 1]);
}

#[test]
fn a_permission_answered_before_it_is_said_leaves_nothing_to_say() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(100));
    assert_eq!(engine.stats().notices, 0);
    assert_eq!(engine.next_deadline(), None);
}

#[test]
fn seen_leaves_a_question_or_a_failure_as_it_is_and_puts_a_finished_session_at_rest() {
    for (start, state) in [
        (stop(A, "Shall we go on?"), SessionState::Question),
        (failure(A, None), SessionState::Failed),
        (stop(A, "Done."), SessionState::Idle),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&start, T0);
        engine.action(&seen(A), T0 + Millis(1000));
        let known = known(&engine, A);
        let expected = (state, true, T0);
        let found = (known.state, known.seen, known.since);
        assert_eq!(found, expected, "{state:?}");
    }
}

#[test]
fn seen_on_a_session_at_work_or_at_rest_changes_nothing() {
    for start in ["UserPromptSubmit", "SessionStart"] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&hook(A, start), T0);
        let before = known(&engine, A);
        let written = engine.journal().len();
        engine.action(&seen(A), T0);
        assert_eq!(known(&engine, A), before, "{start}");
        assert_eq!(engine.journal().len(), written, "{start}");
    }
}

#[test]
fn what_a_session_leaves_is_answered_then_hidden_then_read_or_forgotten() {
    let forget = Effect::Forget {
        session_id: A.into(),
    };
    let read = Effect::ReadStatus {
        session_id: A.into(),
    };
    for (next, last) in [
        ("SessionEnd", &forget),
        ("UserPromptSubmit", &read),
        ("Stop", &read),
        ("StopFailure", &read),
    ] {
        let engine = new_engine(json!({}));
        let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", engine);
        engine.hook_event(&hook(A, next), T0 + Millis(2000));
        let left = [
            reply("r1", ReplyBody::Gone),
            Effect::HideBubble { id: shown[0].id },
            last.clone(),
        ];
        assert_eq!(engine.drain_effects(), left, "{next}");
    }
}
