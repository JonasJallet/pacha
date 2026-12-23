use super::bubbles::busy;
use super::cards::request_end;
use super::hooks::{Input, notification};
use super::turns::process;
use super::{
    A, B, T0, advance, bubbles, close, command, discreet, hidden, hook, idle_since, kinds,
    new_engine, plan, question, record, replies, settings, shown_at, stop,
};
use crate::reader::label;
use pacha_core::engine::{
    Action, Bubble, BubbleClose, BubbleKind, DecisionCard, Effect, Engine, EnvironmentChange, Mood,
    ReplyBody, Verdict,
};
use pacha_core::reader::{HookEvent, Line, ProcState, Question, Request, RequestKind, Tone};
use pacha_core::time::Millis;
use serde_json::json;

pub(super) fn ask(session_id: &str, request_id: &str, request: Request, tool: &str) -> HookEvent {
    HookEvent {
        tool: Some(tool.to_owned()),
        tool_detail: "git push".to_owned(),
        request_id: Some(request_id.into()),
        request: Some(request),
        ..hook(session_id, "PermissionRequest")
    }
}

pub(super) fn reply(request_id: &str, body: ReplyBody) -> Effect {
    Effect::Reply {
        request_id: request_id.into(),
        body,
    }
}

pub(super) fn shown_request(
    session_id: &str,
    request_id: &str,
    request: Request,
    tool: &str,
    mut engine: Engine,
) -> (Engine, Vec<Bubble>) {
    engine.hook_event(&ask(session_id, request_id, request, tool), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    (engine, shown)
}

pub(super) fn decide(request_id: &str, value: Verdict) -> Action {
    Action::Decide {
        request_id: request_id.into(),
        value,
    }
}

pub(super) fn answer(request_id: &str, label: &str) -> Action {
    Action::Answer {
        request_id: request_id.into(),
        label: label.to_owned(),
    }
}

pub(super) fn request_ids(shown: &[Bubble]) -> Vec<Option<&str>> {
    shown
        .iter()
        .map(|bubble| {
            bubble
                .decision
                .as_ref()
                .map(|decision| decision.request_id.as_str())
        })
        .collect()
}

#[test]
fn a_permission_request_shows_a_decision_bubble_with_its_card() {
    let (_, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, BubbleKind::Permission);
    assert_eq!(shown[0].lines, ["Je peux lancer ça ?"]);
    assert_eq!(
        shown[0].decision,
        Some(DecisionCard {
            request_id: "r1".into(),
            kind: RequestKind::Command,
            tool: "Bash".to_owned(),
            name: "test".to_owned(),
            folder: Some("/home/x/Dev/test".to_owned()),
            lines: vec![Line {
                text: "git push".to_owned(),
                tone: Tone::Plain,
            }],
            choices: None,
            masked: false,
            truncated: false,
            text_at: None,
        })
    );
}

#[test]
fn allowing_emits_a_reply_then_a_short_result_bubble() {
    let defaults = settings(json!({}));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.action(&decide("r1", Verdict::Allow), shown_at() + Millis(2000));
    let effects = engine.drain_effects();
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Allow)]);
    let result = bubbles(&effects);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].kind, BubbleKind::Decided);
    assert_eq!(result[0].lines, ["Validé · Claude continue"]);
    assert_eq!(result[0].decision, None);
    let later = advance(
        &mut engine,
        shown_at() + Millis(2000) + defaults.decision_result_ms,
    );
    assert!(
        hidden(&later).contains(&result[0].id),
        "the result goes away"
    );
}

#[test]
fn denying_emits_a_deny_reply() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.action(&decide("r1", Verdict::Deny), shown_at() + Millis(2000));
    let effects = engine.drain_effects();
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Deny)]);
    assert_eq!(
        bubbles(&effects)[0].lines,
        ["Refusé · Claude attend tes instructions"]
    );
}

#[test]
fn answering_a_question_emits_the_chosen_label() {
    let (mut engine, shown) = shown_request(
        A,
        "r1",
        question(),
        "AskUserQuestion",
        new_engine(json!({})),
    );
    assert_eq!(shown[0].lines, ["Je crée salut.txt ?"]);
    let card = shown[0].decision.as_ref().unwrap();
    assert_eq!(card.choices, Some(vec![label("Oui"), label("Non")]));
    assert_eq!(card.lines, Vec::<Line>::new());
    engine.action(&answer("r1", "Peut-être"), shown_at() + Millis(1000));
    assert_eq!(replies(&engine.drain_effects()), Vec::<Effect>::new());
    engine.action(&answer("r1", "Oui"), shown_at() + Millis(2000));
    let effects = engine.drain_effects();
    assert_eq!(
        replies(&effects),
        [reply(
            "r1",
            ReplyBody::Answer {
                label: "Oui".to_owned()
            }
        )]
    );
    assert_eq!(bubbles(&effects)[0].lines, ["« Oui » envoyé à Claude"]);
}

