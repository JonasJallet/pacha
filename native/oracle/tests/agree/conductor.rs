mod boot;
mod constants;
mod downgrade;
mod hops;
mod minimums;
mod moves;
mod plants;
mod play;
mod state;
mod tally;
mod texts;
mod world;

use crate::place::{Counts, Place, Replay};
use boot::Boot;
use minimums::{DAY_MINIMUMS, START_MINIMUMS};
use moves::{Move, between, draw_move, durable};
use pacha_core::brain::{Brain, Input, Output};
use pacha_core::host::Host;
use pacha_core::memory::{Memory, T0};
use pacha_core::time::Millis;
use pacha_oracle::brain::{JsBrain, calls_of, utc_offset};
use pacha_oracle::desk::{Calls, VERSION, default_world, log_lines, paths};
use pacha_oracle::{Draw, Run, case_seed, difference, guarded};
use plants::PLANTS;
use play::{play_js, play_rust, touch};
use serde_json::{Map, Value, json};
use state::State;
use std::cell::Cell;
use tally::{Tally, report};

const ROUNDS: usize = 2_000;
const REST: usize = 50;
const STARTS: &str = "the_brains_agree_on_random_starts";
const DAYS: &str = "the_brains_agree_on_random_days";
const START_SEED: u32 = 4401;
const START_CASES: usize = 50;
const START_MOVES: u32 = 40;
const DAY_SEED: u32 = 4402;
const DAY_CASES: usize = 40;
const DAY_MOVES: u32 = 120;
const PLANTED: &str = "the_oracle_sees_each_planted_conductor_bug";
const DIFFERENCE: &str = "the brains differ";
const WINDOW: usize = 120;

thread_local! {
    static PLANT: Cell<Option<&'static str>> = const { Cell::new(None) };
}

const CAPTURE: &str = r"(() => {
    const start = Conductor.prototype.start;
    Conductor.prototype.start = function (...args) {
        globalThis.__conductor = this;
        return start.apply(this, args);
    };
    return null;
})()";

const PEEK: &str = r"(() => {
    const scheduler = globalThis.__conductor?.scheduler;
    if (!scheduler)
        return null;
    const due = [...scheduler._tasks].filter(([, task]) => task.time <= NOW).map(([key]) => key);
    return [scheduler.wakeups, due.includes('engine') && due.some(key => key.startsWith('status:'))];
})()";

#[derive(Debug, Default, Clone, Copy)]
struct Rings {
    paired: u64,
    status_with_engine: u64,
    stuck: bool,
}

#[derive(Default)]
struct Instant {
    at: Option<Millis>,
    table: bool,
    other: bool,
    both: bool,
}

impl Instant {
    fn saw(&mut self, before: u64, after: u64) {
        if after > before {
            self.table = true;
        } else {
            self.other = true;
        }
    }
}

impl Rings {
    fn and(self, other: Rings) -> Rings {
        Rings {
            paired: self.paired.saturating_add(other.paired),
            status_with_engine: self
                .status_with_engine
                .saturating_add(other.status_with_engine),
            stuck: self.stuck || other.stuck,
        }
    }

    fn close(&mut self, instant: &Instant) {
        if instant.table && instant.other {
            self.paired = self.paired.saturating_add(1);
        }
        if instant.both {
            self.status_with_engine = self.status_with_engine.saturating_add(1);
        }
    }
}

fn fresh_js(world: Memory) -> Result<JsBrain, String> {
    let brain = JsBrain::new(world);
    if let Some(plant) = PLANT.get() {
        brain.eval(plant)?;
    }
    brain.eval(CAPTURE)?;
    Ok(brain)
}

fn peek(brain: &JsBrain, now: Millis) -> Result<(u64, bool), String> {
    let seen = brain.eval(&PEEK.replace("NOW", &now.0.to_string()))?;
    let wakeups = seen.get(0).and_then(Value::as_u64).unwrap_or(0);
    Ok((wakeups, seen.get(1) == Some(&Value::Bool(true))))
}

fn js_due(brain: &JsBrain) -> Option<Millis> {
    brain.next_alarm().map(|at| Millis::from_f64(at.ceil()))
}

