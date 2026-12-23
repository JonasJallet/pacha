use super::cards::request_end;
use super::decisions::{ask, decide, reply};
use super::hooks::notification;
use super::{
    A, B, T0, advance, bubbles, command, discreet, failure, hidden, hook, idle_since, new_engine,
    plan, question, quiet, record, reminders, reminding, replies, session, settings, shown_at,
    stamp, stop,
};
use pacha_core::engine::{
    Action, Badge, BadgeTone, Bubble, BubbleKind, Effect, Engine, Mood, ReplyBody, SessionState,
    Verdict,
};
use pacha_core::reader::{HookEvent, RegistryEntry};
use pacha_core::time::Millis;
use serde_json::json;

type Happens = fn(&mut Engine, Millis);

const NONE: [&str; 0] = [];

fn of_agent(session_id: &str, request_id: &str) -> HookEvent {
    HookEvent {
        from_agent: true,
        ..ask(session_id, request_id, command(), "Bash")
    }
}

fn turn_over(agents: u32) -> HookEvent {
    HookEvent {
        background_agents: agents,
        ..stop(A, "Agents launched.")
    }
}

fn status(name: &str, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some(name.to_owned()),
        waiting_for: (name == "waiting").then(|| "permission prompt".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(A, 101)
    }
}

fn next_card() -> Millis {
    let settings = settings(json!({}));
    settings.decision_result_ms + settings.gap_ms + Millis(100)
}

fn cards(shown: &[Bubble]) -> Vec<String> {
    shown
        .iter()
        .filter_map(|bubble| Some(bubble.decision.as_ref()?.request_id.to_string()))
        .collect()
}

#[expect(
    clippy::indexing_slicing,
    reason = "a card that does not come is a mistake the test reports"
)]
fn waiting(engine: &mut Engine, ids: &[&str]) -> Bubble {
    engine.registry_record(&status("busy", T0 - Millis(100)), T0 - Millis(100));
    for id in ids {
        engine.hook_event(&of_agent(A, id), T0);
    }
    let effects = advance(engine, shown_at());
    assert_eq!(replies(&effects), []);
    let shown = bubbles(&effects);
    assert_eq!(cards(&shown), [ids[0]]);
    shown[0].clone()
}

fn badge(engine: &Engine, at: Millis) -> Option<Badge> {
    engine.view(at).badge
}

const ONE: Option<Badge> = Some(Badge {
    count: 1,
    tone: BadgeTone::Urgent,
});

#[test]
fn two_agents_are_answered_one_after_the_other() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&status("busy", T0 - Millis(100)), T0 - Millis(100));
    engine.hook_event(&of_agent(A, "r1"), T0);
    engine.hook_event(&of_agent(A, "r2"), T0 + Millis(100));
    engine.hook_event(&turn_over(2), T0 + Millis(600));
    let effects = advance(&mut engine, T0 + Millis(5000));
    assert_eq!(cards(&bubbles(&effects)), ["r1"]);
    assert_eq!(replies(&effects), []);

    let mut at = T0 + Millis(5000);
    engine.action(&decide("r1", Verdict::Allow), at);
    at = at + next_card();
    let effects = advance(&mut engine, at);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Allow)]);
    let shown = bubbles(&effects);
    assert_eq!(shown[0].kind, BubbleKind::Decided);
    assert_eq!(shown[0].lines, ["Validé · Claude continue"]);
    assert_eq!(cards(&shown), ["r2"]);

    engine.action(&decide("r2", Verdict::Deny), at);
    let effects = advance(&mut engine, at + Millis(60_000));
    assert_eq!(replies(&effects), [reply("r2", ReplyBody::Deny)]);
    assert_eq!(cards(&bubbles(&effects)), NONE);
}