#[test]
fn a_reply_for_another_request_id_changes_nothing() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.action(&decide("zz", Verdict::Allow), shown_at() + Millis(1000));
    let effects = engine.drain_effects();
    assert_eq!(replies(&effects), Vec::<Effect>::new());
    assert_eq!(hidden(&effects), Vec::<u64>::new());
}

#[test]
fn the_session_moving_on_releases_the_request_with_gone_and_hides_its_card() {
    let moves: [Input; 14] = [
        ("busy again", |engine, at| {
            engine.registry_record(&busy(A, 111, at), at);
        }),
        ("a prompt", |engine, at| {
            engine.hook_event(&hook(A, "UserPromptSubmit"), at);
        }),
        ("the end of the turn", |engine, at| {
            engine.hook_event(&stop(A, "Done."), at);
        }),
        ("a question at the end of the turn", |engine, at| {
            engine.hook_event(&stop(A, "Shall we go on?"), at);
        }),
        ("agents still running", |engine, at| {
            let running = HookEvent {
                background_agents: 2,
                ..stop(A, "Done.")
            };
            engine.hook_event(&running, at);
        }),
        ("a question from an agent", |engine, at| {
            engine.hook_event(&notification("agent_needs_input"), at);
        }),
        ("a permission without an id", |engine, at| {
            engine.hook_event(&hook(A, "PermissionRequest"), at);
        }),
        ("the end of the session", |engine, at| {
            engine.hook_event(&hook(A, "SessionEnd"), at);
        }),
        ("a record gone", |engine, at| engine.registry_gone(111, at)),
        ("a scan without it", |engine, at| {
            engine.registry_sync(&[], at);
        }),
        ("another session in its process", |engine, at| {
            engine.registry_record(&record(B, 111), at);
        }),
        ("a program gone", |engine, at| {
            engine.process_info(111, Some(&process(ProcState::Missing, "")), at);
        }),
        ("another program", |engine, at| {
            engine.process_info(111, Some(&process(ProcState::Running, "9")), at);
        }),
        ("idle in the registry", |engine, at| {
            engine.registry_record(&idle_since(A, 111, at), at);
        }),
    ];
    for (what, apply) in moves {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&record(A, 111), T0);
        let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
        apply(&mut engine, T0 + Millis(10_000));
        let effects = engine.drain_effects();
        let gone = reply("r1", ReplyBody::Gone);
        assert_eq!(replies(&effects), [gone], "{what}");
        assert_eq!(hidden(&effects), [1], "{what}");
    }
}

#[test]
fn a_permission_prompt_notification_keeps_the_request_open() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.hook_event(
        &HookEvent {
            notification_type: Some("permission_prompt".to_owned()),
            message: Some("Claude needs your permission".to_owned()),
            ..hook(A, "Notification")
        },
        shown_at() + Millis(6000),
    );
    assert_eq!(replies(&engine.drain_effects()), Vec::<Effect>::new());
    engine.action(&decide("r1", Verdict::Allow), shown_at() + Millis(7000));
    assert_eq!(replies(&engine.drain_effects()).len(), 1);
}

#[test]
fn a_new_request_in_the_same_session_releases_the_previous_one() {
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.hook_event(&ask(A, "r2", command(), "Bash"), shown_at() + Millis(1000));
    assert_eq!(
        replies(&engine.drain_effects()),
        [reply("r1", ReplyBody::Gone)]
    );
    let shown = bubbles(&advance(&mut engine, shown_at() + Millis(10_000)));
    assert_eq!(
        shown.last().unwrap().decision.as_ref().unwrap().request_id,
        "r2"
    );
}

#[test]
fn requestend_closes_the_request_without_a_reply() {
    let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.hook_event(&request_end(A, Some("r1")), shown_at() + Millis(1000));
    let effects = engine.drain_effects();
    assert_eq!(replies(&effects), Vec::<Effect>::new());
    assert!(hidden(&effects).contains(&shown[0].id));
    engine.action(&decide("r1", Verdict::Allow), shown_at() + Millis(2000));
    assert_eq!(replies(&engine.drain_effects()), Vec::<Effect>::new());
}

