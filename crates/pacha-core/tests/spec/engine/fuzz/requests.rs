use super::{Lcg, Play, run};
use crate::engine::decisions::decide;
use pacha_core::engine::Verdict;
use pacha_core::reader::HookEvent;
use pacha_core::time::Millis;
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