fn ring_js(brain: &mut JsBrain, to: Millis, limit: usize) -> Result<Rings, String> {
    let mut rings = Rings::default();
    let mut instant = Instant::default();
    let mut last: Option<u64> = None;
    for _ in 0..limit {
        let Some(at) = js_due(brain).filter(|at| *at <= to) else {
            break;
        };
        let now = at.max(brain.world().time());
        let (wakeups, both) = peek(brain, now)?;
        if let Some(before) = last.take() {
            instant.saw(before, wakeups);
        }
        if instant.at != Some(now) {
            rings.close(&instant);
            instant = Instant {
                at: Some(now),
                ..Instant::default()
            };
        }
        instant.both |= both;
        brain.ring(now);
        last = Some(wakeups);
    }
    if let Some(before) = last {
        let (wakeups, _) = peek(brain, brain.world().time())?;
        instant.saw(before, wakeups);
    }
    rings.close(&instant);
    rings.stuck = js_due(brain).is_some_and(|at| at <= to);
    Ok(rings)
}

fn rest_js(brain: &mut JsBrain, now: Millis) -> Result<Rings, String> {
    ring_js(brain, now, REST)
}

fn ring_rust(brain: &mut Brain<Memory>, to: Millis, limit: usize) -> bool {
    for _ in 0..limit {
        let Some(at) = brain.next_deadline().filter(|at| *at <= to) else {
            return false;
        };
        let now = at.max(brain.host().time());
        brain.host_mut().set_time(now);
        brain.handle(Input::Timer, now);
    }
    brain.next_deadline().is_some_and(|at| at <= to)
}

fn rest_rust(brain: &mut Brain<Memory>, now: Millis) -> bool {
    ring_rust(brain, now, REST)
}

struct RustSide {
    brain: Brain<Memory>,
    board: Option<Value>,
    moved: Vec<Output>,
}

impl RustSide {
    fn start(world: Memory, now: Millis) -> RustSide {
        RustSide {
            brain: Brain::start(world, paths(), VERSION, now),
            board: None,
            moved: Vec::new(),
        }
    }
}

fn advance_js(brain: &mut JsBrain, to: Millis) -> Result<Rings, String> {
    let rings = ring_js(brain, to, ROUNDS)?;
    brain.world_mut().set_time(to);
    Ok(rings)
}

fn advance_rust(brain: &mut Brain<Memory>, to: Millis) -> bool {
    let stuck = ring_rust(brain, to, ROUNDS);
    brain.host_mut().set_time(to);
    stuck
}

fn observation(
    world: &Memory,
    calls: &Calls,
    board: Option<&Value>,
    deadline: Option<Millis>,
    probe: &Value,
    settings: &Value,
) -> Value {
    let files: Map<String, Value> = world
        .files()
        .into_iter()
        .map(|(path, text)| (path, Value::String(text)))
        .collect();
    json!({
        "files": files,
        "views": calls.views,
        "settings": settings,
        "board": board,
        "cat": calls.cat,
        "stopped": calls.stopped,
        "logs": log_lines(world.logs()),
        "deadline": deadline,
        "probe": probe,
        "reads": world.reads(),
        "setupChecks": world.setup_checks(),
        "hookups": world.hookups(),
        "watched": world.watched(),
    })
}

#[expect(
    clippy::unwrap_used,
    reason = "a probe the JavaScript brain refuses is a mistake in the test"
)]
fn observe_js(brain: &mut JsBrain) -> Value {
    let calls = brain.take_calls();
    let settings = brain.take_settings().unwrap_or(Value::Null);
    let deadline = brain.next_alarm().map(|at| Millis::from_f64(at.ceil()));
    let now = brain.world().time();
    let probe = brain.send("probe", json!([]), now).unwrap();
    let board = brain.board();
    let world = brain.world();
    observation(&world, &calls, board.as_ref(), deadline, &probe, &settings)
}

#[expect(
    clippy::unwrap_used,
    reason = "a probe that does not serialize is a mistake in the test"
)]
fn observe_rust(side: &mut RustSide) -> Value {
    let brain = &mut side.brain;
    let mut outputs = std::mem::take(&mut side.moved);
    outputs.extend(std::iter::from_fn(|| brain.poll_output()));
    let calls = calls_of(outputs);
    let produced = calls
        .views
        .iter()
        .any(|call| call[0] == "create" || call[0] == "applySettings");
    let settings = if produced {
        json!(brain.settings())
    } else {
        Value::Null
    };
    let update = calls.views.iter().rev().find(|call| call[0] == "update");
    if let Some(update) = update {
        side.board = Some(update[1].clone());
    }
    let probe = serde_json::to_value(brain.probe()).unwrap();
    let deadline = brain.next_deadline();
    observation(
        brain.host(),
        &calls,
        side.board.as_ref(),
        deadline,
        &probe,
        &settings,
    )
}