#[test]
fn nothing_the_session_does_gives_the_request_of_an_agent_back() {
    let events: [(&str, Happens); 12] = [
        ("end of turn, agents running", |engine, at| {
            engine.hook_event(&turn_over(1), at);
        }),
        ("end of turn", |engine, at| {
            engine.hook_event(&turn_over(0), at);
        }),
        ("end of turn on a question", |engine, at| {
            engine.hook_event(&stop(A, "Shall I go on?"), at);
        }),
        ("stopped on an error", |engine, at| {
            engine.hook_event(&failure(A, Some("overloaded")), at);
        }),
        ("a new message", |engine, at| {
            engine.hook_event(&hook(A, "UserPromptSubmit"), at);
        }),
        ("busy", |engine, at| {
            engine.registry_record(&status("busy", at), at);
        }),
        ("waiting", |engine, at| {
            engine.registry_record(&status("waiting", at), at);
        }),
        ("idle", |engine, at| {
            engine.registry_record(&idle_since(A, 101, at), at);
        }),
        ("a question of the session", |engine, at| {
            engine.hook_event(&notification("agent_needs_input"), at);
        }),
        ("a request of the session", |engine, at| {
            engine.hook_event(&ask(A, "own", command(), "Bash"), at);
        }),
        ("the end of another request", |engine, at| {
            engine.hook_event(&request_end(A, Some("other")), at);
        }),
        ("another agent", |engine, at| {
            engine.hook_event(&of_agent(A, "r2"), at);
        }),
    ];
    for (name, happens) in events {
        let mut engine = new_engine(json!({}));
        let card = waiting(&mut engine, &["r1"]);
        let at = T0 + Millis(3000);
        happens(&mut engine, at);
        let effects = advance(&mut engine, at + Millis(60_000));
        assert_eq!(replies(&effects), [], "{name}");
        assert!(!hidden(&effects).contains(&card.id), "{name}");
        assert_eq!(bubbles(&effects), [], "{name}");
        engine.action(&decide("r1", Verdict::Allow), at + Millis(60_000));
        let told = replies(&engine.drain_effects());
        assert_eq!(told, [reply("r1", ReplyBody::Allow)], "{name}");
    }
}

#[test]
fn an_agents_request_ends_with_its_hook_the_session_or_the_cat() {
    let gone = || vec![reply("r1", ReplyBody::Gone)];
    let ends: [(&str, Happens, Vec<Effect>); 6] = [
        (
            "its hook",
            |engine, at| engine.hook_event(&request_end(A, Some("r1")), at),
            Vec::new(),
        ),
        (
            "seen",
            |engine, at| {
                let session_id = A.into();
                engine.action(&Action::Seen { session_id }, at);
            },
            gone(),
        ),
        (
            "all seen",
            |engine, at| engine.action(&Action::SeenAll, at),
            gone(),
        ),
        (
            "quiet",
            |engine, at| engine.set_environment(&quiet(true), at),
            gone(),
        ),
        (
            "the session",
            |engine, at| engine.hook_event(&hook(A, "SessionEnd"), at),
            gone(),
        ),
        (
            "its time",
            |engine, _| engine.tick(T0 + settings(json!({})).request_wait_ms),
            gone(),
        ),
    ];
    for (name, end, told) in ends {
        let mut engine = new_engine(json!({}));
        let card = waiting(&mut engine, &["r1"]);
        let at = T0 + Millis(3000);
        end(&mut engine, at);
        let effects = engine.drain_effects();
        assert_eq!(replies(&effects), told, "{name}");
        assert_eq!(hidden(&effects), [card.id], "{name}");
        engine.action(&decide("r1", Verdict::Allow), at + Millis(700_000));
        assert_eq!(replies(&engine.drain_effects()), [], "{name}");
    }
    let mut engine = new_engine(json!({}));
    waiting(&mut engine, &["r1", "r2"]);
    let last = [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)];
    assert_eq!(engine.last_replies(), last, "the cat");
}

#[test]
fn a_request_that_ends_leaves_its_place_to_the_next_one() {
    let mut engine = new_engine(json!({}));
    let card = waiting(&mut engine, &["r1", "r2", "r3"]);
    let at = T0 + Millis(3000);
    engine.hook_event(&request_end(A, Some("r2")), at);
    assert_eq!(
        hidden(&engine.drain_effects()),
        Vec::<u64>::new(),
        "not shown"
    );
    assert_eq!(engine.stats().notices, 1, "only r3 still queues");
    engine.hook_event(&request_end(A, Some("r1")), at);
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(hidden(&effects), [card.id]);
    assert_eq!(cards(&bubbles(&effects)), ["r3"]);
    assert_eq!(replies(&effects), []);
}

