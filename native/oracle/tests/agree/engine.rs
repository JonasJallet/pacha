mod driver;
mod minimums;
mod tally;

use crate::place::{Counts, Place, Replay};
use crate::settings::{defaults, format, phrases};
use crate::steps::{
    Damage, Library, Move, Plan, Step, T0, Tables, World, draw_moves, draw_wider_moves, draw_world,
    read_format,
};
use driver::DRIVER;
use minimums::{MINIMUMS, WORLD_MINIMUMS};
use pacha_core::engine::{BubbleClose, Engine, Entry};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use pacha_oracle::{Draw, Js, Run, case_seed, difference, guarded};
use serde_json::{Map, Value, json};
use tally::{Scene, Tally};

const SEED: u32 = 111;

const WORLD_SEED: u32 = 121;

const SEQUENCES: usize = 50;

const MOVES: usize = 150;

const WAKEUPS: usize = 300;

const RECENT: usize = 10;

const UNTIMED: u32 = 25;

const AGREE: &str = "the_engines_agree_on_random_event_sequences";

const WORLDS: &str = "the_engines_agree_on_random_worlds";

const DIFFER: &str = "the_engine_comparison_sees_a_difference";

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
    keys: Vec<String>,
    numbered: u64,
}

impl Duel {
    #[expect(
        clippy::expect_used,
        reason = "settings merged from the shipped table that do not read are a mistake in the test"
    )]
    fn start(place: Place, tables: Tables, keys: Vec<String>) -> Duel {
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER) {
            place.threw(&json!({"op": "driver"}), &message);
        }
        let (settings, phrases, format, engine) = guarded(|| {
            let settings = Settings::read(&tables.settings).expect("the drawn settings to read");
            let phrases = Phrases::read(&tables.phrases);
            let format = read_format(&tables.format);
            let engine = Engine::new(settings.clone(), phrases.clone(), format.clone());
            (settings, phrases, format, engine)
        })
        .unwrap_or_else(|message| place.panicked(&json!({"op": "start"}), &message));
        let values = [
            Value::Object(tables.settings),
            Value::Object(tables.phrases),
            Value::Object(tables.format),
        ];
        if let Err(message) = js.call("__drive.start", &values) {
            place.threw(&json!({"op": "start"}), &message);
        }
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
            keys,
            numbered: 0,
        }
    }

    fn call(&mut self, at: Millis, step: &Step) {
        let op = step.javascript(at);
        let brief =
            matches!(step, Step::Configure(..)).then(|| json!({"op": "configure", "at": at}));
        let shown = brief.as_ref().unwrap_or(&op);
        let javascript = self.step(&op, shown);
        let numbered = self.entries_numbered(shown);
        let place = self.place;
        place.guard(
            || json!({"op": "tally", "step": shown}),
            || self.tally.before(step, &self.rust),
        );
        let (rust, entries) = guarded(|| {
            step.apply(&mut self.engine, at);
            if let Step::Configure(settings, phrases, format) = step {
                self.keep(settings.as_ref(), phrases.as_ref(), format.as_ref());
            }
            let rust = self.observe(at);
            (rust, self.fresh(numbered))
        })
        .unwrap_or_else(|message| place.panicked(shown, &message));
        if matches!(step, Step::BeginReplay) {
            self.tally.add("replays");
        }
        self.settle(shown, javascript, rust, at, &entries, true);
    }

    fn keep(
        &mut self,
        settings: Option<&Map<String, Value>>,
        phrases: Option<&Map<String, Value>>,
        format: Option<&Map<String, Value>>,
    ) {
        if let Some(settings) = settings.and_then(Settings::read) {
            self.settings = settings;
        }
        if let Some(phrases) = phrases {
            self.phrases = Phrases::read(phrases);
        }
        if let Some(format) = format {
            self.format = read_format(format);
        }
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

    fn entries_numbered(&self, shown: &Value) -> u64 {
        let place = self.place;
        self.js
            .call("__drive.numbered", &[])
            .unwrap_or_else(|message| place.threw(shown, &message))
            .as_u64()
            .unwrap_or_default()
    }

    fn fresh(&mut self, numbered: u64) -> Vec<Entry> {
        let added = usize::try_from(numbered.saturating_sub(self.numbered)).unwrap_or(usize::MAX);
        self.numbered = numbered;
        let journal = self.engine.journal();
        journal
            .get(journal.len().saturating_sub(added)..)
            .unwrap_or_default()
            .to_vec()
    }

    fn settle(
        &mut self,
        shown: &Value,
        javascript: Value,
        rust: Value,
        at: Millis,
        entries: &[Entry],
        stepped: bool,
    ) {
        if let Some(path) = difference(&javascript, &rust) {
            self.place.differ(shown, &path);
        }
        let scene = Scene {
            at,
            stepped,
            phrases: &self.phrases,
            settings: &self.settings,
            entries,
            keys: &self.keys,
        };
        self.place.guard(
            || json!({"op": "tally", "step": shown}),
            || self.tally.observe(&self.rust, &rust, &scene),
        );
        self.javascript = javascript;
        self.rust = rust;
    }

    fn advance(&mut self, from: Millis, target: Millis) {
        let mut at = from;
        let mut wakeups = 0;
        while let Some(next) = self.next_deadline().filter(|next| *next <= target) {
            if wakeups == WAKEUPS {
                self.place
                    .stuck(&json!({"op": "tick", "at": next}), WAKEUPS, &target.0);
            }
            at = at.max(next);
            self.call(at, &Step::Tick);
            self.tally.add("wakeups");
            wakeups += 1;
        }
        self.call(target, &Step::Tick);
    }

    fn next_deadline(&self) -> Option<Millis> {
        let place = self.place;
        guarded(|| self.engine.next_deadline())
            .unwrap_or_else(|message| place.panicked(&json!({"op": "nextDeadline"}), &message))
    }

    fn fresh_engine(&mut self) {
        self.engine = Engine::new(
            self.settings.clone(),
            self.phrases.clone(),
            self.format.clone(),
        );
        self.tally.fixed_close = false;
        self.tally.replaying = false;
    }

    fn restore(&mut self, at: Millis) {
        self.journals();
        let shown = json!({"op": "restore", "at": at});
        let ours = self.rust.get("snapshot").cloned().unwrap_or_default();
        let theirs = self.javascript.get("snapshot").cloned().unwrap_or_default();
        let op = json!({"op": "restore", "at": at, "snapshot": ours});
        let javascript = self.step(&op, &shown);
        self.numbered = self.entries_numbered(&shown);
        let place = self.place;
        let rust = guarded(|| {
            self.fresh_engine();
            self.engine.restore(&theirs, at);
            self.observe(at)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        self.tally.add("cross restores");
        self.settle(&shown, javascript, rust, at, &[], false);
    }

    fn damaged(&mut self, at: Millis, damages: &[Damage]) {
        self.journals();
        let shown = json!({"op": "restore", "at": at, "damages": format!("{damages:?}")});
        let mut copy = self.javascript.get("snapshot").cloned().unwrap_or_default();
        for damage in damages {
            damage.apply(&mut copy);
        }
        let op = json!({"op": "restore", "at": at, "snapshot": copy});
        let javascript = self.step(&op, &shown);
        self.numbered = self.entries_numbered(&shown);
        let place = self.place;
        let rust = guarded(|| {
            self.fresh_engine();
            if let Some(copy) = op.get("snapshot") {
                self.engine.restore(copy, at);
            }
            self.observe(at)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        self.tally.add("damaged restores");
        self.settle(&shown, javascript, rust, at, &[], false);
    }

    fn journals(&self) {
        let shown = json!({"op": "journal"});
        let place = self.place;
        let javascript = self
            .js
            .call("__drive.journal", &[])
            .unwrap_or_else(|message| place.threw(&shown, &message));
        let rust = guarded(|| json!(self.engine.journal()))
            .unwrap_or_else(|message| place.panicked(&shown, &message));
        if let Some(path) = difference(&javascript, &rust) {
            place.differ(&shown, &path);
        }
    }
}

fn shipped() -> Tables {
    Tables {
        settings: defaults(),
        phrases: phrases(),
        format: format(),
    }
}

fn start_world() -> World {
    World {
        at: T0,
        quiet: false,
        discreet: false,
        sick: false,
        close: BubbleClose::Auto,
    }
}

fn play(
    mut duel: Duel,
    draw: &mut Draw,
    mut pick_moves: impl FnMut(&mut Draw, &World) -> (Millis, Vec<Move>),
) -> Counts {
    let mut world = start_world();
    duel.call(T0, &Step::Tick);
    for round in 0..MOVES {
        duel.place.round = round;
        let (target, moves) = duel
            .place
            .guard(|| json!({"op": "drawMoves"}), || pick_moves(draw, &world));
        duel.advance(world.at, target);
        world.at = target;
        for chosen in moves {
            match chosen {
                Move::Call(at, step) => {
                    duel.call(at, &step);
                    world.follow(&step);
                    world.at = world.at.max(at);
                }
                Move::Restore(at) => {
                    duel.restore(at);
                    world.at = at;
                }
                Move::Damaged(at, damages) => {
                    duel.damaged(at, &damages);
                    world.at = at;
                }
            }
        }
    }
    duel.place.round = MOVES;
    let forgotten = duel.settings.forgotten_ms;
    let end = duel.place.guard(
        || json!({"op": "forgottenEnd", "at": world.at, "forgottenMs": forgotten}),
        || world.at + forgotten + forgotten,
    );
    duel.advance(world.at, end);
    duel.journals();
    duel.tally.counts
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

fn finish(counts: &Counts, name: &str, run: Run, seed: u32, minimums: &[(&str, u64)]) {
    counts.report(name);
    if run.covers(seed, SEQUENCES) {
        counts.check(minimums);
    }
}

#[test]
fn the_engines_agree_on_random_event_sequences() {
    let run = Run::from_environment(SEED, SEQUENCES);
    let library = Library::shipped();
    let mut counts = Counts::default();
    for sequence in run.indexes() {
        let place = Place {
            name: AGREE,
            what: "engine",
            run,
            sequence,
            round: 0,
            replay: Replay::Case,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        let tables = place.guard(|| json!({"op": "shippedTables"}), shipped);
        let duel = Duel::start(place, tables, library.keys().to_vec());
        counts.merge(play(duel, &mut draw, draw_moves));
    }
    finish(&counts, AGREE, run, SEED, MINIMUMS);
}

#[test]
fn the_engines_agree_on_random_worlds() {
    let run = Run::from_environment(WORLD_SEED, SEQUENCES);
    let library = Library::shipped();
    let mut counts = Counts::default();
    for sequence in run.indexes() {
        let place = Place {
            name: WORLDS,
            what: "engine",
            run,
            sequence,
            round: 0,
            replay: Replay::Case,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        let tables = place.guard(
            || json!({"op": "drawWorld"}),
            || draw_world(&mut draw, &library),
        );
        let plan = Plan {
            library: &library,
            untimed: draw.chance(UNTIMED),
        };
        let duel = Duel::start(place, tables, library.keys().to_vec());
        counts.merge(play(duel, &mut draw, |draw, world| {
            draw_wider_moves(draw, world, &plan)
        }));
    }
    finish(&counts, WORLDS, run, WORLD_SEED, WORLD_MINIMUMS);
}

#[test]
#[should_panic(expected = "the engines differ")]
fn the_engine_comparison_sees_a_difference() {
    let run = Run {
        seed: SEED,
        cases: 1,
        case: None,
    };
    let mut duel = Duel::start(
        Place {
            name: DIFFER,
            what: "engine",
            run,
            sequence: 0,
            round: 0,
            replay: Replay::WholeRun,
        },
        shipped(),
        Vec::new(),
    );
    duel.call(T0, &Step::Tick);
    let extra = some_hook(&mut Draw::new(run.seed), &start_world());
    extra.apply(&mut duel.engine, T0);
    duel.call(T0 + Millis(1), &Step::Tick);
}