#[expect(
    clippy::panic,
    reason = "a disagreement ends the test with the first path that differs"
)]
fn agree_at(javascript: &mut JsBrain, rust: &mut RustSide, moment: &str) -> Value {
    let seen = observe_js(javascript);
    if let Some(path) = difference(&seen, &observe_rust(rust)) {
        panic!("the brains differ {moment}: {path}");
    }
    seen
}

fn index(round: u32) -> usize {
    usize::try_from(round).unwrap_or(usize::MAX)
}

fn detail(shown: &Value, javascript: &Value, rust: &Value, path: &str) -> Value {
    let key = path
        .trim_start_matches("$.")
        .split(['.', '[', '\n'])
        .next()
        .unwrap_or_default();
    let side = |observation: &Value| observation.get(key).cloned().unwrap_or(Value::Null);
    let (mut left, mut right) = (side(javascript), side(rust));
    if let (Value::Object(left), Value::Object(right)) = (&mut left, &mut right) {
        let same: Vec<String> = left
            .iter()
            .filter(|(name, value)| right.get(name.as_str()) == Some(*value))
            .map(|(name, _)| name.clone())
            .collect();
        for name in same {
            left.remove(&name);
            right.remove(&name);
        }
    }
    json!({"step": shown, "key": key, "javascript": left, "rust": right})
}

struct Duel {
    place: Place,
    javascript: JsBrain,
    rust: RustSide,
    state: State,
    tally: Tally,
    seen: Value,
}

impl Duel {
    fn start(place: Place, world: Memory, now: Millis) -> Duel {
        let shown = json!({"move": "start", "at": now.0});
        let boot = Boot::of(&world, now);
        let mut javascript =
            fresh_js(world.clone()).unwrap_or_else(|error| place.threw(&shown, &error));
        javascript
            .start(&paths(), VERSION, now)
            .unwrap_or_else(|error| place.threw(&shown, &error));
        let mut rust = place.guard(|| shown.clone(), || RustSide::start(world, now));
        let rings =
            rest_js(&mut javascript, now).unwrap_or_else(|error| place.threw(&shown, &error));
        let stuck = place.guard(|| shown.clone(), || rest_rust(&mut rust.brain, now));
        if rings.stuck || stuck {
            place.stuck(&shown, REST, &now.0);
        }
        let mut duel = Duel {
            place,
            javascript,
            rust,
            state: State::new(now),
            tally: Tally::default(),
            seen: Value::Null,
        };
        let after = duel.agree(&shown);
        duel.tally.started(&boot, &Value::Null, &after);
        duel.state.observe(&after);
        duel.seen = after;
        duel
    }

    fn agree(&mut self, shown: &Value) -> Value {
        let place = self.place;
        let seen = observe_js(&mut self.javascript);
        let rust = place.guard(|| shown.clone(), || observe_rust(&mut self.rust));
        if let Some(path) = difference(&seen, &rust) {
            place.differ(&detail(shown, &seen, &rust, &path), &path);
        }
        rust
    }

    fn play(&mut self, mv: &Move) {
        let now = self.state.now;
        let shown = mv.shown();
        let place = self.place;
        let starting = matches!(mv, Move::Start(_));
        let boot = starting.then(|| {
            let mut preview = self.rust.brain.host().clone();
            touch(&mut preview, mv, now);
            Boot::of(&preview, now)
        });
        let rings = play_js(&mut self.javascript, mv, now)
            .unwrap_or_else(|error| place.threw(&shown, &error));
        let stuck = place.guard(|| shown.clone(), || play_rust(&mut self.rust, mv, now));
        if starting {
            self.rust.board = None;
        }
        if rings.stuck || stuck {
            let limit = if matches!(mv, Move::Advance(_)) {
                ROUNDS
            } else {
                REST
            };
            place.stuck(&shown, limit, &mv.time_after(now).0);
        }
        let moved = calls_of(self.rust.moved.clone()).cat;
        let after = self.agree(&shown);
        if let Some(boot) = &boot {
            self.tally.started(boot, &self.seen, &after);
        }
        self.tally
            .note(mv, &self.state, &self.seen, &after, rings, &moved);
        self.state.follow(mv, &after);
        self.seen = after;
    }

    fn restart(&mut self, draw: &mut Draw) {
        self.tally.add("case: restarts");
        self.play(&Move::Stop);
        let edits = between(draw, &self.state, self.rust.brain.host());
        self.play(&Move::Start(edits));
    }