#[test]
fn seen_gives_them_all_back_and_the_terminal_is_not_announced_again() {
    for state in ["busy", "waiting", "idle"] {
        let mut engine = new_engine(json!({}));
        waiting(&mut engine, &["r1", "r2"]);
        let at = T0 + Millis(3000);
        engine.registry_record(&status(state, at), at);
        let session_id = A.into();
        engine.action(&Action::Seen { session_id }, at + Millis(1000));
        let told = [reply("r1", ReplyBody::Gone), reply("r2", ReplyBody::Gone)];
        assert_eq!(replies(&engine.drain_effects()), told, "{state}");
        assert_eq!(badge(&engine, at + Millis(1000)), None, "{state}");
        engine.registry_record(&status("waiting", at + Millis(1010)), at + Millis(1100));
        let effects = advance(&mut engine, at + Millis(60_000));
        assert_eq!(bubbles(&effects), [], "{state}");
        let line = session(&engine, A, at + Millis(60_000)).unwrap();
        assert_eq!(line.state, SessionState::Permission, "{state}");
        assert!(line.seen, "{state}");
        engine.registry_record(&status("busy", at + Millis(61_000)), at + Millis(61_000));
        let line = session(&engine, A, at + Millis(61_000)).unwrap();
        assert_eq!(line.state, SessionState::Busy, "{state}");
    }
}

#[test]
fn the_session_waits_as_long_as_one_of_its_agents_does() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&status("busy", T0 - Millis(100)), T0 - Millis(100));
    engine.hook_event(&of_agent(A, "r1"), T0);
    engine.hook_event(&of_agent(A, "r2"), T0 + Millis(400));
    engine.hook_event(&turn_over(2), T0 + Millis(600));
    let at = T0 + Millis(5000);
    advance(&mut engine, at);
    let facing = |engine: &Engine, at: Millis| {
        let line = session(engine, A, at).unwrap();
        (line.state, line.label, line.since, line.rank, line.seen)
    };
    let waits = |since: Millis| {
        let label = "attend ta permission".to_owned();
        (SessionState::Permission, label, since, 0, false)
    };
    assert_eq!(facing(&engine, at), waits(T0));
    assert_eq!(badge(&engine, at), ONE, "one session, whatever it asks");
    assert_eq!(engine.view(at).mood, Mood::Waiting);
    engine.action(&decide("r1", Verdict::Allow), at);
    assert_eq!(facing(&engine, at), waits(T0 + Millis(400)));
    assert_eq!(badge(&engine, at), ONE);
    engine.action(&decide("r2", Verdict::Allow), at);
    let line = session(&engine, A, at).unwrap();
    assert_eq!((line.state, line.background), (SessionState::Busy, 2));
    assert_eq!(badge(&engine, at), None);
    assert_eq!(engine.view(at).mood, Mood::Calm);
}

#[test]
fn a_request_of_the_session_waits_for_its_turn_and_keeps_its_own_rules() {
    let mut engine = new_engine(json!({}));
    waiting(&mut engine, &["r1"]);
    let mut at = T0 + Millis(3000);
    engine.hook_event(&ask(A, "own", command(), "Bash"), at);
    engine.action(&decide("r1", Verdict::Allow), at + Millis(1000));
    at = at + Millis(1000) + next_card();
    let effects = advance(&mut engine, at);
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Allow)]);
    assert_eq!(cards(&bubbles(&effects)), ["own"]);
    assert_eq!(badge(&engine, at), ONE, "the session itself still waits");

    engine.hook_event(&of_agent(A, "r2"), at);
    engine.registry_record(&status("busy", at + Millis(100)), at + Millis(100));
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(replies(&effects), [reply("own", ReplyBody::Gone)]);
    assert_eq!(cards(&bubbles(&effects)), ["r2"]);
}

#[test]
fn an_answer_to_the_session_leaves_the_request_of_its_agent() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "own", command(), "Bash"), T0);
    engine.hook_event(&of_agent(A, "r1"), T0 + Millis(100));
    let effects = advance(&mut engine, shown_at() + Millis(1000));
    assert_eq!(cards(&bubbles(&effects)), ["own"]);
    let at = T0 + Millis(3000);
    engine.action(&decide("own", Verdict::Allow), at);
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(replies(&effects), [reply("own", ReplyBody::Allow)]);
    let shown = bubbles(&effects);
    assert_eq!(shown[0].lines, ["Validé · Claude continue"]);
    assert_eq!(cards(&shown), ["r1"]);
}

