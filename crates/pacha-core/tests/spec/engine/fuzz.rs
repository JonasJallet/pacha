use super::{T0, hook, new_engine, record, settings, stamp, utc};
use pacha_core::engine::{Action, Command, Effect, Engine, EnvironmentChange, SessionState, Stats};
use pacha_core::reader::{HookEvent, Limit, ProcStat, ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use requests::Requests;
use serde_json::{Value, json};

mod requests;

const SECRET: &str = "SECRETWORD";
const SESSIONS: [Sample; 5] = [
    Sample {
        id: "11111111-0000-4000-8000-000000000001",
        pid: 101,
    },
    Sample {
        id: "22222222-0000-4000-8000-000000000002",
        pid: 102,
    },
    Sample {
        id: "33333333-0000-4000-8000-000000000003",
        pid: 103,
    },
    Sample {
        id: "44444444-0000-4000-8000-000000000004",
        pid: 104,
    },
    Sample {
        id: "55555555-0000-4000-8000-000000000005",
        pid: 105,
    },
];
const NOTIFICATIONS: [&str; 6] = [
    "permission_prompt",
    "idle_prompt",
    "elicitation_dialog",
    "agent_needs_input",
    "auth_success",
    "unknown",
];
const STATUSES: [&str; 4] = ["busy", "idle", "waiting", "future-status"];
const WAITS: [Option<&str>; 4] = [
    Some("dialog open"),
    Some("input needed"),
    Some("permission prompt"),
    None,
];

#[derive(Clone, Copy)]
struct Sample {
    id: &'static str,
    pid: u64,
}

fn messages() -> [Option<String>; 7] {
    [
        Some(format!("I am done {SECRET}.")),
        Some(format!("Shall we go on with {SECRET}?")),
        Some("There.\n\nDo you approve? (yes/no)".to_owned()),
        Some(format!(
            "Plan:\n- a\n- b\n\nWhich option {SECRET}?\n- 1\n- 2"
        )),
        Some(String::new()),
        None,
        Some("```\ncode\n```".to_owned()),
    ]
}

struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a draw lies in [0, 1), so its floor times a count is a smaller count"
    )]
    fn below(&mut self, count: u32) -> u32 {
        (self.next() * f64::from(count)).floor() as u32
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::indexing_slicing,
        reason = "a draw lies in [0, 1), so its floor times the length is an index of the list"
    )]
    fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[(self.next() * list.len() as f64).floor() as usize]
    }
}

#[derive(Default)]
struct Environment {
    quiet: bool,
    discreet: bool,
    sick: bool,
}

impl Environment {
    fn whole(&self) -> EnvironmentChange {
        EnvironmentChange {
            quiet: Some(self.quiet),
            discreet: Some(self.discreet),
            sick: Some(self.sick),
            close: None,
        }
    }
}

struct Play {
    seed: u32,
    random: Lcg,
    engine: Engine,
    at: Millis,
    shown: Option<u64>,
    env: Environment,
    requests: Option<Requests>,
}

impl Play {
    fn new(seed: u32) -> Play {
        Play {
            seed,
            random: Lcg(seed),
            engine: new_engine(json!({})),
            at: T0,
            shown: None,
            env: Environment::default(),
            requests: None,
        }
    }

    fn absorb(&mut self, effects: Vec<Effect>, replaying: bool) {
        let seed = self.seed;
        for effect in effects {
            match effect {
                Effect::HideBubble { id } => {
                    if self.shown == Some(id) {
                        self.shown = None;
                        self.forget_card();
                    }
                }
                Effect::Bubble(bubble) => {
                    assert!(!replaying, "bubble during the disk replay (seed {seed})");
                    assert!(
                        !self.env.quiet,
                        "bubble {} in quiet mode (seed {seed})",
                        json!(bubble.kind)
                    );
                    assert!(self.shown.is_none(), "two bubbles at once (seed {seed})");
                    assert!(
                        bubble.hide_at.is_none_or(|hide_at| hide_at > self.at),
                        "bubble already expired (seed {seed})"
                    );
                    let first = bubble.lines.first().map_or("", String::as_str);
                    assert!(!first.is_empty(), "bubble without text (seed {seed})");
                    assert!(
                        !unfilled(first),
                        "phrase not filled in: {first} (seed {seed})"
                    );
                    if self.env.discreet {
                        assert!(
                            !bubble.lines.join(" ").contains(SECRET),
                            "session word in discreet mode (seed {seed})"
                        );
                    }
                    self.shown = Some(bubble.id);
                    if let Some(requests) = &mut self.requests {
                        let card = bubble.decision.as_ref();
                        requests.card = card.map(|card| card.request_id.to_string());
                    }
                }
                Effect::Reply { request_id, .. } => {
                    let requests = self.requests.as_mut();
                    assert!(
                        requests.is_some_and(|requests| requests.open.remove(request_id.as_str())),
                        "{request_id} was already answered (seed {seed})"
                    );
                }
                _ => {}
            }
        }
    }