    fn step(&mut self, draw: &mut Draw) {
        let place = self.place;
        let mv = place.guard(
            || json!({"op": "drawMove"}),
            || draw_move(draw, &self.state),
        );
        self.play(&mv);
    }

    fn finish(mut self, round: u32) -> Counts {
        self.place.round = index(round);
        self.play(&Move::Stop);
        self.tally.counts()
    }
}

fn starts_case(place: Place, draw: &mut Draw) -> Counts {
    let world = place.guard(|| json!({"op": "drawWorld"}), || world::world(draw, T0));
    let mut duel = Duel::start(place, world, T0);
    duel.tally.add("case: starts");
    let restarts: Vec<u32> = (0..=draw.below(3))
        .map(|_| draw.below(START_MOVES))
        .collect();
    for round in 0..START_MOVES {
        duel.place.round = index(round);
        if restarts.contains(&round) {
            duel.restart(draw);
        } else {
            duel.step(draw);
        }
    }
    duel.finish(START_MOVES)
}

fn days_case(place: Place, draw: &mut Draw) -> Counts {
    let world = place.guard(
        || json!({"op": "drawWorld"}),
        || world::simple_world(draw, T0),
    );
    let mut duel = Duel::start(place, world, T0);
    let fault = draw.chance(25).then(|| {
        let from = 10 + draw.below(50);
        (from, from + 20 + draw.below(41), durable(draw))
    });
    if fault.is_some() {
        duel.tally.add("case: durable fault");
    }
    for round in 0..DAY_MOVES {
        duel.place.round = index(round);
        match fault {
            Some((from, _, rule)) if round == from => {
                duel.state.durable = true;
                duel.play(&Move::Fault(Some(rule)));
            }
            Some((_, until, _)) if round == until => {
                duel.state.durable = false;
                duel.play(&Move::Fault(None));
            }
            _ if !duel.state.alive && draw.chance(50) => {
                duel.tally.add("case: stopped by itself");
                duel.restart(draw);
            }
            _ => duel.step(draw),
        }
    }
    duel.finish(DAY_MOVES)
}

type Case = fn(Place, &mut Draw) -> Counts;

fn pass(name: &'static str, run: Run, replay: Replay, case: Case) -> Counts {
    let mut counts = Counts::default();
    for sequence in run.indexes() {
        let place = Place {
            name,
            what: "brain",
            run,
            sequence,
            round: 0,
            replay,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        counts.merge(case(place, &mut draw));
    }
    counts
}

fn compare(name: &'static str, seed: u32, cases: usize, case: Case, minimums: &[(&str, u64)]) {
    let run = Run::from_environment(seed, cases);
    let counts = pass(name, run, Replay::Case, case);
    report(name, &counts);
    if run.covers(seed, cases) {
        counts.check(minimums);
    }
}

fn first_seen(message: &str) -> String {
    let lines: Vec<&str> = message.lines().map(str::trim).collect();
    let after = |prefix: &str| {
        lines
            .iter()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap_or_default()
    };
    let step: Value = serde_json::from_str(after("step: ")).unwrap_or(Value::Null);
    let (javascript, rust) = (after("JavaScript: "), after("Rust: "));
    let from = javascript
        .chars()
        .zip(rust.chars())
        .take_while(|(left, right)| left == right)
        .count()
        .saturating_sub(WINDOW / 2);
    let window = |text: &str| text.chars().skip(from).take(WINDOW).collect::<String>();
    format!(
        "{} | move {} | first difference: {} | JavaScript: {} | Rust: {}",
        lines.first().unwrap_or(&""),
        step.pointer("/step/move").unwrap_or(&Value::Null),
        after("first difference: "),
        window(javascript),
        window(rust),
    )
}

fn planted_pass() {
    for (seed, cases, case) in [
        (START_SEED, START_CASES, starts_case as Case),
        (DAY_SEED, DAY_CASES, days_case as Case),
    ] {
        let run = Run {
            seed,
            cases,
            case: None,
        };
        pass(PLANTED, run, Replay::WholeRun, case);
    }
}

#[test]
fn the_javascript_brain_starts_on_the_memory_world() {
    let mut brain = JsBrain::new(default_world(T0));
    brain.start(&paths(), VERSION, T0).unwrap();
    let calls = brain.take_calls();
    assert_eq!(
        brain
            .take_settings()
            .map(|settings| settings["size"].clone()),
        Some(json!(128))
    );
    let created: Vec<&Value> = calls
        .views
        .iter()
        .filter(|call| call[0] == "create")
        .collect();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0][1]["safe"], json!(false));
    assert_eq!(created[0][1]["settings"]["height"], json!(130));
    assert_eq!(
        brain.world().text("/state/pacha/starting"),
        Some("1800000000000")
    );
    assert_eq!(
        brain.world().setup_checks(),
        ["/home/.claude/settings.json"]
    );
    assert_eq!(
        brain.send("probe", json!([]), T0).unwrap()["errors"],
        json!(0)
    );
    assert_eq!(brain.world().failures(), Vec::<&str>::new());
    assert_eq!(calls.logs, Vec::<Value>::new());
    brain
        .send("action", json!([{"type": "hookup"}]), T0)
        .unwrap();
    let hookup = (
        "/home/.claude/settings.json".to_owned(),
        "/config/pacha".to_owned(),
    );
    assert_eq!(brain.world().hookups(), [hookup]);
}

