use super::bubbles::waiting;
use super::cards::request_end;
use super::decisions::{answer, ask, decide, reply, request_ids, shown_request};
use super::usage::feed_context;
use super::{
    A, B, T0, advance, bash, bubbles, close, command, discreet, hidden, hook, idle_since, kinds,
    new_engine, permission, plan, question, quiet, record, reminding, replies, shown_at, stop,
};
use crate::reader::label;
use pacha_core::engine::{
    Action, Bubble, BubbleClose, BubbleKind, Command, DecisionCard, Effect, Engine,
    EnvironmentChange, Mood, ReplyBody, Verdict,
};
use pacha_core::reader::{
    HookEvent, Label, Line, Question, RegistryEntry, Request, RequestKind, Tone,
};
use pacha_core::time::Millis;
use serde_json::json;

const LATER: Millis = Millis(T0.0 + 1000);

fn choices(labels: &[&str]) -> Question {
    Question {
        question: "Which?".to_owned(),
        labels: labels.iter().map(|text| label(text)).collect(),
        multi_select: false,
    }
}

fn asked(questions: Vec<Question>) -> Request {
    Request {
        questions,
        ..question()
    }
}

pub(super) fn confirmed(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        waiting_for: Some("permission".to_owned()),
        ..waiting(session_id, pid, at)
    }
}

fn shown_command() -> Engine {
    shown_request(A, "r1", command(), "Bash", new_engine(json!({}))).0
}

#[test]
fn only_the_first_verdict_of_a_card_is_sent() {
    for first in [Verdict::Allow, Verdict::Deny] {
        for second in [Verdict::Allow, Verdict::Deny] {
            let mut engine = shown_command();
            engine.action(&decide("r1", first), LATER);
            let body = match first {
                Verdict::Allow => ReplyBody::Allow,
                Verdict::Deny => ReplyBody::Deny,
            };
            assert_eq!(
                replies(&engine.drain_effects()),
                [reply("r1", body)],
                "{first:?}"
            );
            engine.action(&decide("r1", second), LATER);
            assert_eq!(engine.drain_effects(), [], "{first:?}, then {second:?}");
        }
    }
}

fn decided(line: &str, mood: Mood) -> Effect {
    Effect::Bubble(Bubble {
        id: 2,
        kind: BubbleKind::Decided,
        session_id: Some(A.into()),
        stage: 0,
        lines: vec![line.to_owned()],
        mood,
        sticky: false,
        actions: false,
        hide_at: Some(LATER + Millis(1200)),
        choices: None,
        decision: None,
    })
}

fn after_answering(request: Request, label: &str) -> (Vec<Effect>, bool) {
    let (mut engine, _) = shown_request(A, "r1", request, "AskUserQuestion", new_engine(json!({})));
    engine.action(&answer("r1", label), LATER);
    (engine.drain_effects(), engine.bubble_shown())
}

fn answer_closes_under(setting: BubbleClose) -> Vec<Option<Millis>> {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(setting), T0);
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.action(&decide("r1", Verdict::Allow), LATER);
    let shown = bubbles(&engine.drain_effects());
    shown.iter().map(|bubble| bubble.hide_at).collect()
}

fn shown_while_discreet(request: Request, tool: &str) -> Engine {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    shown_request(A, "r1", request, tool, engine).0
}

#[expect(
    clippy::indexing_slicing,
    reason = "the overrides are an object, which takes a new key"
)]
fn context_shown_behind_a_closed_card(request_wait: u32) -> Engine {
    let mut overrides = reminding(&[500_000], &[], &[]);
    overrides["requestWaitMs"] = json!(request_wait);
    let mut engine = new_engine(overrides);
    engine.set_environment(&close(BubbleClose::Never), T0);
    engine.hook_event(&hook(A, "UserPromptSubmit"), T0 - Millis(4000));
    feed_context(&mut engine, A, 40.0, T0 - Millis(3000));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.action(&Action::BubbleClosed { id: 1 }, LATER);
    feed_context(&mut engine, A, 72.0, LATER);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(5000)));
    assert_eq!(kinds(&shown), [BubbleKind::Context]);
    engine
}