#[test]
fn a_plan_or_a_multi_select_menu_shows_no_decision() {
    let shown = shown_request(A, "r1", plan(), "ExitPlanMode", new_engine(json!({}))).1[0].clone();
    assert_eq!(shown.decision, None);
    assert!(shown.lines[0].contains("permission"));
    let several = Request {
        kind: RequestKind::Question,
        lines: Vec::new(),
        questions: vec![Question {
            question: "Lesquels ?".to_owned(),
            labels: vec![label("A"), label("B")],
            multi_select: true,
        }],
        truncated: false,
        text_at: None,
    };
    assert_eq!(
        shown_request(A, "r1", several, "AskUserQuestion", new_engine(json!({}))).1[0].decision,
        None
    );
}

#[test]
fn in_discreet_mode_the_card_is_masked() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    let (_, shown) = shown_request(A, "r1", command(), "Bash", engine);
    assert!(shown[0].decision.as_ref().unwrap().masked);
    let mut question_engine = new_engine(json!({}));
    question_engine.set_environment(&discreet(true), T0);
    assert_eq!(
        shown_request(A, "r1", question(), "AskUserQuestion", question_engine).1[0].decision,
        None
    );
}

#[test]
fn turning_discreet_on_re_shows_the_decision_masked() {
    let defaults = settings(json!({}));
    let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    engine.set_environment(&discreet(true), shown_at() + Millis(1000));
    let effects = advance(&mut engine, shown_at() + Millis(1000) + defaults.gap_ms);
    assert!(hidden(&effects).contains(&shown[0].id));
    let again = bubbles(&effects);
    assert_eq!(again.len(), 1);
    let card = again[0].decision.as_ref().unwrap();
    assert_eq!(card.request_id, "r1");
    assert!(card.masked);
}

#[test]
fn in_quiet_mode_a_request_is_released_at_once_with_gone() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(
        &EnvironmentChange {
            quiet: Some(true),
            ..EnvironmentChange::default()
        },
        T0,
    );
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    let effects = advance(&mut engine, shown_at());
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
    assert_eq!(bubbles(&effects), Vec::<Bubble>::new());
}

#[test]
fn a_request_without_an_id_keeps_the_bubble_of_today() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "npm run build".to_owned(),
            ..hook(B, "PermissionRequest")
        },
        T0,
    );
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].decision, None);
    assert_eq!(shown[0].lines[1], "« Bash : npm run build »");
}

#[test]
fn a_decision_bubble_ignores_the_auto_close() {
    for closing in [BubbleClose::After(Millis(10_000)), BubbleClose::Never] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&close(closing), T0);
        let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", engine);
        engine.action(&Action::BubbleHover { on: true }, shown_at() + Millis(1000));
        engine.action(
            &Action::BubbleHover { on: false },
            shown_at() + Millis(2000),
        );
        let effects = advance(&mut engine, shown_at() + Millis(60_000));
        assert!(
            !hidden(&effects).contains(&shown[0].id),
            "closeMs {closing:?}"
        );
    }
}

#[test]
fn a_decision_bubble_is_not_replaced_by_another_notice() {
    for closing in [BubbleClose::After(Millis(10_000)), BubbleClose::Never] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&close(closing), T0);
        let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", engine);
        engine.hook_event(
            &HookEvent {
                last_message: Some("Done.".to_owned()),
                ..hook(B, "Stop")
            },
            shown_at() + Millis(1000),
        );
        let effects = advance(&mut engine, shown_at() + Millis(30_000));
        assert_eq!(
            bubbles(&effects),
            Vec::<Bubble>::new(),
            "closeMs {closing:?}"
        );
        assert!(!hidden(&effects).contains(&shown[0].id));
    }
}

#[test]
fn a_bubble_undelivered_after_its_time_leaves_the_card_shown_since() {
    let defaults = settings(json!({}));
    let engine = new_engine(json!({}));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), shown_at());
    let at = shown_at() + Millis(2000);
    engine.action(&decide("r1", Verdict::Allow), at);
    let next = at + defaults.decision_result_ms + defaults.gap_ms;
    let seen = bubbles(&advance(&mut engine, next));
    assert_eq!(request_ids(&seen), [None, Some("r2")]);
    let told = engine.undelivered(seen[0].clone(), false, next);
    assert_eq!((told.id, told.mood), (seen[0].id, Mood::Error));
    let after = advance(&mut engine, next + Millis(60_000));
    assert_eq!(hidden(&after), Vec::<u64>::new());
}