#[test]
fn cards_come_in_the_order_of_the_requests_whatever_their_session() {
    let mut engine = new_engine(json!({}));
    waiting(&mut engine, &["r1"]);
    let mut at = T0 + Millis(1000);
    engine.hook_event(&ask(B, "b", command(), "Bash"), at);
    engine.hook_event(&of_agent(A, "r2"), at + Millis(10));
    at = at + Millis(2000);
    let mut order = Vec::new();
    let mut told = Vec::new();
    for id in ["r1", "b", "r2"] {
        engine.action(&decide(id, Verdict::Allow), at);
        at = at + next_card();
        let effects = advance(&mut engine, at);
        order.extend(cards(&bubbles(&effects)));
        told.extend(replies(&effects));
    }
    assert_eq!(order, ["b", "r2"]);
    let allowed = ["r1", "b", "r2"].map(|id| reply(id, ReplyBody::Allow));
    assert_eq!(told, allowed);
}

#[test]
fn a_late_answer_to_another_request_brings_the_shown_card_back() {
    let mut engine = new_engine(json!({}));
    waiting(&mut engine, &["r1", "r2"]);
    let at = T0 + Millis(3000);
    engine.action(&decide("r2", Verdict::Allow), at);
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(replies(&effects), [reply("r2", ReplyBody::Allow)]);
    assert_eq!(cards(&bubbles(&effects)), ["r1"]);
}

#[test]
fn a_card_of_an_agent_comes_back_masked_in_discreet_mode() {
    let mut engine = new_engine(json!({}));
    let card = waiting(&mut engine, &["r1"]);
    let at = T0 + Millis(3000);
    engine.set_environment(&discreet(true), at);
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(hidden(&effects), [card.id]);
    assert_eq!(replies(&effects), []);
    let shown = bubbles(&effects);
    assert_eq!(cards(&shown), ["r1"]);
    assert!(shown[0].decision.as_ref().unwrap().masked);
}

#[test]
fn a_card_of_an_agent_is_said_once_even_with_reminders() {
    let mut engine = new_engine(reminders());
    waiting(&mut engine, &["r1"]);
    assert_eq!(engine.stats().notices, 0);
    let effects = advance(&mut engine, T0 + Millis(500_000));
    assert_eq!(bubbles(&effects), []);
    assert_eq!(replies(&effects), []);
}

#[test]
fn a_bubble_kept_under_the_mouse_gives_way_to_the_card_of_an_agent() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(B, "p", plan(), "ExitPlanMode"), T0);
    let shown = bubbles(&advance(&mut engine, shown_at()));
    assert_eq!(shown[0].decision, None);
    engine.action(&Action::BubbleHover { on: true }, shown_at());
    engine.hook_event(&of_agent(A, "r1"), T0 + Millis(1000));
    let effects = advance(&mut engine, T0 + Millis(60_000));
    assert_eq!(cards(&bubbles(&effects)), ["r1"]);
}

#[test]
fn what_cannot_have_a_card_is_left_to_the_terminal_at_once() {
    let without_id = HookEvent {
        request_id: None,
        ..of_agent(A, "r1")
    };
    let asking = |request, tool| HookEvent {
        from_agent: true,
        ..ask(A, "r1", request, tool)
    };
    let mut silent = new_engine(json!({}));
    silent.set_environment(&quiet(true), T0 - Millis(1));
    silent.hook_event(&of_agent(A, "r1"), T0);
    assert_eq!(
        replies(&silent.drain_effects()),
        [reply("r1", ReplyBody::Gone)]
    );
    for (name, event) in [
        ("no hook that waits", without_id),
        ("a plan", asking(plan(), "ExitPlanMode")),
        ("a question", asking(question(), "AskUserQuestion")),
    ] {
        let mut engine = new_engine(json!({}));
        engine.hook_event(&event, T0);
        advance(&mut engine, shown_at());
        engine.hook_event(&hook(A, "UserPromptSubmit"), T0 + Millis(2000));
        let line = session(&engine, A, T0 + Millis(2000)).unwrap();
        assert_eq!(line.state, SessionState::Busy, "{name}");
        assert_eq!(
            cards(&bubbles(&advance(&mut engine, T0 + Millis(60_000)))),
            NONE
        );
    }
}