#[test]
fn a_request_asked_twice_under_one_id_is_kept_and_waits_from_the_second_time() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0 + Millis(100));
    let effects = advance(&mut engine, T0 + Millis(800));
    assert_eq!(replies(&effects), []);
    let expiry = T0 + Millis(590_100);
    assert_eq!(bubbles(&effects)[0].hide_at, Some(expiry));
    assert_eq!(advance(&mut engine, expiry - Millis(1)), []);
    let gone = reply("r1", ReplyBody::Gone);
    assert_eq!(
        advance(&mut engine, expiry),
        [Effect::HideBubble { id: 1 }, gone]
    );
}

#[test]
fn a_request_without_its_details_shows_a_card_of_the_other_kind() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(
        &HookEvent {
            request_id: Some("r1".into()),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].lines, ["Je peux utiliser  ?"]);
    assert_eq!(
        shown[0].decision,
        Some(DecisionCard {
            request_id: "r1".into(),
            kind: RequestKind::Other,
            tool: String::new(),
            name: "test".to_owned(),
            folder: Some("/home/x/Dev/test".to_owned()),
            lines: Vec::new(),
            choices: None,
            masked: false,
            truncated: true,
            text_at: None,
        })
    );
}

#[test]
fn a_request_too_broken_to_read_keeps_its_kind_and_says_so() {
    let unread = |tool: &str| {
        let event = HookEvent {
            request: None,
            ..ask(A, "r1", command(), tool)
        };
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        let shown = bubbles(&advance(&mut engine, shown_at()));
        assert_eq!(shown.len(), 1, "{tool}");
        let card = shown[0].decision.clone();
        card.map(|card| (card.kind, card.truncated))
    };
    assert_eq!(unread("AskUserQuestion"), None);
    assert_eq!(unread("ExitPlanMode"), None);
    assert_eq!(unread("Bash"), Some((RequestKind::Other, true)));
}

#[test]
fn a_bubble_without_a_card_writes_out_what_is_hidden() {
    let said = |engine: &mut Engine| {
        let lines = bubbles(&advance(engine, shown_at()))[0].lines.join("\n");
        for hidden in ['\u{61c}', '\u{feff}', '\u{202e}'] {
            assert!(!lines.contains(hidden), "{lines:?}");
        }
        lines
    };
    let mut engine = new_engine(json!({}));
    let event = HookEvent {
        title: Some("shop\u{202e}".to_owned()),
        ..bash(A, ": '\u{61c}\u{feff}'; sh x # txt.eton tac")
    };
    engine.hook_event(&event, T0);
    let lines = said(&mut engine);
    assert!(lines.contains("shop‹U+202E›"), "{lines}");
    assert!(lines.contains(": '‹U+061C›‹U+FEFF›'; sh x"), "{lines}");
    let mut engine = new_engine(json!({}));
    let long = "x".repeat(81);
    engine.hook_event(&bash(A, &format!("{long}\u{feff}yyyyy")), T0);
    let lines = said(&mut engine);
    assert!(lines.contains(&format!("Bash : {long}‹… »")), "{lines}");
    let mut engine = new_engine(json!({}));
    engine.command(Command::HookupFailed, &[("reason", "bad\u{202e}path")], T0);
    let lines = said(&mut engine);
    assert!(lines.contains("bad‹U+202E›path"), "{lines}");
}