#[test]
fn two_waiting_requests_show_one_after_the_other_oldest_first() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    let first = bubbles(&advance(&mut engine, shown_at() + Millis(5000)));
    assert_eq!(request_ids(&first), [Some("r1")]);
    engine.action(&decide("r1", Verdict::Allow), shown_at() + Millis(6000));
    let after = advance(
        &mut engine,
        shown_at() + Millis(6000) + defaults.decision_result_ms + defaults.gap_ms + Millis(1000),
    );
    assert_eq!(replies(&after), [reply("r1", ReplyBody::Allow)]);
    let shown: Vec<String> = bubbles(&after)
        .iter()
        .map(|bubble| match &bubble.decision {
            Some(decision) => decision.request_id.to_string(),
            None => serde_json::to_value(bubble.kind)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned(),
        })
        .collect();
    assert_eq!(shown, ["decided", "r2"]);
}

#[test]
fn a_decision_for_another_request_brings_the_shown_card_back() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    let first = bubbles(&advance(&mut engine, shown_at() + Millis(1000)));
    assert_eq!(request_ids(&first), [Some("r1")]);
    engine.action(&decide("r2", Verdict::Allow), shown_at() + Millis(2000));
    let after = advance(
        &mut engine,
        shown_at() + Millis(2000) + defaults.decision_result_ms + defaults.gap_ms + Millis(1000),
    );
    assert_eq!(replies(&after), [reply("r2", ReplyBody::Allow)]);
    let shown = bubbles(&after);
    assert_eq!(request_ids(&shown), [None, Some("r1")]);
}

#[test]
fn a_decision_for_another_request_does_not_bring_a_plain_bubble_back() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", plan(), "ExitPlanMode"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    let before = advance(&mut engine, shown_at() + Millis(1000));
    let first = bubbles(&before);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].session_id, Some(A.into()));
    assert_eq!(first[0].decision, None);
    assert_eq!(hidden(&before), Vec::<u64>::new());
    assert_eq!(replies(&before), Vec::<Effect>::new());
    engine.action(&decide("r2", Verdict::Allow), shown_at() + Millis(2000));
    let after = advance(
        &mut engine,
        shown_at() + Millis(2000) + defaults.decision_result_ms + defaults.gap_ms + Millis(1000),
    );
    assert_eq!(kinds(&bubbles(&after)), [BubbleKind::Decided]);
    assert_eq!(
        replies(&after),
        [reply("r2", ReplyBody::Allow), reply("r1", ReplyBody::Gone)]
    );
}

#[test]
fn vu_closes_the_decision_bubble_and_shows_the_next_one() {
    let defaults = settings(json!({}));
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0 + Millis(100));
    let first = bubbles(&advance(&mut engine, shown_at() + Millis(1000)));
    engine.action(
        &Action::Seen {
            session_id: A.into(),
        },
        shown_at() + Millis(2000),
    );
    let after = advance(
        &mut engine,
        shown_at() + Millis(2000) + defaults.gap_ms + Millis(1000),
    );
    assert!(hidden(&after).contains(&first[0].id));
    assert_eq!(replies(&after), [reply("r1", ReplyBody::Gone)]);
    let shown = bubbles(&after);
    assert_eq!(request_ids(&shown), [Some("r2")]);
}

#[test]
fn a_request_expires_after_requestwaitms() {
    let defaults = settings(json!({}));
    let (mut engine, shown) = shown_request(A, "r1", command(), "Bash", new_engine(json!({})));
    let effects = advance(&mut engine, T0 + defaults.request_wait_ms + Millis(1));
    assert!(hidden(&effects).contains(&shown[0].id));
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
    engine.action(
        &decide("r1", Verdict::Allow),
        T0 + defaults.request_wait_ms + Millis(1000),
    );
    assert_eq!(replies(&engine.drain_effects()), Vec::<Effect>::new());
}

#[test]
fn a_requestend_for_an_unknown_session_creates_nothing() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&request_end(A, Some("r9")), T0);
    assert_eq!(engine.view(T0).sessions.len(), 0);
}

#[test]
fn a_cut_card_is_marked_in_the_decision() {
    let (_, shown) = shown_request(
        A,
        "r1",
        Request {
            truncated: true,
            ..command()
        },
        "Bash",
        new_engine(json!({})),
    );
    assert!(shown[0].decision.as_ref().unwrap().truncated);
}