#[test]
fn every_request_of_an_agent_is_shown_or_queued_then_answered_once() {
    let mut seed: u32 = 7;
    let mut draw = |count: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % count
    };
    for round in 0..200 {
        let mut engine = new_engine(json!({}));
        let mut at = T0;
        let mut asked = Vec::new();
        let mut ended = Vec::new();
        let mut told = Vec::new();
        let mut read = Vec::new();
        for step in 0..40 {
            at = at + Millis(i64::from(draw(3000)));
            let id = format!("r{step}");
            match draw(12) {
                0..=3 => {
                    engine.hook_event(&of_agent(A, &id), at);
                    asked.push(id);
                }
                4 => {
                    engine.hook_event(&of_agent(B, &id), at);
                    asked.push(id);
                }
                5 => {
                    engine.hook_event(&ask(A, &id, command(), "Bash"), at);
                    asked.push(id);
                }
                6 => engine.hook_event(&turn_over(draw(3)), at),
                7 => engine.registry_record(&status("busy", at), at),
                8 => engine.registry_record(&status("waiting", at), at),
                9 if !asked.is_empty() => {
                    let index = draw(u32::try_from(asked.len()).unwrap());
                    let id = asked[usize::try_from(index).unwrap()].clone();
                    engine.hook_event(&request_end(A, Some(&id)), at);
                    ended.push(id);
                }
                10 => engine.hook_event(&hook(A, "UserPromptSubmit"), at),
                _ => {
                    let id = asked.last().cloned().unwrap_or_default();
                    engine.action(&decide(&id, Verdict::Allow), at);
                }
            }
            let effects = advance(&mut engine, at);
            told.extend(replies(&effects));
            read.extend(cards(&bubbles(&effects)));
        }
        for _ in 0..60 {
            at = at + next_card();
            let effects = advance(&mut engine, at);
            read.extend(cards(&bubbles(&effects)));
            let id = read.last().cloned().unwrap_or_default();
            engine.action(&decide(&id, Verdict::Deny), at);
            told.extend(replies(&effects));
            told.extend(replies(&engine.drain_effects()));
        }
        assert_eq!(engine.last_replies(), [], "round {round}: one never came");
        for id in &asked {
            let count = told
                .iter()
                .filter(|effect| {
                    matches!(effect, Effect::Reply { request_id, .. } if *request_id == **id)
                })
                .count();
            let expected = if ended.contains(id) { 0..=1 } else { 1..=1 };
            assert!(expected.contains(&count), "round {round}, {id}: {count}");
        }
    }
}

#[test]
fn a_card_that_the_window_closes_gives_the_request_back() {
    let mut engine = new_engine(json!({}));
    let card = waiting(&mut engine, &["r1", "r2"]);
    let at = T0 + Millis(3000);
    engine.action(&Action::BubbleClosed { id: card.id }, at);
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Gone)]);
    assert_eq!(cards(&bubbles(&effects)), ["r2"]);
}

#[test]
fn a_request_read_while_the_cat_starts_gets_its_card() {
    let mut engine = new_engine(json!({}));
    engine.begin_replay();
    engine.hook_event(&of_agent(A, "r1"), T0 - Millis(50));
    engine.end_replay(T0);
    let effects = advance(&mut engine, shown_at());
    assert_eq!(replies(&effects), []);
    assert_eq!(cards(&bubbles(&effects)), ["r1"]);
}

#[test]
fn an_answer_to_an_agent_says_nothing_of_the_questions_of_its_session() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "own1", command(), "Bash"), T0);
    engine.hook_event(&ask(A, "own2", command(), "Bash"), T0 + Millis(10));
    engine.hook_event(&of_agent(A, "r1"), T0 + Millis(20));
    let at = T0 + Millis(3000);
    advance(&mut engine, at);
    engine.action(&decide("r1", Verdict::Allow), at);
    let effects = engine.drain_effects();
    assert_eq!(replies(&effects), [reply("r1", ReplyBody::Allow)]);
    assert_eq!(bubbles(&effects)[0].lines, ["Validé · Claude continue"]);
    assert_eq!(badge(&engine, at), ONE);
}

#[test]
fn nothing_of_an_agents_request_is_saved() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&of_agent(A, "r1"), T0);
    let saved = engine.snapshot();
    assert_eq!(saved.sessions[0].of_agents, []);
    assert_eq!(saved.notices, []);
}

