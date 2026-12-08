use crate::settings::{defaults, phrases};
use crate::steps::{Move, Step, World, draw_moves};
use pacha_core::engine::Engine;
use pacha_core::js;
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use pacha_oracle::{Draw, Js, Run, difference, replay_hint};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SEED: u32 = 111;

const SEQUENCES: usize = 50;

const MOVES: usize = 150;

const WAKEUPS: usize = 300;

const RECENT: usize = 10;

const T0: Millis = Millis(1_800_000_000_000);

const AGREE: &str = "the_engines_agree_on_random_event_sequences";

const DIFFER: &str = "the_engine_comparison_sees_a_difference";

const FLOORS: &[(&str, u64)] = &[
    ("bubble done", 111),
    ("bubble question", 192),
    ("bubble failed", 86),
    ("bubble permission", 142),
    ("bubble forgotten", 88),
    ("bubble forgottenMany", 4),
    ("bubble suspended", 12),
    ("bubble test", 4),
    ("bubble hello", 1),
    ("bubble sick", 4),
    ("bubble quota5h", 5),
    ("bubble quota5hHigh", 2),
    ("bubble quota7d", 1),
    ("bubble quota7dHigh", 2),
    ("bubble context", 5),
    ("bubble contextHigh", 1),
    ("bubble quotaBack", 23),
    ("bubble hookup", 10),
    ("bubble hookupUpdate", 6),
    ("bubble hookupDone", 4),
    ("bubble hookupFailed", 8),
    ("bubble removals", 712),
    ("cross restores", 159),
    ("replays", 159),
    ("stale quota lines", 8300),
    ("silenced quota returns", 10),
];

const DRIVER: &str = r"
(() => {
    const {Engine} = globalThis.engine;
    const offset = t => (Math.floor(t / 3600000) % 2 === 0 ? 330 : -150);
    const clock = t => {
        const minutes = Math.floor(t / 60000) + offset(t);
        return ((minutes % 1440) + 1440) % 1440;
    };
    Date.prototype.getHours = function () {
        return Math.floor(clock(this.getTime()) / 60);
    };
    Date.prototype.getMinutes = function () {
        return clock(this.getTime()) % 60;
    };
    const environment = change => (change.closeMs === 'auto' ? {...change, closeMs: undefined} : change);
    let kept = null;
    let engine = null;
    const observe = at => ({
        effects: engine.drainEffects(),
        deadline: engine.nextDeadline(),
        bubbleShown: engine.bubbleShown,
        stats: engine.stats(),
        view: engine.view(at),
        snapshot: engine.snapshot(),
        journal: engine.journal().slice(-10),
    });
    globalThis.__drive = {
        start(settings, phrases, format) {
            kept = {settings, phrases, format};
            engine = new Engine({settings, phrases, format});
        },
        step(op) {
            switch (op.op) {
            case 'hook':
                engine.hookEvent(op.event, op.at);
                break;
            case 'record':
                engine.registryRecord(op.record, op.at);
                break;
            case 'gone':
                engine.registryGone(op.pid, op.at);
                break;
            case 'sync':
                engine.registrySync(op.pids, op.at);
                break;
            case 'process':
                engine.processInfo(op.pid, op.info, op.at);
                break;
            case 'status':
                engine.statusInfo(op.info, op.at);
                break;
            case 'act':
                engine.action(op.action, op.at);
                break;
            case 'command':
                engine.command(op.name, op.at, op.vars);
                break;
            case 'environment':
                engine.setEnvironment(environment(op.change), op.at);
                break;
            case 'refresh':
                engine.requestRefresh(op.at);
                break;
            case 'beginReplay':
                engine.beginReplay();
                break;
            case 'endReplay':
                engine.endReplay(op.at);
                break;
            case 'tick':
                engine.tick(op.at);
                break;
            case 'restore':
                engine = new Engine({...kept});
                engine.restore(op.snapshot, op.at);
                break;
            default:
                throw new Error(`unknown step ${op.op}`);
            }
            return observe(op.at);
        },
        journal() {
            return engine.journal();
        },
    };
})();
";

#[derive(Clone, Copy)]
struct Place {
    name: &'static str,
    run: Run,
    sequence: usize,
    round: usize,
}

impl Place {
    fn whereabouts(self) -> String {
        format!(
            "sequence {} of seed {}, move {}",
            self.sequence, self.run.seed, self.round
        )
    }

    #[expect(
        clippy::panic,
        reason = "a disagreement ends the run with what it takes to replay it"
    )]
    fn differ(self, step: &Value, path: &str) -> ! {
        panic!(
            "the engines differ in {}\n  step: {step}\n  first difference: {path}\n  replay: {}",
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }

    #[expect(
        clippy::panic,
        reason = "an exception in the JavaScript engine ends the run with what it takes to replay it"
    )]
    fn threw(self, step: &Value, message: &str) -> ! {
        panic!(
            "the JavaScript engine threw in {}: {message}\n  step: {step}\n  replay: {}",
            self.whereabouts(),
            replay_hint(self.name, self.run, self.sequence)
        )
    }
}