#[test]
fn the_name_and_the_tool_of_a_card_are_written_out() {
    let request = Request {
        kind: RequestKind::Other,
        ..command()
    };
    let event = HookEvent {
        title: Some("shop\u{202e}".to_owned()),
        ..ask(A, "r1", request, "mcp__\u{202e}x\u{feff}y")
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&event, T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    let card = shown[0].decision.as_ref().unwrap();
    assert_eq!(card.name, "shop‹U+202E›");
    assert_eq!(card.tool, "mcp__‹U+202E›x‹U+FEFF›y");
    assert_eq!(
        shown[0].lines,
        ["Je peux utiliser mcp__‹U+202E›x‹U+FEFF›y ?"]
    );
}

#[test]
fn the_tool_and_the_folder_of_a_card_are_shown_exactly() {
    let request = Request {
        kind: RequestKind::Other,
        ..command()
    };
    let event = HookEvent {
        cwd: Some("/home/x/5\u{a0}km: x".to_owned()),
        ..ask(A, "r1", request, "mcp__x\u{a0}: y")
    };
    let mut engine = new_engine(json!({}));
    engine.hook_event(&event, T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    let card = shown[0].decision.as_ref().unwrap();
    assert_eq!(card.tool, "mcp__x‹U+00A0›: y");
    assert_eq!(card.name, "5‹U+00A0›km: x");
    assert_eq!(
        card.folder.as_deref(),
        Some("/home/x/5‹U+00A0›km‹U+003A› x")
    );
    assert_eq!(engine.view(shown_at()).sessions[0].folder, "5‹U+00A0›km: x");
}

#[test]
fn a_new_request_hides_any_bubble_of_its_session_at_once() {
    let mut engine = new_engine(json!({"forgottenMs": 60_000}));
    engine.registry_record(&idle_since(A, 101, T0), T0);
    advance(&mut engine, T0 + Millis(61_000));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0 + Millis(62_000));
    assert_eq!(hidden(&engine.drain_effects()), [1]);
}

#[test]
fn a_request_does_not_pass_a_permission_asked_just_before_it() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].session_id, Some(A.into()));
}

#[test]
fn a_request_end_with_no_request_held_leaves_the_bubble_of_the_session() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&waiting(A, 101, T0), T0);
    advance(&mut engine, shown_at());
    engine.hook_event(&request_end(A, Some("r1")), LATER);
    assert_eq!(engine.drain_effects(), []);
    assert!(engine.bubble_shown());
}

#[test]
fn allowing_replies_first_then_says_so_with_a_happy_face() {
    let mut engine = shown_command();
    engine.action(&decide("r1", Verdict::Allow), LATER);
    assert_eq!(
        engine.drain_effects(),
        [
            reply("r1", ReplyBody::Allow),
            decided("Validé · Claude continue", Mood::Happy)
        ]
    );
}

#[test]
fn denying_replies_first_then_says_so_with_a_calm_face() {
    let mut engine = shown_command();
    engine.action(&decide("r1", Verdict::Deny), LATER);
    assert_eq!(
        engine.drain_effects(),
        [
            reply("r1", ReplyBody::Deny),
            decided("Refusé · Claude attend tes instructions", Mood::Calm)
        ]
    );
}

#[test]
fn the_label_sent_is_the_one_clicked_and_not_the_first() {
    let body = ReplyBody::Answer {
        label: "Non".to_owned(),
    };
    assert_eq!(
        after_answering(question(), "Non").0,
        [
            reply("r1", body),
            decided("« Non » envoyé à Claude", Mood::Happy)
        ]
    );
}

#[test]
fn a_label_of_a_later_question_is_refused() {
    let request = asked(vec![
        choices(&["Oui", "Non"]),
        choices(&["Plus tard", "Jamais"]),
    ]);
    assert_eq!(after_answering(request, "Plus tard"), (vec![], true));
}

#[test]
fn a_label_in_another_case_is_refused() {
    assert_eq!(after_answering(question(), "oui"), (vec![], true));
}

#[test]
fn the_beginning_of_a_label_is_refused() {
    assert_eq!(after_answering(question(), "Ou"), (vec![], true));
}

#[test]
fn a_label_is_refused_on_a_plan_even_when_the_plan_lists_it() {
    let request = Request {
        questions: question().questions,
        ..plan()
    };
    assert_eq!(after_answering(request, "Oui"), (vec![], true));
}

#[test]
fn a_question_request_with_no_question_shows_no_card() {
    let engine = new_engine(json!({}));
    let (_, shown) = shown_request(A, "r1", asked(Vec::new()), "AskUserQuestion", engine);
    assert_eq!(shown[0].decision, None);
    assert_eq!(shown[0].hide_at, Some(T0 + Millis(11_300)));
}

#[test]
fn a_question_with_three_labels_offers_the_three() {
    let request = asked(vec![choices(&["a", "b", "c"])]);
    let engine = new_engine(json!({}));
    let (_, shown) = shown_request(A, "r1", request, "AskUserQuestion", engine);
    let card = shown[0].decision.clone().unwrap();
    assert_eq!(card.choices.unwrap(), ["a", "b", "c"].map(label));
}

