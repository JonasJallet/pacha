use super::window::{drop_event, replies};
use super::{
    A, B, BOOT, Boot, PATHS, act, advance, boot, boot_with, bubbles, count, deliver, hook, kinds,
    last_board, outputs, process, record, running, session_of,
};
use pacha_core::brain::{Action, Brain, Output};
use pacha_core::engine::{Badge, BadgeTone, Bubble, BubbleKind, Mood, Verdict};
use pacha_core::host::ChangeKind;
use pacha_core::memory::{Memory, Operation, T0};
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use serde_json::{Value, json};

const LOST: &str = "Ta réponse n'est pas arrivée à Claude. Regarde dans le terminal.";
const DONE: &str = "Validé · Claude continue";

type Move = fn(&mut Brain<Memory>);
type Face = Option<(Option<Badge>, Mood)>;

fn request(session: &str, id: &str) -> String {
    let fields = json!({
        "tool_name": "Bash", "tool_input": {"command": "git push"}, "pacha_request": id
    });
    hook(session, "PermissionRequest", fields)
}

#[expect(
    clippy::expect_used,
    reason = "a cat that says nothing is a broken test"
)]
fn last_bubble(brain: &mut Brain<Memory>) -> Bubble {
    let seen = outputs(brain);
    bubbles(&seen).last().copied().expect("a bubble").clone()
}

fn asked(brain: &mut Brain<Memory>, id: &str) -> Bubble {
    drop_event(brain, "1.json", &request(A, id));
    advance(brain, 2000);
    last_bubble(brain)
}

fn gone(brain: &mut Brain<Memory>, pid: u64) {
    brain
        .host_mut()
        .set_process(pid, Some(process(ProcState::Missing)));
}

fn decide(id: &str, value: Verdict) -> Action {
    Action::Decide {
        request_id: id.into(),
        value,
    }
}

fn allow(id: &str) -> Action {
    decide(id, Verdict::Allow)
}

fn written(id: &str, body: &str) -> (String, String) {
    (
        format!("{}/requests/{id}.json", PATHS.runtime),
        body.to_owned(),
    )
}

#[test]
fn a_request_whose_hook_is_gone_gets_no_card() {
    let mut brain = boot(|_| {});
    gone(&mut brain, 41);
    let shown = asked(&mut brain, "r41-9f3c5a7e1b2d4c60");
    assert_eq!(shown.decision, None);
    assert_eq!(shown.kind, BubbleKind::Permission);
    assert_eq!(replies(&brain), [], "nobody is there to be told");
}

#[test]
fn a_request_read_after_its_hook_has_left_gets_no_card() {
    let mut brain = boot(|world| {
        world.set_process(41, Some(process(ProcState::Missing)));
        let left = format!("{}/1.json", PATHS.events);
        world.put_at(&left, &request(A, "r41-1"), T0 - Millis(20_000));
    });
    advance(&mut brain, 2000);
    let shown = last_bubble(&mut brain);
    assert_eq!(shown.kind, BubbleKind::Permission);
    assert_eq!(shown.decision, None, "left before the start");

    let mut brain = boot(|_| {});
    let head = format!(
        r#"{{"pacha_request":"r41-1","session_id":"{A}","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{{"#
    );
    drop_event(&mut brain, "1.json", &head);
    let file = format!("{}/1.json", PATHS.events);
    assert!(brain.host().has(&file), "it waits to be read again");
    gone(&mut brain, 41);
    advance(&mut brain, 2000);
    let shown = last_bubble(&mut brain);
    assert_eq!(shown.kind, BubbleKind::Permission);
    assert_eq!(shown.decision, None, "left between the two reads");
}

#[test]
fn the_end_of_a_request_is_heard_from_a_hook_that_has_left() {
    let mut brain = boot(|_| {});
    let shown = asked(&mut brain, "r41-1");
    assert!(shown.decision.is_some());
    gone(&mut brain, 41);
    let end = hook(A, "RequestEnd", json!({"pacha_request": "r41-1"}));
    brain.host_mut().drop_file(&PATHS.events, "2.json", &end);
    deliver(&mut brain);
    assert_eq!(
        count(&outputs(&mut brain), &Output::HideBubble(shown.id)),
        1
    );
}