#[test]
fn a_caress_is_for_the_bubble_on_the_screen_and_gives_no_request_back() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&ask(A, "p", plan(), "ExitPlanMode"), T0);
    assert_eq!(cards(&bubbles(&advance(&mut engine, shown_at()))), NONE);
    assert!(engine.bubble_shown());
    let at = shown_at() + Millis(100);
    engine.hook_event(&of_agent(A, "r1"), at);
    engine.action(&Action::Pet, at + Millis(100));
    let effects = advance(&mut engine, at + next_card());
    assert_eq!(replies(&effects), [reply("p", ReplyBody::Gone)]);
    assert_eq!(cards(&bubbles(&effects)), ["r1"]);
}

#[test]
fn an_answer_that_comes_too_late_for_an_agent_leaves_its_session_as_it_was() {
    let mut engine = new_engine(json!({}));
    engine.hook_event(&stop(A, "Done."), T0);
    let session_id = A.into();
    engine.action(&Action::Seen { session_id }, T0 + Millis(100));
    engine.hook_event(&of_agent(A, "r1"), T0 + Millis(200));
    let at = T0 + Millis(3000);
    advance(&mut engine, at);
    engine.action(&decide("r1", Verdict::Allow), at);
    let told = bubbles(&engine.drain_effects());
    engine.undelivered(told[0].clone(), at);
    let line = session(&engine, A, at).unwrap();
    assert_eq!((line.state, line.seen), (SessionState::Idle, true));
}

#[test]
fn a_request_that_expires_leaves_the_queue_and_the_mouse_does_not_keep_it() {
    let end = T0 + settings(json!({})).request_wait_ms;
    for ids in [&["r1"][..], &["r1", "r2"]] {
        let mut engine = new_engine(json!({}));
        let card = waiting(&mut engine, ids);
        engine.action(&Action::BubbleHover { on: true }, T0 + Millis(3000));
        assert_eq!(engine.next_deadline(), Some(end), "{ids:?}");
        engine.tick(end - Millis(1));
        assert_eq!(engine.drain_effects(), [], "{ids:?}");
        engine.tick(end);
        let effects = engine.drain_effects();
        assert_eq!(hidden(&effects), [card.id], "{ids:?}");
        let gone = |id: &&str| reply(id, ReplyBody::Gone);
        let told: Vec<Effect> = ids.iter().map(gone).collect();
        assert_eq!(replies(&effects), told);
        assert_eq!(engine.stats().notices, 0, "{ids:?}");
    }
}

#[test]
fn the_wait_of_the_session_comes_before_the_one_of_its_agent() {
    let at = T0 + Millis(40_000);
    let own = HookEvent {
        request_id: None,
        ..ask(A, "own", command(), "Bash")
    };
    let cases: [(&str, Happens, Millis, Mood); 4] = [
        ("it waits", |_, _| {}, T0, Mood::Waiting),
        (
            "it waits and was reminded",
            |engine, at| {
                engine.registry_record(&status("waiting", T0 + Millis(10)), T0 + Millis(10));
                advance(engine, at - Millis(1));
            },
            T0,
            Mood::Insisting,
        ),
        (
            "it was reminded, then seen",
            |engine, at| {
                engine.registry_record(&status("waiting", T0 + Millis(10)), T0 + Millis(10));
                advance(engine, at - Millis(2));
                let session_id = A.into();
                engine.action(&Action::Seen { session_id }, at - Millis(1));
            },
            at,
            Mood::Waiting,
        ),
        (
            "nobody knows",
            |engine, at| engine.tick(at - Millis(1)),
            at,
            Mood::Waiting,
        ),
    ];
    for (name, happens, since, mood) in cases {
        let stale = if name == "nobody knows" {
            30_000
        } else {
            600_000
        };
        let mut overrides = reminding(&[10_000, 10_000], &[], &[]);
        overrides["staleMs"] = json!(stale);
        let mut engine = new_engine(overrides);
        engine.hook_event(&own, T0);
        happens(&mut engine, at);
        engine.hook_event(&of_agent(A, "r1"), at);
        let line = session(&engine, A, at).unwrap();
        assert_eq!(line.since, since, "{name}");
        assert_eq!(line.label, "attend ta permission", "{name}");
        assert_eq!((line.seen, line.uncertain), (false, false), "{name}");
        assert_eq!(engine.view(at).mood, mood, "{name}");
        assert_eq!(badge(&engine, at), ONE, "{name}");
    }
}