#[test]
fn the_label_sent_is_the_one_claude_gave() {
    let labels = vec![
        Label {
            shown: "Oui".to_owned(),
            sent: " Oui\n".to_owned(),
        },
        label("Non"),
    ];
    let request = asked(vec![Question {
        labels,
        ..choices(&[])
    }]);
    let body = ReplyBody::Answer {
        label: " Oui\n".to_owned(),
    };
    assert_eq!(
        after_answering(request.clone(), " Oui\n").0,
        [
            reply("r1", body),
            decided("« Oui » envoyé à Claude", Mood::Happy)
        ]
    );
    assert_eq!(after_answering(request, "Oui"), (vec![], true));
}

#[test]
fn a_long_question_is_shortened_in_the_bubble() {
    let request = asked(vec![Question {
        question: "x".repeat(300),
        ..choices(&["Oui", "Non"])
    }]);
    let engine = new_engine(json!({}));
    let (_, shown) = shown_request(A, "r1", request, "AskUserQuestion", engine);
    assert_eq!(shown[0].lines[0], format!("{}…", "x".repeat(239)));
}

#[test]
fn labels_too_wide_for_buttons_leave_a_card_without_choices() {
    let request = asked(vec![choices(&[
        "SQLite, the one without a server (Recommended)",
        "PostgreSQL",
    ])]);
    let engine = new_engine(json!({}));
    let (_, shown) = shown_request(A, "r1", request, "AskUserQuestion", engine);
    assert_eq!(shown[0].decision.as_ref().unwrap().choices, None);
}

#[test]
fn a_question_card_keeps_its_kind_and_tool_and_its_lines() {
    let lines = vec![Line {
        text: "why".to_owned(),
        tone: Tone::Plain,
    }];
    let request = Request {
        lines: lines.clone(),
        truncated: true,
        ..question()
    };
    let engine = new_engine(json!({}));
    let (_, shown) = shown_request(A, "r1", request, "AskUserQuestion", engine);
    assert_eq!(
        shown[0].decision,
        Some(DecisionCard {
            request_id: "r1".into(),
            kind: RequestKind::Question,
            tool: "AskUserQuestion".to_owned(),
            name: "test".to_owned(),
            folder: None,
            lines,
            choices: Some(vec![label("Oui"), label("Non")]),
            masked: false,
            truncated: true,
            text_at: None,
        })
    );
}

#[test]
fn the_answer_closes_by_itself_although_bubbles_never_close() {
    let closes = answer_closes_under(BubbleClose::Never);
    assert_eq!(closes, [Some(LATER + Millis(1200))]);
}

#[test]
fn the_answer_keeps_its_own_time_under_a_set_duration() {
    let closes = answer_closes_under(BubbleClose::After(Millis(10_000)));
    assert_eq!(closes, [Some(LATER + Millis(1200))]);
}

#[test]
fn the_reminder_of_an_answered_request_cuts_no_later_bubble() {
    let engine = new_engine(reminding(&[5000], &[], &[]));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.action(&decide("r1", Verdict::Allow), LATER);
    engine.hook_event(&stop(B, "Done."), LATER);
    let effects = advance(&mut engine, T0 + Millis(6000));
    assert_eq!(hidden(&effects), [2]);
    assert_eq!(bubbles(&effects)[1].kind, BubbleKind::Done);
    assert!(engine.bubble_shown());
}

#[test]
fn a_request_turning_uncertain_behind_another_card_is_handed_back_at_once() {
    let mut engine = new_engine(json!({"staleMs": 30_000}));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), T0);
    engine.registry_record(&confirmed(A, 101, T0 + Millis(10)), T0 + Millis(10));
    let before = advance(&mut engine, T0 + Millis(29_999));
    assert_eq!(replies(&before), []);
    engine.tick(T0 + Millis(30_000));
    assert_eq!(engine.drain_effects(), [reply("r2", ReplyBody::Gone)]);
}

#[test]
fn a_card_shown_again_goes_behind_a_request_asked_at_that_very_instant() {
    let engine = new_engine(reminding(&[500_000], &[], &[]));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.hook_event(&ask(B, "r2", command(), "Bash"), LATER);
    engine.set_environment(&discreet(true), LATER);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(2200)));
    assert_eq!(request_ids(&shown), [Some("r2")]);
}

