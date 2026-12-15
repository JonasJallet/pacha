mod minimums;
mod odd;
mod plants;
mod reading;

use crate::place::{Counts, Place, Replay};
use crate::scenes::{Act, Mode, Opening, Stage, draw_offset, draw_opening, draw_round};
use crate::track::{Track, commands};
use minimums::{MINIMUMS, ODD_MINIMUMS};
use pacha_core::director::{Director, DirectorSettings, Gesture, Scene};
use pacha_core::engine::{Mood, SessionState};
use pacha_core::js;
use pacha_oracle::{Draw, Js, Run, case_seed, difference, guarded};
use plants::PLANTS;
use reading::{Moment, Reading, Seen};
use serde_json::{Map, Value, json};

const DIRECTOR_SEED: u32 = 131;

const SEQUENCES: usize = 60;

const ODD_SEED: u32 = 141;

const ODD_SEQUENCES: usize = 40;

const ROUNDS: usize = 150;

const WAKEUPS: usize = 2_000;

const EARLY: u32 = 5;

const T0: f64 = 1_800_000_000_000.0;

const AGREE: &str = "the_directors_agree_on_random_sequences";

const ODD: &str = "the_directors_agree_on_odd_fields_and_settings";

const DIFFER: &str = "the_director_comparison_sees_a_difference";

const PLANTED: &str = "the_director_comparison_sees_each_planted_bug";

const DIFFERENCE: &str = "the directors differ";

const DRIVER: &str = r"
globalThis.__direct = (() => {
    let cat = null;
    const observe = () => ({
        commands: cat.drain(), deadline: cat.nextDeadline(), attitude: cat.attitude,
        yarning: cat.yarning, catches: cat.catches,
    });
    const calls = {
        view: act => cat.view(act.state, act.at),
        bubble: act => cat.bubble(act.effect, act.at),
        bubbleGone: act => cat.bubbleGone(act.id, act.at),
        play: act => cat.play(act.on, act.at, act.field),
        yarn: act => cat.yarn(act.on, act.at, act.field),
        pointer: act => cat.pointer(act.x, act.y, act.at),
        carry: act => cat.carry(act.on, act.at),
        gesture: act => cat.gesture(act.type, act.at),
        configure: act => cat.configure(act.settings, act.at),
        tick: act => cat.tick(act.at),
    };
    return {
        start(settings, seed, safe) {
            Math.random = () => { throw new Error('the director drew from Math.random'); };
            Date.now = () => { throw new Error('the director read the clock'); };
            cat = new director.Director({settings: __revive(settings), seed, safe});
            return observe();
        },
        step(act) {
            const revived = __revive(act);
            calls[revived.call](revived);
            return observe();
        },
    };
})();
";

const TELL: &str = r"
globalThis.__tell = {
    sound: effect => director.soundFor(__revive(effect)),
    settings: settings => new director.Director({settings: __revive(settings)})._settings,
};
";

struct Duel {
    place: Place,
    js: Js,
    director: Director,
    javascript: Value,
    counts: Counts,
    reading: Reading,
    track: Track,
}