#[test]
fn an_answer_that_nobody_waits_for_is_not_called_done() {
    for value in [Verdict::Allow, Verdict::Deny] {
        let mut brain = boot(|_| {});
        asked(&mut brain, "r41-1");
        gone(&mut brain, 41);
        let now = brain.host().time();
        act(&mut brain, decide("r41-1", value));
        let told = last_bubble(&mut brain);
        assert_eq!(told.lines, [LOST], "{value:?}");
        assert_eq!(told.mood, Mood::Error);
        assert_eq!(told.hide_at, Some(now + Millis(10_000)));
        assert!(!brain.host().has("/run/pacha/requests/r41-1.json"));
        assert_eq!(running(&brain).1, 0, "a hook may leave: {value:?}");
        advance(&mut brain, 9_999);
        let hidden = Output::HideBubble(told.id);
        assert_eq!(count(&outputs(&mut brain), &hidden), 0, "{value:?}");
        advance(&mut brain, 1);
        assert_eq!(count(&outputs(&mut brain), &hidden), 1, "{value:?}");
    }
}

#[test]
fn a_choice_that_nobody_waits_for_is_not_called_sent() {
    let mut brain = boot(|_| {});
    let fields = json!({"tool_name": "AskUserQuestion", "pacha_request": "r41-1", "tool_input": {"questions": [
        {"question": "Je crée salut.txt ?", "header": "Fichier",
         "options": [{"label": "Oui"}, {"label": "Non"}], "multiSelect": false},
    ]}});
    drop_event(&mut brain, "1.json", &hook(A, "PermissionRequest", fields));
    advance(&mut brain, 2000);
    assert!(last_bubble(&mut brain).decision.is_some());
    gone(&mut brain, 41);
    let label = "Oui".to_owned();
    let request_id = "r41-1".into();
    act(&mut brain, Action::Answer { request_id, label });
    let told = last_bubble(&mut brain);
    assert_eq!(
        (told.lines, told.mood),
        (vec![LOST.to_owned()], Mood::Error)
    );
    assert_eq!(replies(&brain), []);
}