#[test]
fn a_card_shown_again_waits_only_for_the_gap() {
    let mut engine = shown_command();
    engine.set_environment(&discreet(true), LATER);
    assert_eq!(hidden(&engine.drain_effects()), [1]);
    assert_eq!(engine.next_deadline(), Some(LATER + Millis(1200)));
}

#[test]
fn a_request_handed_back_by_quiet_mode_does_not_come_back_with_discreet_mode() {
    let mut engine = shown_command();
    let both = EnvironmentChange {
        quiet: Some(true),
        discreet: Some(true),
        ..EnvironmentChange::default()
    };
    engine.set_environment(&both, LATER);
    let gone = reply("r1", ReplyBody::Gone);
    assert_eq!(engine.drain_effects(), [gone, Effect::HideBubble { id: 1 }]);
    engine.set_environment(&quiet(false), LATER + Millis(1000));
    assert_eq!(advance(&mut engine, T0 + Millis(30_000)), []);
}

#[test]
fn a_request_handed_back_in_quiet_mode_gets_no_card_afterwards() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&quiet(true), T0);
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    assert_eq!(engine.drain_effects(), [reply("r1", ReplyBody::Gone)]);
    engine.set_environment(&quiet(false), LATER);
    let effects = advance(&mut engine, T0 + Millis(2000));
    assert_eq!(replies(&effects), []);
    assert_eq!(request_ids(&bubbles(&effects)), [None]);
    engine.action(&decide("r1", Verdict::Allow), T0 + Millis(3000));
    assert_eq!(engine.drain_effects(), []);
}

#[test]
fn quiet_mode_takes_the_card_away_with_its_request() {
    let mut engine = shown_command();
    engine.set_environment(&quiet(true), LATER);
    let gone = reply("r1", ReplyBody::Gone);
    assert_eq!(engine.drain_effects(), [gone, Effect::HideBubble { id: 1 }]);
}

#[test]
fn a_question_card_becomes_a_plain_bubble_in_discreet_mode_then_is_handed_back() {
    let engine = new_engine(json!({}));
    let (mut engine, _) = shown_request(A, "r1", question(), "AskUserQuestion", engine);
    engine.set_environment(&discreet(true), LATER);
    assert_eq!(engine.drain_effects(), [Effect::HideBubble { id: 1 }]);
    let effects = advance(&mut engine, T0 + Millis(2200));
    let shown = bubbles(&effects);
    assert_eq!(replies(&effects), []);
    assert_eq!(request_ids(&shown), [None]);
    let closes = T0 + Millis(11_405);
    assert_eq!(shown[0].hide_at, Some(closes));
    assert_eq!(advance(&mut engine, closes - Millis(1)), []);
    let gone = reply("r1", ReplyBody::Gone);
    assert_eq!(
        advance(&mut engine, closes),
        [Effect::HideBubble { id: 2 }, gone]
    );
}

#[test]
fn discreet_mode_hides_the_bubble_of_a_plan_and_hands_it_back() {
    let engine = new_engine(json!({}));
    let (mut engine, _) = shown_request(A, "r1", plan(), "ExitPlanMode", engine);
    engine.set_environment(&discreet(true), LATER);
    let gone = reply("r1", ReplyBody::Gone);
    assert_eq!(engine.drain_effects(), [Effect::HideBubble { id: 1 }, gone]);
    assert_eq!(advance(&mut engine, T0 + Millis(60_000)), []);
}

#[test]
fn another_setting_leaves_the_card_in_place() {
    let mut engine = shown_command();
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), LATER);
    assert_eq!(engine.drain_effects(), []);
    assert!(engine.bubble_shown());
}

#[test]
fn turning_discreet_off_leaves_a_bubble_that_carries_no_card() {
    let mut engine = shown_while_discreet(plan(), "ExitPlanMode");
    engine.set_environment(&discreet(false), LATER);
    assert_eq!(engine.drain_effects(), []);
    assert!(engine.bubble_shown());
}