    fn invariants(&self) {
        let seed = self.seed;
        let at = self.at;
        let engine = &self.engine;
        assert_eq!(
            engine.bubble_shown(),
            self.shown.is_some(),
            "the player lost track of the bubble (seed {seed})"
        );
        assert!(
            engine.next_deadline().is_none_or(|next| next > at),
            "deadline in the past (seed {seed})"
        );
        let stats = engine.stats();
        assert!(
            stats.sessions <= SESSIONS.len(),
            "too many sessions (seed {seed})"
        );
        assert!(
            stats.notices <= SESSIONS.len() * 3 + 12 + self.open(),
            "too many notices: {} (seed {seed})",
            stats.notices
        );
        assert!(
            engine.journal().len() <= 200,
            "unbounded memory (seed {seed})"
        );
        let snapshot = engine.snapshot();
        for session in &snapshot.sessions {
            let waiting = matches!(
                session.state,
                SessionState::Permission | SessionState::Question | SessionState::Failed
            ) && !session.seen
                && !session.uncertain;
            let key = format!("attn:{}", session.id);
            assert!(
                !waiting
                    || self.requests.is_some()
                    || session.shown >= 1
                    || snapshot.notices.iter().any(|notice| notice.key == key),
                "wait {} neither announced nor queued (seed {seed})",
                json!(session.state)
            );
        }
        let view = engine.view(at);
        assert!(
            self.open() == 0 || view.badge.is_some(),
            "a request waits without a badge (seed {seed})"
        );
        if self.env.discreet {
            for line in &view.sessions {
                assert!(
                    !line.name.contains(SECRET) && line.detail.is_empty(),
                    "indiscreet panel (seed {seed})"
                );
            }
        }
    }

    fn advance(&mut self, target: Millis) {
        let mut wakeups = 0;
        while let Some(next) = self.engine.next_deadline().filter(|&next| next <= target) {
            assert!(
                wakeups < 300,
                "more than 300 wakeups in a row (seed {})",
                self.seed
            );
            wakeups += 1;
            self.at = self.at.max(next);
            self.engine.tick(self.at);
            let effects = self.engine.drain_effects();
            self.absorb(effects, false);
        }
        self.at = target;
        self.engine.tick(self.at);
        let effects = self.engine.drain_effects();
        self.absorb(effects, false);
    }

    fn random_hook(&mut self, session: Sample, when: Millis) {
        let kind = *self.random.pick(&[
            "UserPromptSubmit",
            "PermissionRequest",
            "Notification",
            "Stop",
            "Stop",
            "StopFailure",
            "SessionEnd",
            "SessionStart",
            "FutureEvent",
        ]);
        let title = (self.random.next() < 0.3).then(|| format!("Title {SECRET}"));
        let tool_detail = if self.random.next() < 0.5 {
            format!("command {SECRET} {}", self.random.below(3))
        } else {
            String::new()
        };
        let notification_type = *self.random.pick(&NOTIFICATIONS);
        let last_message = self.random.pick(&messages()).clone();
        let background_tasks = self.random.below(3);
        let error = *self.random.pick(&["rate_limit", "server_error", "other"]);
        let partial = self.random.next() < 0.1;
        let event = HookEvent {
            title,
            tool: Some("Bash".to_owned()),
            tool_detail,
            notification_type: Some(notification_type.to_owned()),
            message: Some(format!("message {SECRET}")),
            last_message,
            background_tasks,
            error: Some(error.to_owned()),
            partial,
            ..hook(session.id, kind)
        };
        if self.requests.is_some() && kind == "PermissionRequest" {
            self.ask(&event, when);
        } else {
            self.engine.hook_event(&event, when);
        }
    }

