mod constants;
mod hops;

use pacha_core::brain::{Brain, Input};
use pacha_core::host::Host;
use pacha_core::memory::{Memory, T0};
use pacha_core::time::Millis;
use pacha_oracle::brain::{JsBrain, calls_of, utc_offset};
use pacha_oracle::desk::{Calls, VERSION, default_world, log_lines, paths};
use pacha_oracle::difference;
use serde_json::{Map, Value, json};

const ROUNDS: usize = 2_000;

struct RustSide {
    brain: Brain<Memory>,
    board: Option<Value>,
}

impl RustSide {
    fn start(world: Memory, now: Millis) -> RustSide {
        RustSide {
            brain: Brain::start(world, paths(), VERSION, now),
            board: None,
        }
    }
}

fn advance_js(brain: &mut JsBrain, to: Millis) {
    for _ in 0..ROUNDS {
        let Some(at) = brain.next_alarm().map(|at| Millis::from_f64(at.ceil())) else {
            break;
        };
        if at > to {
            break;
        }
        let now = at.max(brain.world().time());
        brain.ring(now);
    }
    brain.world_mut().set_time(to);
}

fn advance_rust(brain: &mut Brain<Memory>, to: Millis) {
    for _ in 0..ROUNDS {
        let Some(at) = brain.next_deadline() else {
            break;
        };
        if at > to {
            break;
        }
        let now = at.max(brain.host().time());
        brain.host_mut().set_time(now);
        brain.handle(Input::Timer, now);
    }
    brain.host_mut().set_time(to);
}

fn observation(
    world: &Memory,
    calls: &Calls,
    board: Option<&Value>,
    deadline: Option<Millis>,
    probe: &Value,
) -> Value {
    let files: Map<String, Value> = world
        .files()
        .into_iter()
        .map(|(path, text)| (path, Value::String(text)))
        .collect();
    json!({
        "files": files,
        "views": calls.views,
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
    let deadline = brain.next_alarm().map(|at| Millis::from_f64(at.ceil()));
    let now = brain.world().time();
    let probe = brain.send("probe", json!([]), now).unwrap();
    let board = brain.board();
    let world = brain.world();
    observation(&world, &calls, board.as_ref(), deadline, &probe)
}

#[expect(
    clippy::unwrap_used,
    reason = "a probe that does not serialize is a mistake in the test"
)]
fn observe_rust(side: &mut RustSide) -> Value {
    let brain = &mut side.brain;
    let outputs = std::iter::from_fn(|| brain.poll_output()).collect();
    let calls = calls_of(outputs);
    let update = calls.views.iter().rev().find(|call| call[0] == "update");
    if let Some(update) = update {
        side.board = Some(update[1].clone());
    }
    let probe = serde_json::to_value(brain.probe()).unwrap();
    let deadline = brain.next_deadline();
    observation(brain.host(), &calls, side.board.as_ref(), deadline, &probe)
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

#[test]
fn the_javascript_brain_starts_on_the_memory_world() {
    let mut brain = JsBrain::new(default_world(T0));
    brain.start(&paths(), VERSION, T0).unwrap();
    let calls = brain.take_calls();
    let created: Vec<&Value> = calls
        .views
        .iter()
        .filter(|call| call[0] == "create")
        .collect();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0][1]["safe"], json!(false));
    assert_eq!(created[0][1]["settings"]["size"], json!(128));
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
    assert!(started["board"].is_object());
    let later = T0 + Millis(10_000);
    advance_js(&mut javascript, later);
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
    assert_eq!(stopped["board"], ten["board"]);
}