#[test]
fn asking_for_discreet_mode_again_leaves_the_card_in_place() {
    let mut engine = shown_while_discreet(command(), "Bash");
    engine.set_environment(&discreet(true), LATER);
    assert_eq!(engine.drain_effects(), []);
    assert!(engine.bubble_shown());
}

#[test]
fn a_request_that_ends_hides_any_bubble_of_its_session() {
    let mut engine = context_shown_behind_a_closed_card(590_000);
    engine.hook_event(&request_end(A, Some("r1")), T0 + Millis(6000));
    assert_eq!(engine.drain_effects(), [Effect::HideBubble { id: 2 }]);
}

#[test]
fn a_request_that_expires_hides_any_bubble_of_its_session() {
    let mut engine = context_shown_behind_a_closed_card(30_000);
    engine.tick(T0 + Millis(30_000));
    assert_eq!(hidden(&engine.drain_effects()), [2]);
}

#[test]
fn a_card_closed_by_hand_comes_back_at_its_reminder_more_insistent() {
    let mut engine = new_engine(reminding(&[5000], &[], &[]));
    engine.registry_record(&confirmed(A, 101, T0), T0);
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    advance(&mut engine, shown_at());
    engine.action(&Action::BubbleClosed { id: 1 }, LATER);
    let effects = advance(&mut engine, T0 + Millis(5700));
    let shown = bubbles(&effects);
    assert_eq!(replies(&effects), []);
    assert_eq!(request_ids(&shown), [Some("r1")]);
    assert_eq!(shown[0].stage, 1);
    assert_eq!(shown[0].mood, Mood::Insisting);
    assert!(!shown[0].sticky);
    assert!(shown[0].actions);
    assert_eq!(shown[0].hide_at, Some(T0 + Millis(590_000)));
}

#[test]
fn a_card_closed_by_hand_with_no_reminder_to_say_is_handed_back() {
    let engine = new_engine(reminding(&[120_000], &[], &[]));
    let (mut engine, _) = shown_request(A, "r1", command(), "Bash", engine);
    engine.action(&Action::BubbleClosed { id: 1 }, LATER);
    assert_eq!(engine.drain_effects(), []);
    let due = T0 + Millis(120_700);
    assert_eq!(advance(&mut engine, due - Millis(1)), []);
    engine.tick(due);
    assert_eq!(engine.drain_effects(), [reply("r1", ReplyBody::Gone)]);
}

#[test]
fn a_card_reminded_comes_back_at_its_first_stage() {
    let mut engine = new_engine(reminding(&[3000], &[], &[]));
    engine.registry_record(&record(A, 101), T0 - Millis(1000));
    engine.hook_event(&ask(A, "r1", command(), "Bash"), T0);
    engine.registry_record(&confirmed(A, 101, T0), T0);
    advance(&mut engine, shown_at());
    engine.action(&Action::BubbleClosed { id: 1 }, LATER);
    let reminded = bubbles(&advance(&mut engine, T0 + Millis(5000)));
    assert_eq!(request_ids(&reminded), [Some("r1")]);
    assert_eq!(reminded[0].stage, 1);
    assert_eq!(reminded[0].mood, Mood::Insisting);
    engine.set_environment(&discreet(true), T0 + Millis(5000));
    let again = bubbles(&advance(&mut engine, T0 + Millis(6200)));
    assert_eq!(request_ids(&again), [Some("r1")]);
    assert_eq!(again[0].stage, 0);
    assert_eq!(again[0].mood, Mood::Waiting);
    assert_eq!(engine.next_deadline(), Some(T0 + Millis(9200)));
}

#[test]
fn a_bubble_that_closes_leaves_its_gap_before_a_permission() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&close(BubbleClose::After(Millis(5000))), T0);
    engine.hook_event(&stop(A, "Done."), T0);
    advance(&mut engine, T0 + Millis(5000));
    engine.hook_event(&bash(B, "npm test"), T0 + Millis(5000));
    let effects = advance(&mut engine, T0 + Millis(6899));
    assert_eq!(hidden(&effects), [1]);
    assert_eq!(bubbles(&effects), []);
    let shown = bubbles(&advance(&mut engine, T0 + Millis(6900)));
    assert_eq!(shown[0].session_id, Some(B.into()));
}