    fn random_record(&mut self, session: Sample, when: Millis) {
        let given = self.random.next() < 0.2;
        let status = *self.random.pick(&STATUSES);
        let waiting_for = *self.random.pick(&WAITS);
        let back = self.random.next();
        let span = if self.random.next() < 0.2 {
            7_200_000.0
        } else {
            2000.0
        };
        let updated = when - Millis::from_f64(back * span);
        self.engine.registry_record(
            &RegistryEntry {
                status: Some(status.to_owned()),
                waiting_for: waiting_for.map(str::to_owned),
                status_updated_at: Some(stamp(updated)),
                name: Some(if given {
                    format!("name {SECRET}")
                } else {
                    format!("project-{}", session.pid)
                }),
                name_source: Some(if given { "user" } else { "derived" }.to_owned()),
                ..record(session.id, session.pid)
            },
            when,
        );
    }

    fn subset(&mut self, chance: f64) -> Vec<Sample> {
        SESSIONS
            .into_iter()
            .filter(|_| self.random.next() < chance)
            .collect()
    }

    fn pids(&mut self, chance: f64) -> Vec<u64> {
        self.subset(chance)
            .into_iter()
            .map(|session| session.pid)
            .collect()
    }

    fn step(&mut self) {
        let jump = if self.random.next() < 0.1 {
            self.random.next() * 8.0 * 3_600_000.0
        } else {
            self.random.next() * 240_000.0
        };
        self.advance(self.at + Millis::from_f64(jump) + Millis(1));
        let session = *self.random.pick(&SESSIONS);
        let roll = self.random.next();
        if roll < 0.34 {
            self.random_hook(session, self.at);
        } else if roll < 0.52 {
            self.random_record(session, self.at);
        } else if roll < 0.57 {
            self.process(session);
        } else if roll < 0.62 {
            self.registry(session);
        } else if roll < 0.72 {
            self.status(session);
        } else if roll < 0.82 {
            self.act(session);
        } else if roll < 0.9 {
            self.switch();
        } else if roll < 0.93 {
            self.command();
        } else if roll < 0.96 {
            self.engine.request_refresh(self.at);
        } else {
            self.restore();
        }
        let effects = self.engine.drain_effects();
        self.absorb(effects, false);
        self.answer();
        self.invariants();
    }

    fn process(&mut self, session: Sample) {
        let state =
            *self
                .random
                .pick(&[ProcState::Running, ProcState::Stopped, ProcState::Missing]);
        let start_time = *self.random.pick(&["1000", "1000", "9"]);
        self.engine.process_info(
            session.pid,
            Some(&ProcStat {
                state,
                start_time: start_time.to_owned(),
                ppid: Some(1.0),
            }),
            self.at,
        );
    }

    fn registry(&mut self, session: Sample) {
        if self.random.next() < 0.5 {
            self.engine.registry_gone(session.pid, self.at);
        } else {
            let pids = self.pids(0.7);
            self.engine.registry_sync(&pids, self.at);
        }
    }

    fn status(&mut self, session: Sample) {
        let at = self.at;
        let window = if self.random.next() < 0.8 {
            at + Millis(3_600_000)
        } else {
            at - Millis(60_000)
        };
        let session_name = (self.random.next() < 0.3).then(|| format!("Name {SECRET}"));
        let context_pct = if self.random.next() < 0.8 {
            Some(self.random.next() * 100.0)
        } else {
            None
        };
        let five_hour = if self.random.next() < 0.8 {
            let pct = self.random.next() * 100.0;
            let resets_at = (self.random.next() < 0.9).then(|| stamp(window));
            Some(Limit { pct, resets_at })
        } else {
            None
        };
        let seven_day = if self.random.next() < 0.5 {
            let pct = if self.random.next() < 0.2 {
                100.0
            } else {
                self.random.next() * 100.0
            };
            Some(Limit {
                pct,
                resets_at: Some(stamp(at + Millis(86_400_000))),
            })
        } else {
            None
        };
        self.engine.status_info(
            Some(&Status {
                session_id: session.id.into(),
                session_name,
                context_pct,
                five_hour,
                seven_day,
                cost: Some(1.0),
            }),
            &utc,
            at,
        );
    }

    fn act(&mut self, session: Sample) {
        let shown = self.shown.unwrap_or(0);
        let action = self
            .random
            .pick(&[
                Action::Seen {
                    session_id: session.id.into(),
                },
                Action::SeenAll,
                Action::BubbleClosed { id: shown },
                Action::Pet,
            ])
            .clone();
        if matches!(action, Action::BubbleClosed { .. }) {
            self.shown = None;
            self.forget_card();
        }
        self.engine.action(&action, self.at);
    }