#[test]
fn an_answer_that_could_not_be_written_is_not_called_done() {
    let mut brain = boot(|_| {});
    asked(&mut brain, "r41-1");
    brain
        .host_mut()
        .fail(Operation::Reply, "/run/pacha/requests/");
    let now = brain.host().time();
    act(&mut brain, allow("r41-1"));
    let told = last_bubble(&mut brain);
    assert_eq!(told.lines, [LOST]);
    assert_eq!(told.mood, Mood::Error);
    assert_eq!(told.hide_at, Some(now + Millis(10_000)));
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 1);
    assert_eq!(
        last_error.as_deref(),
        Some("simulated failure: reply /run/pacha/requests/r41-1.json")
    );
    brain.host_mut().heal();
    assert!(asked(&mut brain, "r42-1").decision.is_some());
    act(&mut brain, allow("r42-1"));
    assert_eq!(last_bubble(&mut brain).lines, [DONE]);
    assert_eq!(
        replies(&brain),
        [written("r42-1", r#"{"decision":"allow"}"#)]
    );
    assert_eq!(running(&brain).1, 1);
}

#[test]
fn a_request_of_another_form_counts_as_awaited() {
    for id in [
        "req-1",
        "r-1",
        "rx-1",
        "r41",
        "r41-",
        "r+41-1",
        "r41-letter",
    ] {
        let mut brain = boot(|_| {});
        for pid in [0, 1, 41] {
            gone(&mut brain, pid);
        }
        assert!(asked(&mut brain, id).decision.is_some(), "{id}");
        act(&mut brain, allow(id));
        assert_eq!(last_bubble(&mut brain).lines, [DONE], "{id}");
        assert_eq!(
            replies(&brain),
            [written(id, r#"{"decision":"allow"}"#)],
            "{id}"
        );
    }
}

#[test]
fn a_hook_that_may_be_alive_counts_as_awaited() {
    let states: [(&str, Option<ProcStat>); 3] = [
        ("running", Some(process(ProcState::Running))),
        ("stopped", Some(process(ProcState::Stopped))),
        ("unknown", None),
    ];
    let check = |name: &str, prepare: &dyn Fn(&mut Memory)| {
        let mut brain = boot(|world| prepare(world));
        assert!(asked(&mut brain, "r41-1").decision.is_some(), "{name}");
        act(&mut brain, allow("r41-1"));
        assert_eq!(last_bubble(&mut brain).lines, [DONE], "{name}");
        assert_eq!(
            replies(&brain),
            [written("r41-1", r#"{"decision":"allow"}"#)],
            "{name}"
        );
        assert_eq!(running(&brain).1, 0, "{name}");
    };
    for (name, info) in states {
        check(name, &|world| world.set_process(41, info.clone()));
    }
    check("an error", &|world| {
        world.fail(Operation::ProcessInfo, "41");
    });
}

#[expect(
    clippy::expect_used,
    reason = "a request without its card is a broken test"
)]
fn two_cards(settings: &Value) -> Brain<Memory> {
    let mut brain = boot(|world| world.put(&PATHS.user_settings, &settings.to_string()));
    drop_event(&mut brain, "1.json", &request(A, "r41-1"));
    drop_event(&mut brain, "2.json", &request(B, "r42-1"));
    advance(&mut brain, 2000);
    let card = last_bubble(&mut brain).decision.expect("a card");
    assert_eq!(card.request_id, "r41-1");
    brain
}

#[test]
fn a_lost_answer_says_nothing_of_the_other_one() {
    for (dead, lines) in [(41, [LOST, DONE]), (42, [DONE, LOST])] {
        let mut brain = two_cards(&json!({}));
        gone(&mut brain, dead);
        act(&mut brain, allow("r41-1"));
        act(&mut brain, allow("r42-1"));
        let seen = outputs(&mut brain);
        let said: Vec<&str> = bubbles(&seen)
            .iter()
            .flat_map(|bubble| bubble.lines.iter().map(String::as_str))
            .collect();
        assert_eq!(said, lines, "{dead}");
        let unseen = |id| session_of(&seen, id).is_some_and(|line| !line.seen);
        assert_eq!([unseen(A), unseen(B)], [dead == 41, dead == 42], "{dead}");
    }
}

#[test]
fn a_lost_answer_keeps_its_ten_seconds_before_the_next_card() {
    let mut brain = two_cards(&json!({}));
    gone(&mut brain, 41);
    act(&mut brain, allow("r41-1"));
    let told = last_bubble(&mut brain);
    assert_eq!(told.lines, [LOST]);
    advance(&mut brain, 5000);
    drop_event(&mut brain, "3.json", &hook(B, "SessionStart", json!({})));
    advance(&mut brain, 4999);
    assert_eq!(
        count(&outputs(&mut brain), &Output::HideBubble(told.id)),
        0,
        "a card waits behind"
    );
    advance(&mut brain, 2000);
    let card = last_bubble(&mut brain).decision.expect("the next card");
    assert_eq!(card.request_id, "r42-1");
}

#[test]
fn a_lost_answer_is_read_even_when_answers_take_no_time() {
    for (left, line, time) in [(true, LOST, 10_000), (false, DONE, 1)] {
        let mut brain = two_cards(&json!({"decisionResultMs": 0, "gapMs": 0}));
        if left {
            gone(&mut brain, 41);
        }
        act(&mut brain, allow("r41-1"));
        let seen = outputs(&mut brain);
        assert_eq!(kinds(&seen), ["decided"], "{line}");
        let told = bubbles(&seen)[0];
        assert_eq!(told.lines, [line]);
        let hidden = Output::HideBubble(told.id);
        assert_eq!(count(&seen, &hidden), 0, "{line}");
        advance(&mut brain, time - 1);
        assert_eq!(count(&outputs(&mut brain), &hidden), 0, "{line}");
        advance(&mut brain, 1);
        let seen = outputs(&mut brain);
        assert_eq!(count(&seen, &hidden), 1, "{line}");
        let next = bubbles(&seen)[0];
        let card = next.decision.as_ref().expect("the next card");
        assert_eq!(card.request_id, "r42-1", "{line}");
        advance(&mut brain, 60_000);
        let hidden = Output::HideBubble(next.id);
        assert_eq!(count(&outputs(&mut brain), &hidden), 0, "{line}");
    }
}

fn face(seen: &[Output]) -> Face {
    last_board(seen).map(|board| (board.view.badge, board.view.mood))
}

const CALM: Face = Some((None, Mood::Calm));
const CALLING: Face = Some((
    Some(Badge {
        count: 1,
        tone: BadgeTone::Urgent,
    }),
    Mood::Waiting,
));

#[test]
fn the_cat_still_calls_after_a_lost_answer() {
    for (left, after) in [(true, CALLING), (false, CALM)] {
        let mut brain = boot(|_| {});
        asked(&mut brain, "r41-1");
        if left {
            gone(&mut brain, 41);
        }
        act(&mut brain, allow("r41-1"));
        assert_eq!(face(&outputs(&mut brain)), after, "{left}");
        advance(&mut brain, 60_000);
        let seen = outputs(&mut brain);
        assert_eq!(face(&seen), after, "a minute later: {left}");
        assert_eq!(kinds(&seen), Vec::<&str>::new(), "{left}");
    }
}

fn busy_again(brain: &mut Brain<Memory>) {
    let after_the_request = json!({"status": "busy", "statusUpdatedAt": T0.0 + 4000});
    let written = record(A, 101, after_the_request);
    let world = brain.host_mut();
    world.put(&format!("{}/101.json", PATHS.registry), &written);
    world.emit(&PATHS.registry, "101.json", ChangeKind::Written);
    deliver(brain);
}

#[test]
fn a_lost_answer_brings_nothing_back_once_the_user_or_the_session_has_moved_on() {
    let moves: [(&str, Move, _); 5] = [
        (
            "ended",
            |brain| drop_event(brain, "2.json", &hook(A, "SessionEnd", json!({}))),
            CALM,
        ),
        (
            "a new prompt",
            |brain| drop_event(brain, "2.json", &hook(A, "UserPromptSubmit", json!({}))),
            CALM,
        ),
        ("answered in the terminal", busy_again, CALM),
        (
            "seen",
            |brain| {
                let session_id = A.into();
                act(brain, Action::Seen { session_id });
            },
            CALM,
        ),
        (
            "quiet",
            |brain| act(brain, Action::Quiet { value: true }),
            CALLING,
        ),
    ];
    for (name, moved, after) in moves {
        let mut brain = boot(|_| {});
        asked(&mut brain, "r41-1");
        gone(&mut brain, 41);
        act(&mut brain, allow("r41-1"));
        advance(&mut brain, 3000);
        outputs(&mut brain);
        moved(&mut brain);
        advance(&mut brain, 60_000);
        let seen = outputs(&mut brain);
        assert_eq!(face(&seen), after, "{name}");
        assert_eq!(kinds(&seen), Vec::<&str>::new(), "{name}");
    }
}

#[test]
fn a_request_handed_back_takes_no_bubble_of_another_one() {
    let mut brain = boot(|world| {
        world.put(&PATHS.user_settings, r#"{"settleMs":0,"gapMs":0}"#);
    });
    assert!(asked(&mut brain, "r41-1").decision.is_some());
    gone(&mut brain, 41);
    advance(&mut brain, 6000);
    drop_event(&mut brain, "2.json", &request(A, "r42-1"));
    let shown = last_bubble(&mut brain);
    let card = shown.decision.expect("a card");
    assert_eq!(card.request_id, "r42-1");
    assert_eq!(shown.lines, ["Je peux lancer ça ?"]);
    assert_eq!(
        replies(&brain),
        [written("r41-1", r#"{"decision":"gone"}"#)],
        "handed back as before"
    );
}

#[test]
fn a_lost_answer_is_told_in_every_language_and_tone() {
    let english = "Your answer did not reach Claude. Look at the terminal.";
    let japanese = "回答が Claude に届きませんでした。ターミナルを確認してください。";
    for (language, line) in [("fr", LOST), ("en", english), ("ja", japanese)] {
        for tone in ["polite", "sober"] {
            let options = Boot {
                start_language: Some(language),
                ..BOOT
            };
            let prepare = |world: &mut Memory| {
                world.put(&PATHS.user_settings, &json!({"tone": tone}).to_string());
            };
            let mut brain = boot_with(prepare, options);
            asked(&mut brain, "r41-1");
            gone(&mut brain, 41);
            act(&mut brain, allow("r41-1"));
            assert_eq!(last_bubble(&mut brain).lines, [line], "{language} {tone}");
        }
    }
}

#[test]
fn a_question_left_in_the_terminal_is_told_in_every_language_and_tone() {
    let french = ["Validé", "Une autre question attend dans le terminal."];
    let english = ["Allowed", "Another question waits in the terminal."];
    let japanese = ["許可しました", "ターミナルで別の質問が待っています。"];
    for (language, lines) in [("fr", french), ("en", english), ("ja", japanese)] {
        for tone in ["polite", "sober"] {
            let options = Boot {
                start_language: Some(language),
                ..BOOT
            };
            let prepare = |world: &mut Memory| {
                world.put(&PATHS.user_settings, &json!({"tone": tone}).to_string());
            };
            let mut brain = boot_with(prepare, options);
            asked(&mut brain, "r41-1");
            drop_event(&mut brain, "2.json", &request(A, "r42-1"));
            advance(&mut brain, 3000);
            act(&mut brain, allow("r42-1"));
            assert_eq!(last_bubble(&mut brain).lines, lines, "{language} {tone}");
        }
    }
}

const ANOTHER: [&str; 2] = ["Validé", "Une autre question attend dans le terminal."];

fn next_one(brain: &mut Brain<Memory>, name: &str, id: &str, after: i64) {
    advance(brain, after);
    drop_event(brain, name, &request(A, id));
    advance(brain, 2000);
}

#[test]
fn a_request_answered_in_the_terminal_does_not_wait_beside_the_next_one() {
    for after in [0, 6000] {
        let mut brain = boot(|_| {});
        asked(&mut brain, "r41-1");
        gone(&mut brain, 41);
        next_one(&mut brain, "2.json", "r42-1", after);
        outputs(&mut brain);
        act(&mut brain, allow("r42-1"));
        let seen = outputs(&mut brain);
        assert_eq!(bubbles(&seen)[0].lines, [DONE], "{after}");
        assert_eq!(face(&seen), CALM, "{after}");
        let gone = written("r41-1", r#"{"decision":"gone"}"#);
        let allowed = written("r42-1", r#"{"decision":"allow"}"#);
        assert_eq!(replies(&brain), [gone, allowed], "{after}");
    }
}

#[test]
fn a_request_that_may_still_wait_is_told_beside_the_next_one() {
    let check = |name: &str, prepare: &dyn Fn(&mut Memory)| {
        let mut brain = boot(|_| {});
        asked(&mut brain, "r41-1");
        prepare(brain.host_mut());
        next_one(&mut brain, "2.json", "r42-1", 0);
        outputs(&mut brain);
        act(&mut brain, allow("r42-1"));
        let seen = outputs(&mut brain);
        assert_eq!(bubbles(&seen)[0].lines, ANOTHER, "{name}");
        assert_eq!(face(&seen), CALLING, "{name}");
    };
    check("running", &|world| {
        world.set_process(41, Some(process(ProcState::Running)));
    });
    check("unknown", &|world| world.set_process(41, None));
    check("an error", &|world| {
        world.fail(Operation::ProcessInfo, "41");
    });
}

#[test]
fn a_request_left_in_the_terminal_still_waits_when_the_next_one_is_answered_there() {
    let mut brain = boot(|_| {});
    asked(&mut brain, "r41-1");
    next_one(&mut brain, "2.json", "r42-1", 0);
    gone(&mut brain, 42);
    next_one(&mut brain, "3.json", "r43-1", 0);
    act(&mut brain, allow("r43-1"));
    assert_eq!(last_bubble(&mut brain).lines, ANOTHER);
}

#[test]
fn a_card_whose_hook_has_left_closes_when_a_request_without_a_hook_comes() {
    let mut brain = boot(|_| {});
    let card = asked(&mut brain, "r41-1");
    gone(&mut brain, 41);
    gone(&mut brain, 42);
    next_one(&mut brain, "2.json", "r42-1", 0);
    let hidden = Output::HideBubble(card.id);
    assert_eq!(count(&outputs(&mut brain), &hidden), 1);
    next_one(&mut brain, "3.json", "r43-1", 0);
    act(&mut brain, allow("r43-1"));
    assert_eq!(last_bubble(&mut brain).lines, [DONE]);
}

#[test]
fn a_lost_answer_told_in_the_words_of_the_user_hides_nothing() {
    let mut brain = boot(|world| {
        let words = json!({"polite": {"decided.lost": "Perdu\u{202e}"}});
        let file = format!("{}/language-fr.json", PATHS.config);
        world.put(&file, &json!({"phrases": words}).to_string());
    });
    asked(&mut brain, "r41-1");
    gone(&mut brain, 41);
    act(&mut brain, allow("r41-1"));
    assert_eq!(last_bubble(&mut brain).lines, ["Perdu‹U+202E›"]);
}

fn of_agent(id: &str, command: &str) -> String {
    let fields = json!({
        "tool_name": "Bash", "tool_input": {"command": command}, "agent_id": "a1b2",
        "pacha_request": id
    });
    hook(A, "PermissionRequest", fields)
}

fn card(bubble: &Bubble) -> Option<&str> {
    let decision = bubble.decision.as_ref()?;
    Some(decision.request_id.as_str())
}

#[test]
fn two_agents_are_answered_one_after_the_other_through_an_end_of_turn() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    let tasks = json!([
        {"type": "subagent", "status": "running"}, {"type": "subagent", "status": "running"}
    ]);
    let over = hook(A, "Stop", json!({"background_tasks": tasks}));
    drop_event(&mut brain, "3.json", &over);
    advance(&mut brain, 5000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r41-1"));
    assert_eq!(replies(&brain), []);
    act(&mut brain, allow("r41-1"));
    assert_eq!(last_bubble(&mut brain).lines, [DONE]);
    advance(&mut brain, 5000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r42-1"));
    act(&mut brain, decide("r42-1", Verdict::Allow));
    let allowed = |id| written(id, r#"{"decision":"allow"}"#);
    assert_eq!(replies(&brain), [allowed("r41-1"), allowed("r42-1")]);
}

#[test]
fn an_agent_that_was_stopped_leaves_its_place_at_the_next_event() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &of_agent("r41-1", "make one"));
    drop_event(&mut brain, "2.json", &of_agent("r42-1", "make two"));
    advance(&mut brain, 2000);
    let shown = last_bubble(&mut brain);
    assert_eq!(card(&shown), Some("r41-1"));
    gone(&mut brain, 41);
    drop_event(
        &mut brain,
        "3.json",
        &hook(A, "UserPromptSubmit", json!({})),
    );
    let hidden = Output::HideBubble(shown.id);
    assert_eq!(count(&outputs(&mut brain), &hidden), 1);
    advance(&mut brain, 2000);
    assert_eq!(card(&last_bubble(&mut brain)), Some("r42-1"));
}
