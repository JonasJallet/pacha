use super::{Lcg, Play, run};
use crate::engine::agents::{cards, next_card, of_agent, status, turn_over};
use crate::engine::cards::request_end;
use crate::engine::decisions::{ask, decide};
use crate::engine::{A, B, T0, advance, bubbles, command, hook, new_engine, replies};
use pacha_core::engine::{Effect, Verdict};
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
use serde_json::json;
use std::collections::BTreeSet;

pub(super) struct Requests {
    random: Lcg,
    asked: u32,
    pub(super) open: BTreeSet<String>,
    pub(super) card: Option<String>,
    answered: u32,
}

impl Play {
    fn asking(seed: u32) -> Play {
        Play {
            requests: Some(Requests {
                random: Lcg(!seed),
                asked: 0,
                open: BTreeSet::new(),
                card: None,
                answered: 0,
            }),
            ..Play::new(seed)
        }
    }

    pub(super) fn ask(&mut self, event: &HookEvent, when: Millis) {
        let Some(requests) = &mut self.requests else {
            return;
        };
        for _ in 0..=requests.random.below(3) {
            requests.asked += 1;
            let id = format!("r{}", requests.asked);
            let event = HookEvent {
                request_id: Some(id.as_str().into()),
                from_agent: requests.random.next() < 0.7,
                ..event.clone()
            };
            requests.open.insert(id);
            self.engine.hook_event(&event, when);
        }
    }

    pub(super) fn answer(&mut self) {
        let Some(requests) = &mut self.requests else {
            return;
        };
        if requests.random.next() < 0.4
            && let Some(card) = requests.card.take()
        {
            let answer = decide(&card, Verdict::Allow);
            self.engine.action(&answer, self.at);
            requests.answered += 1;
            assert!(requests.open.contains(&card), "a card without a request");
            self.shown = None;
            let effects = self.engine.drain_effects();
            self.absorb(effects, false);
            let requests = self.requests.as_ref();
            assert!(requests.is_some_and(|requests| !requests.open.contains(&card)));
        }
    }

    pub(super) fn forget_card(&mut self) {
        if let Some(requests) = &mut self.requests {
            requests.card = None;
        }
    }

    pub(super) fn open(&self) -> usize {
        let requests = self.requests.as_ref();
        requests.map_or(0, |requests| requests.open.len())
    }
}

#[test]
fn whatever_happens_every_request_is_answered_once() {
    let mut answered = 0;
    let mut asked = 0;
    for seed in 1..=200 {
        let play = run(Play::asking(seed), 150);
        assert_eq!(play.open(), 0, "a request nobody answered (seed {seed})");
        let requests = play.requests.unwrap();
        answered += requests.answered;
        asked += requests.asked;
    }
    assert!(
        answered > asked / 20,
        "{answered} cards answered of {asked}"
    );
}

#[test]
fn every_request_is_answered_once_and_the_last_ones_get_their_card() {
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
