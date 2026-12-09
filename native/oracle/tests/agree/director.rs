mod floors;
mod reading;

use crate::place::{Counts, Place};
use crate::scenes::{Act, Mode, Opening, Stage, draw_offset, draw_opening, draw_round};
use crate::track::{Track, commands};
use floors::FLOORS;
use pacha_core::director::{Director, DirectorSettings, Gesture, Scene};
use pacha_core::engine::{Mood, SessionState};
use pacha_core::js;
use pacha_oracle::{Draw, Js, Run, case_seed, difference, guarded};
use reading::{Moment, Reading, Seen};
use serde_json::{Map, Value, json};

const DIRECTOR_SEED: u32 = 131;

const SEQUENCES: usize = 60;

const ROUNDS: usize = 150;

const WAKEUPS: usize = 2_000;

const EARLY: u32 = 5;

const T0: f64 = 1_800_000_000_000.0;

const AGREE: &str = "the_directors_agree_on_random_sequences";

const DIFFER: &str = "the_director_comparison_sees_a_difference";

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
            cat = new director.Director({settings, seed, safe});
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
    fn start(place: Place, opening: &Opening) -> Duel {
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER).and_then(|_| js.eval(TELL)) {
            place.threw(&json!({"call": "driver"}), &message);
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
        let settings = DirectorSettings::read(&opening.settings);
        let (director, rust) = guarded(|| {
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
        self.reading.read(&mut self.counts, &seen);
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
            at = js::max(at, deadline + offset);
            self.step(at, &Act::Tick, Moment::Wakeup(offset));
            wakeups += 1;
        }
        at = js::max(at, target);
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

fn play(mut duel: Duel, draw: &mut Draw, opening: &Opening) -> Counts {
    let mut stage = Stage::default();
    if opening.safe {
        duel.counts.add("safe");
    }
    let mut at = T0;
    for round in 0..ROUNDS {
        duel.place.round = round;
        let (gap, acts) = draw_round(draw, opening, &mut stage, &duel.track);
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

fn finish(counts: &Counts, name: &str, run: Run, seed: u32, floors: &[(&str, u64)]) {
    counts.report(name);
    if run.covers(seed, SEQUENCES) {
        counts.check(floors);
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
    let run = Run::from_environment(DIRECTOR_SEED, SEQUENCES);
    let mut counts = Counts::default();
    for sequence in run.indexes() {
        let place = Place {
            name: AGREE,
            what: "director",
            run,
            sequence,
            round: 0,
        };
        let mut draw = Draw::new(case_seed(run.seed, sequence));
        let opening = draw_opening(&mut draw);
        let duel = Duel::start(place, &opening);
        counts.merge(play(duel, &mut draw, &opening));
    }
    finish(&counts, AGREE, run, DIRECTOR_SEED, FLOORS);
}

#[test]
#[should_panic(expected = "the directors differ")]
fn the_director_comparison_sees_a_difference() {
    let run = Run {
        seed: DIRECTOR_SEED,
        cases: 1,
        case: None,
    };
    let place = Place {
        name: DIFFER,
        what: "director",
        run,
        sequence: 0,
        round: 0,
    };
    let mut duel = Duel::start(place, &lively_opening());
    duel.call(T0, &Act::View(working()));
    duel.director.gesture(Gesture::Pet, T0);
    duel.call(T0 + 1.0, &Act::Tick);
}

#[test]
#[should_panic(
    expected = "the JavaScript director moved before its deadline in sequence 3 of seed 131, move 9\n  step: {\"call\":\"tick\",\"at\":1.5}\n  commands: [{\"type\":\"play\",\"name\":\"blink\"}]\n  deadline before: 2, after: 2000\n  replay:"
)]
fn an_early_move_names_its_commands_and_both_deadlines() {
    let place = Place {
        name: AGREE,
        what: "director",
        run: Run {
            seed: DIRECTOR_SEED,
            cases: SEQUENCES,
            case: None,
        },
        sequence: 3,
        round: 9,
    };
    place.moved_early(
        &Act::Tick.javascript(1.5),
        &json!([{"type": "play", "name": "blink"}]),
        2.0,
        &json!(2000),
    );
}