#[derive(Default)]
struct Tally(BTreeMap<String, u64>);

impl Tally {
    fn add(&mut self, name: &str) {
        let count = self.0.entry(name.to_owned()).or_default();
        *count = count.saturating_add(1);
    }

    fn count(&self, name: &str) -> u64 {
        self.0.get(name).copied().unwrap_or(0)
    }

    fn merge(&mut self, other: Tally) {
        for (name, count) in other.0 {
            let total = self.0.entry(name).or_default();
            *total = total.saturating_add(count);
        }
    }

    fn observe(&mut self, before: &Value, after: &Value, at: Millis) {
        let done = before
            .pointer("/snapshot/notices")
            .and_then(Value::as_array)
            .map_or(0, |notices| {
                notices
                    .iter()
                    .filter(|notice| notice.get("kind").and_then(Value::as_str) == Some("done"))
                    .count()
            });
        let effects = after.get("effects").and_then(Value::as_array);
        for effect in effects.into_iter().flatten() {
            match effect.get("type").and_then(Value::as_str) {
                Some("bubble") => {
                    let kind = effect.get("kind").and_then(Value::as_str).unwrap_or("");
                    self.add(&format!("bubble {kind}"));
                    if kind == "doneMany" && done >= 4 {
                        self.add("doneMany over three names");
                    }
                }
                Some("hideBubble") => self.add("bubble removals"),
                _ => {}
            }
        }
        for line in ["fiveHour", "sevenDay"] {
            if after.pointer(&format!("/view/quota/{line}/stale")) == Some(&Value::Bool(true)) {
                self.add("stale quota lines");
            }
        }
        let back = "/snapshot/quotaBackDoneFor";
        if before.pointer(back) != after.pointer(back) && week_spent(after, at) {
            self.add("silenced quota returns");
        }
    }

    #[expect(
        clippy::print_stderr,
        reason = "the counts of the run are read in its output"
    )]
    fn report(&self) {
        for (name, count) in &self.0 {
            eprintln!("{name}: {count}");
        }
    }

    fn check(&self) {
        let missed: Vec<String> = FLOORS
            .iter()
            .filter(|&&(name, floor)| self.count(name) < floor)
            .map(|&(name, floor)| format!("{name} {} < {floor}", self.count(name)))
            .collect();
        assert!(
            missed.is_empty(),
            "the run fell below its floors: {}",
            missed.join(", ")
        );
    }
}

fn week_spent(observation: &Value, at: Millis) -> bool {
    let week = observation.pointer("/snapshot/quota/sevenDay");
    let pct = week
        .and_then(|week| week.get("pct"))
        .and_then(Value::as_f64);
    let resets_at = week
        .and_then(|week| week.get("resetsAt"))
        .and_then(Value::as_i64);
    pct.is_some_and(|pct| pct >= 100.0) && resets_at.is_some_and(|resets_at| resets_at > at.0)
}

#[expect(
    clippy::expect_used,
    reason = "a shipped language file without its format is a mistake in the test"
)]
fn format() -> Value {
    js::parse(include_str!("../../../../data/languages/fr.json"))
        .and_then(|language| language.get("format").cloned())
        .expect("the format of the shipped language file")
}

struct Duel {
    place: Place,
    js: Js,
    settings: Settings,
    phrases: Phrases,
    format: Format,
    engine: Engine,
    javascript: Value,
    rust: Value,
    tally: Tally,
}