#[test]
fn the_javascript_brain_reads_the_clock_offset_of_the_oracle() {
    let brain = JsBrain::new(default_world(T0));
    let readings = [
        (0, 13, 30),
        (3_599_999, 14, 29),
        (3_600_000, 6, 30),
        (5_459_999, 7, 0),
        (7_261_000, 15, 31),
        (-1, 5, 29),
    ];
    for (shift, hours, minutes) in readings {
        let at = T0.0 + shift;
        let read = brain
            .eval(&format!(
                "[new Date({at}).getHours(), new Date({at}).getMinutes()]"
            ))
            .unwrap();
        assert_eq!(read, json!([hours, minutes]), "at T0 + {shift}");
        let local = (at.div_euclid(60_000) + i64::from(utc_offset(Millis(at)))).rem_euclid(1440);
        assert_eq!(
            (local / 60, local % 60),
            (hours, minutes),
            "at T0 + {shift}"
        );
        assert_eq!(brain.world().utc_offset(Millis(at)), utc_offset(Millis(at)));
    }
}

#[test]
fn the_javascript_brain_runs_continuations_in_the_measured_order() {
    let wrong = hops::differences();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn both_brains_agree_on_a_quiet_start() {
    let mut javascript = JsBrain::new(default_world(T0));
    javascript.start(&paths(), VERSION, T0).unwrap();
    let mut rust = RustSide::start(default_world(T0), T0);
    let started = agree_at(&mut javascript, &mut rust, "at the start");
    assert_eq!(started["views"][0][0], json!("create"));
    assert!(started["settings"].is_object());
    assert!(started["board"].is_object());
    let later = T0 + Millis(10_000);
    advance_js(&mut javascript, later).unwrap();
    advance_rust(&mut rust.brain, later);
    let ten = agree_at(&mut javascript, &mut rust, "after ten seconds");
    assert_eq!(ten["files"].get("/state/pacha/starting"), None);
    assert!(ten["files"].get("/run/pacha/state.json").is_some());
    assert_eq!(ten["deadline"], json!(T0.0 + 10_700));
    assert_ne!(ten["views"], json!([]));
    assert!(ten["board"].is_object());
    javascript.send("stop", json!([]), later).unwrap();
    rust.brain.host_mut().set_time(later);
    rust.brain.stop(later);
    let stopped = agree_at(&mut javascript, &mut rust, "after the stop");
    assert_eq!(stopped["stopped"], json!(1));
    assert_eq!(stopped["probe"], json!({"alive": false}));
    assert_eq!(stopped["settings"], Value::Null);
    assert_eq!(stopped["board"], ten["board"]);
}

#[test]
fn the_brains_agree_on_random_starts() {
    compare(STARTS, START_SEED, START_CASES, starts_case, START_MINIMUMS);
}

#[test]
fn the_brains_agree_on_random_days() {
    compare(DAYS, DAY_SEED, DAY_CASES, days_case, DAY_MINIMUMS);
}

#[test]
fn the_oracle_sees_each_planted_conductor_bug() {
    for &(name, plant) in PLANTS {
        PLANT.set(Some(plant));
        let outcome = guarded(planted_pass);
        PLANT.set(None);
        match outcome {
            Ok(()) => panic!("the oracle missed the planted bug: {name}"),
            Err(message) if message.contains(DIFFERENCE) => {
                eprintln!("{PLANTED}: {name}: {}", first_seen(&message));
            }
            Err(message) => panic!("the planted bug {name} did not end in a difference: {message}"),
        }
    }
}