impl Duel {
    fn start(place: Place, opening: &Opening, plant: Option<&str>) -> Duel {
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER).and_then(|_| js.eval(TELL)) {
            place.threw(&json!({"call": "driver"}), &message);
        }
        if let Some(plant) = plant
            && let Err(message) = js.eval(plant)
        {
            place.threw(&json!({"call": "plant"}), &message);
        }
        let told = tell(
            &js,
            place,
            "__tell.settings",
            &Value::Object(opening.settings.clone()),
        );
        let shown = json!({"call": "start", "seed": opening.seed, "safe": opening.safe});
        let arguments = [
            Value::Object(opening.settings.clone()),
            json!(opening.seed),
            json!(opening.safe),
        ];
        let javascript = js
            .call("__direct.start", &arguments)
            .unwrap_or_else(|message| place.threw(&shown, &message));
        let (director, rust) = guarded(|| {
            let settings = DirectorSettings::read(&opening.settings);
            let mut director = Director::new(settings, opening.seed, opening.safe);
            let rust = observe(&mut director);
            (director, rust)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        if let Some(path) = difference(&javascript, &rust) {
            place.differ(&shown, &path);
        }
        Duel {
            place,
            js,
            director,
            javascript,
            counts: Counts::default(),
            reading: Reading::new(opening, &told),
            track: Track::default(),
        }
    }

    fn call(&mut self, at: f64, act: &Act) {
        self.step(at, act, Moment::Call);
    }

    fn step(&mut self, at: f64, act: &Act, moment: Moment) {
        let shown = act.javascript(at);
        let place = self.place;
        let javascript = self
            .js
            .call("__direct.step", std::slice::from_ref(&shown))
            .unwrap_or_else(|message| place.threw(&shown, &message));
        let rust = guarded(|| {
            act.apply(&mut self.director, at);
            observe(&mut self.director)
        })
        .unwrap_or_else(|message| place.panicked(&shown, &message));
        if let Some(path) = difference(&javascript, &rust) {
            place.differ(&shown, &path);
        }
        let told = match act {
            Act::Bubble(_, effect) => tell(&self.js, place, "__tell.sound", effect),
            Act::Configure(settings) => tell(
                &self.js,
                place,
                "__tell.settings",
                &Value::Object(settings.clone()),
            ),
            _ => Value::Null,
        };
        let before = std::mem::replace(&mut self.javascript, javascript);
        let track = self.track.clone();
        self.track.observe(at, act, &self.javascript);
        let seen = Seen {
            at,
            act,
            moment,
            before: &before,
            after: &self.javascript,
            track: &track,
            then: &self.track,
            told: &told,
        };
        self.place.guard(
            || json!({"call": "reading", "step": shown}),
            || self.reading.read(&mut self.counts, &seen),
        );
        odd::read(&mut self.counts, &seen);
    }

    fn deadline(&self) -> Option<f64> {
        self.javascript.get("deadline").and_then(Value::as_f64)
    }

    fn advance(&mut self, draw: &mut Draw, from: f64, target: f64) -> f64 {
        let mut at = from;
        let mut wakeups = 0;
        while let Some(deadline) = self.deadline().filter(|deadline| *deadline <= target) {
            if wakeups == WAKEUPS {
                self.place
                    .stuck(&Act::Tick.javascript(deadline), WAKEUPS, &target);
            }
            if draw.chance(EARLY) && deadline - 0.5 > at {
                at = deadline - 0.5;
                self.step(at, &Act::Tick, Moment::Early);
                if commands(&self.javascript).next().is_some() || self.deadline() != Some(deadline)
                {
                    let observed = |key: &str| self.javascript.get(key).unwrap_or(&Value::Null);
                    self.place.moved_early(
                        &Act::Tick.javascript(at),
                        observed("commands"),
                        deadline,
                        observed("deadline"),
                    );
                }
            }
            let offset = draw_offset(draw);
            at = self.place.guard(
                || json!({"call": "wakeupAt", "at": at, "deadline": deadline, "offset": offset}),
                || js::max(at, deadline + offset),
            );
            self.step(at, &Act::Tick, Moment::Wakeup(offset));
            wakeups += 1;
        }
        at = self.place.guard(
            || json!({"call": "advanceTo", "at": at, "target": target}),
            || js::max(at, target),
        );
        self.call(at, &Act::Tick);
        at
    }
}

fn tell(js: &Js, place: Place, path: &str, argument: &Value) -> Value {
    js.call(path, std::slice::from_ref(argument))
        .unwrap_or_else(|message| {
            place.threw(&json!({"call": path, "argument": argument}), &message)
        })
}

fn observe(director: &mut Director) -> Value {
    json!({
        "commands": director.drain(),
        "deadline": director.next_deadline().map_or(Value::Null, js::number),
        "attitude": director.attitude(),
        "yarning": director.yarning(),
        "catches": director.catches(),
    })
}

fn play(mut duel: Duel, draw: &mut Draw, opening: &Opening, odd: bool) -> Counts {
    let mut stage = Stage::default();
    if opening.safe {
        duel.counts.add("safe");
    }
    let mut at = T0;
    for round in 0..ROUNDS {
        duel.place.round = round;
        let (gap, acts) = duel.place.guard(
            || json!({"call": "drawRound"}),
            || draw_round(draw, opening, &mut stage, &duel.track, odd),
        );
        at = duel.advance(draw, at, at + gap);
        for act in &acts {
            duel.call(at, act);
        }
    }
    for _ in 0..stage.waited {
        duel.counts.add("waited for landing");
    }
    duel.counts
}

fn place_of(name: &'static str, run: Run, index: usize, replay: Replay) -> Place {
    Place {
        name,
        what: "director",
        run,
        sequence: index,
        round: 0,
        replay,
    }
}

fn sequence(place: Place, odd: bool, plant: Option<&str>) -> Counts {
    let mut draw = Draw::new(case_seed(place.run.seed, place.sequence));
    let opening = place.guard(
        || json!({"call": "drawOpening"}),
        || draw_opening(&mut draw, odd),
    );
    let duel = Duel::start(place, &opening, plant);
    play(duel, &mut draw, &opening, odd)
}

fn agree_on(name: &'static str, seed: u32, sequences: usize, odd: bool, minimums: &[(&str, u64)]) {
    let run = Run::from_environment(seed, sequences);
    let mut counts = Counts::default();
    for index in run.indexes() {
        counts.merge(sequence(
            place_of(name, run, index, Replay::Case),
            odd,
            None,
        ));
    }
    counts.report(name);
    if run.covers(seed, sequences) {
        counts.check(minimums);
    }
}

fn lively_opening() -> Opening {
    let mut settings = Map::new();
    settings.insert("life".to_owned(), json!("lively"));
    Opening {
        settings,
        seed: 7,
        safe: false,
        mode: Mode::Life,
    }
}

fn working() -> Scene {
    Scene {
        sessions: vec![SessionState::Busy],
        badge: false,
        mood: Mood::Calm,
        sick: false,
    }
}

#[test]
fn the_directors_agree_on_random_sequences() {
    agree_on(AGREE, DIRECTOR_SEED, SEQUENCES, false, MINIMUMS);
}

#[test]
fn the_directors_agree_on_odd_fields_and_settings() {
    agree_on(ODD, ODD_SEED, ODD_SEQUENCES, true, ODD_MINIMUMS);
}

#[test]
fn the_director_comparison_sees_each_planted_bug() {
    let run = Run {
        seed: DIRECTOR_SEED,
        cases: SEQUENCES,
        case: None,
    };
    for &(name, plant) in PLANTS {
        let outcome = guarded(|| {
            for index in run.indexes() {
                sequence(
                    place_of(PLANTED, run, index, Replay::WholeRun),
                    false,
                    Some(plant),
                );
            }
        });
        match outcome {
            Ok(()) => panic!("the oracle missed the planted bug: {name}"),
            Err(message) if message.contains(DIFFERENCE) => {
                let seen = message.lines().next().unwrap_or_default();
                eprintln!("{PLANTED}: {name}: {seen}");
            }
            Err(message) => panic!("the planted bug {name} did not end in a difference: {message}"),
        }
    }
}

#[test]
#[should_panic(expected = "the directors differ")]
fn the_director_comparison_sees_a_difference() {
    let run = Run {
        seed: DIRECTOR_SEED,
        cases: 1,
        case: None,
    };
    let place = place_of(DIFFER, run, 0, Replay::WholeRun);
    let mut duel = Duel::start(place, &lively_opening(), None);
    duel.call(T0, &Act::View(working()));
    duel.director.gesture(Gesture::Pet, T0);
    duel.call(T0 + 1.0, &Act::Tick);
}

#[test]
#[should_panic(
    expected = "the JavaScript director moved before its deadline in sequence 3 of seed 131, move 9\n  step: {\"call\":\"tick\",\"at\":1.5}\n  commands: [{\"type\":\"play\",\"name\":\"blink\"}]\n  deadline before: 2, after: 2000\n  replay:"
)]
fn an_early_move_names_its_commands_and_both_deadlines() {
    let run = Run {
        seed: DIRECTOR_SEED,
        cases: SEQUENCES,
        case: None,
    };
    let place = Place {
        round: 9,
        ..place_of(AGREE, run, 3, Replay::Case)
    };
    place.moved_early(
        &Act::Tick.javascript(1.5),
        &json!([{"type": "play", "name": "blink"}]),
        2.0,
        &json!(2000),
    );
}