impl Duel {
    #[expect(
        clippy::expect_used,
        reason = "shipped settings that do not read are a mistake in the test"
    )]
    fn start(place: Place) -> Duel {
        let table = defaults();
        let phrases = phrases();
        let format = format();
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER) {
            place.threw(&json!({"op": "driver"}), &message);
        }
        let values = [
            Value::Object(table.clone()),
            Value::Object(phrases.clone()),
            format.clone(),
        ];
        if let Err(message) = js.call("__drive.start", &values) {
            place.threw(&json!({"op": "start"}), &message);
        }
        let settings = Settings::read(&table).expect("the shipped settings to read");
        let phrases = Phrases::read(&phrases);
        let format = Format::read(&format);
        let engine = Engine::new(settings.clone(), phrases.clone(), format.clone());
        Duel {
            place,
            js,
            settings,
            phrases,
            format,
            engine,
            javascript: Value::Null,
            rust: Value::Null,
            tally: Tally::default(),
        }
    }

    fn call(&mut self, at: Millis, step: &Step) {
        let op = step.javascript(at);
        let javascript = self.step(&op, &op);
        step.apply(&mut self.engine, at);
        let rust = self.observe(at);
        if matches!(step, Step::BeginReplay) {
            self.tally.add("replays");
        }
        self.settle(&op, javascript, rust, at);
    }

    fn step(&self, op: &Value, shown: &Value) -> Value {
        let place = self.place;
        self.js
            .call("__drive.step", std::slice::from_ref(op))
            .unwrap_or_else(|message| place.threw(shown, &message))
    }

    fn observe(&mut self, at: Millis) -> Value {
        let effects = self.engine.drain_effects();
        let journal = self.engine.journal();
        let recent = journal
            .get(journal.len().saturating_sub(RECENT)..)
            .unwrap_or_default();
        json!({
            "effects": effects,
            "deadline": self.engine.next_deadline(),
            "bubbleShown": self.engine.bubble_shown(),
            "stats": self.engine.stats(),
            "view": self.engine.view(at),
            "snapshot": self.engine.snapshot(),
            "journal": recent,
        })
    }

    fn settle(&mut self, shown: &Value, javascript: Value, rust: Value, at: Millis) {
        if let Some(path) = difference(&javascript, &rust) {
            self.place.differ(shown, &path);
        }
        self.tally.observe(&self.rust, &rust, at);
        self.javascript = javascript;
        self.rust = rust;
    }

    fn advance(&mut self, from: Millis, target: Millis) {
        let mut at = from;
        for _ in 0..WAKEUPS {
            match self.engine.next_deadline() {
                Some(next) if next <= target => {
                    at = at.max(next);
                    self.call(at, &Step::Tick);
                    self.tally.add("wakeups");
                }
                _ => break,
            }
        }
        self.call(target, &Step::Tick);
    }

    fn restore(&mut self, at: Millis) {
        self.journals();
        let shown = json!({"op": "restore", "at": at});
        let ours = self.rust.get("snapshot").cloned().unwrap_or_default();
        let theirs = self.javascript.get("snapshot").cloned().unwrap_or_default();
        let op = json!({"op": "restore", "at": at, "snapshot": ours});
        let javascript = self.step(&op, &shown);
        self.engine = Engine::new(
            self.settings.clone(),
            self.phrases.clone(),
            self.format.clone(),
        );
        self.engine.restore(&theirs, at);
        let rust = self.observe(at);
        self.tally.add("cross restores");
        self.settle(&shown, javascript, rust, at);
    }

    fn journals(&self) {
        let shown = json!({"op": "journal"});
        let place = self.place;
        let javascript = self
            .js
            .call("__drive.journal", &[])
            .unwrap_or_else(|message| place.threw(&shown, &message));
        let rust = json!(self.engine.journal());
        if let Some(path) = difference(&javascript, &rust) {
            place.differ(&shown, &path);
        }
    }
}

fn start_world() -> World {
    World {
        at: T0,
        quiet: false,
        discreet: false,
        sick: false,
    }
}

fn play(place: Place, draw: &mut Draw) -> Tally {
    let mut duel = Duel::start(place);
    let mut world = start_world();
    duel.call(T0, &Step::Tick);
    for round in 0..MOVES {
        duel.place.round = round;
        let (target, moves) = draw_moves(draw, &world);
        duel.advance(world.at, target);
        world.at = target;
        for chosen in moves {
            match chosen {
                Move::Call(at, step) => {
                    duel.call(at, &step);
                    world.follow(&step);
                }
                Move::Restore(at) => {
                    duel.restore(at);
                    world.at = at;
                }
            }
        }
    }
    duel.place.round = MOVES;
    let forgotten = duel.settings.forgotten_ms;
    duel.advance(world.at, world.at + forgotten + forgotten);
    duel.journals();
    duel.tally
}

fn some_hook(draw: &mut Draw, world: &World) -> Step {
    loop {
        let (_, moves) = draw_moves(draw, world);
        for chosen in moves {
            if let Move::Call(_, step @ Step::Hook(_)) = chosen {
                return step;
            }
        }
    }
}

#[test]
fn the_engines_agree_on_random_event_sequences() {
    let run = Run::from_environment(SEED, SEQUENCES);
    let mut draw = Draw::new(run.seed);
    let mut tally = Tally::default();
    for sequence in 0..run.cases {
        let place = Place {
            name: AGREE,
            run,
            sequence,
            round: 0,
        };
        tally.merge(play(place, &mut draw));
    }
    tally.report();
    if run.cases >= SEQUENCES {
        tally.check();
    }
}

#[test]
#[should_panic(expected = "the engines differ")]
fn the_engine_comparison_sees_a_difference() {
    let run = Run {
        seed: SEED,
        cases: 1,
    };
    let mut duel = Duel::start(Place {
        name: DIFFER,
        run,
        sequence: 0,
        round: 0,
    });
    duel.call(T0, &Step::Tick);
    let extra = some_hook(&mut Draw::new(run.seed), &start_world());
    extra.apply(&mut duel.engine, T0);
    duel.call(T0 + Millis(1), &Step::Tick);
}