    fn switch(&mut self) {
        let env = &mut self.env;
        let change = match *self.random.pick(&["quiet", "quiet", "discreet", "sick"]) {
            "quiet" => {
                env.quiet = !env.quiet;
                EnvironmentChange {
                    quiet: Some(env.quiet),
                    ..EnvironmentChange::default()
                }
            }
            "discreet" => {
                env.discreet = !env.discreet;
                EnvironmentChange {
                    discreet: Some(env.discreet),
                    ..EnvironmentChange::default()
                }
            }
            _ => {
                env.sick = !env.sick;
                EnvironmentChange {
                    sick: Some(env.sick),
                    ..EnvironmentChange::default()
                }
            }
        };
        self.engine.set_environment(&change, self.at);
    }

    fn command(&mut self) {
        let command = *self.random.pick(&[
            Some(Command::Test),
            Some(Command::Hello),
            None,
            Some(Command::Sick),
            None,
        ]);
        match command {
            Some(command) => self.engine.command(command, &[("n", "2")], self.at),
            None => self.engine.tick(self.at),
        }
    }

    fn restore(&mut self) {
        let saved = saved(&self.engine);
        let last = self.engine.last_replies();
        self.absorb(last, true);
        self.forget_card();
        self.at = self.at + Millis::from_f64(self.random.next() * 4.0 * 3_600_000.0);
        self.engine = new_engine(json!({}));
        self.shown = None;
        self.engine.restore(&saved, self.at);
        self.engine.begin_replay();
        self.engine.set_environment(&self.env.whole(), self.at);
        for _ in 0..self.random.below(6) {
            let session = *self.random.pick(&SESSIONS);
            let when = self.at - Millis::from_f64(self.random.next() * 3_600_000.0);
            self.random_hook(session, when);
        }
        for other in self.subset(0.6) {
            self.random_record(other, self.at);
        }
        let pids = self.pids(0.8);
        self.engine.registry_sync(&pids, self.at);
        let effects = self.engine.drain_effects();
        self.absorb(effects, true);
        self.engine.end_replay(self.at);
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "a snapshot that does not serialize is a mistake the test reports"
)]
fn saved(engine: &Engine) -> Value {
    serde_json::to_value(engine.snapshot()).unwrap()
}

fn unfilled(line: &str) -> bool {
    placeholder(line) || phrase_key(line)
}

fn placeholder(line: &str) -> bool {
    line.split('{').skip(1).any(|rest| {
        let word = rest
            .bytes()
            .take_while(|&byte| byte.is_ascii_alphanumeric() || byte == b'_')
            .count();
        word > 0 && rest.as_bytes().get(word) == Some(&b'}')
    })
}

fn phrase_key(line: &str) -> bool {
    line.split_once('.').is_some_and(|(letters, digits)| {
        !letters.is_empty()
            && letters.bytes().all(|byte| byte.is_ascii_alphabetic())
            && !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn play(seed: u32, steps: usize) -> (u32, Millis, Stats) {
    let play = run(Play::new(seed), steps);
    (play.random.0, play.at, play.engine.stats())
}

fn run(mut play: Play, steps: usize) -> Play {
    for _ in 0..steps {
        play.step();
    }
    let forgotten = settings(json!({})).forgotten_ms;
    play.advance(play.at + Millis(2 * forgotten.0));
    play.invariants();
    play
}

#[test]
fn four_hundred_random_event_sequences_respect_the_engine_rules() {
    for seed in 1..=400 {
        play(seed, 150);
    }
}

#[test]
fn seeds_1_and_400_end_on_the_draw_state_time_and_counters_of_the_javascript() {
    let counters = |events, registry, bubbles_shown, bubbles_muted| Stats {
        events,
        registry,
        bubbles_shown,
        bubbles_muted,
        sessions: 4,
        notices: 0,
    };
    assert_eq!(
        play(1, 150),
        (
            3_160_116_786,
            Millis(1_800_329_189_044),
            counters(12, 5, 7, 0)
        )
    );
    assert_eq!(
        play(400, 150),
        (
            1_082_046_038,
            Millis(1_800_241_279_735),
            counters(5, 4, 3, 1)
        )
    );
}
