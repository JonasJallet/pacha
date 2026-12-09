use crate::place::{Counts, Place};
use crate::scenes::{
    Act, Drawn, Mode, Opening, Stage, commands, draw_offset, draw_opening, draw_round,
};
use pacha_core::director::{
    Cue, Director, DirectorSettings, Field, Gesture, Life, Scene, sound_for,
};
use pacha_core::engine::{Mood, SessionState};
use pacha_core::js;
use pacha_oracle::{Draw, Js, Run, case_seed, difference, guarded};
use serde_json::{Map, Value, json};

const DIRECTOR_SEED: u32 = 131;

const SEQUENCES: usize = 60;

const ROUNDS: usize = 150;

const WAKEUPS: usize = 2_000;

const EARLY: u32 = 5;

const T0: f64 = 1_800_000_000_000.0;

const AGREE: &str = "the_directors_agree_on_random_sequences";

const DIFFER: &str = "the_director_comparison_sees_a_difference";

const IDLE_MOVES: &[&str] = &[
    "blink",
    "tailSwish",
    "earTwitch",
    "earTwitchL",
    "look",
    "headTilt",
    "snooze",
    "droop",
    "sway",
];

const MEOWS: &[&str] = &["meow", "meowLong", "meowDouble", "meowSad"];

const FLOORS: &[(&str, u64)] = &[
    ("attitude call", 45),
    ("attitude error", 12),
    ("attitude held", 150),
    ("attitude insist", 51),
    ("attitude joy", 40),
    ("attitude lament", 75),
    ("attitude landed", 142),
    ("attitude party", 45),
    ("attitude play", 256),
    ("attitude pleased", 11),
    ("attitude purr", 68),
    ("attitude purrAsleep", 14),
    ("attitude scream", 62),
    ("attitude sick", 67),
    ("attitude sleep", 44),
    ("attitude speak", 163),
    ("attitude waiting", 76),
    ("attitude watch", 112),
    ("attitude yarnNap", 26),
    ("ball sent back", 30),
    ("bubble during the landing", 5),
    ("bubble sound during a purr", 11),
    ("bubble sound first", 241),
    ("bubble while held", 156),
    ("carry before any view", 5),
    ("carry during a laser game", 29),
    ("carry during a purr", 6),
    ("carry during the landing", 5),
    ("carry while asleep", 3),
    ("catch", 29),
    ("catch on the wall", 10),
    ("catch on the wall without a move", 1),
    ("climb again after a slide", 12),
    ("climb on the wall again", 7),
    ("command ball", 399),
    ("command climb", 70),
    ("command face", 595),
    ("command hush", 63),
    ("command leap", 243),
    ("command move", 871),
    ("command play", 5259),
    ("command played", 182),
    ("command playing", 188),
    ("command pose", 1971),
    ("command sound", 345),
    ("command stop", 1587),
    ("command wall", 87),
    ("command yarnPlayed", 67),
    ("command yarnPlaying", 69),
    ("configure", 190),
    ("configure changes the attitude", 2),
    ("crouch given up", 8),
    ("descend from the wall", 8),
    ("dot lost during a crouch", 3),
    ("dot lost during a watch", 1),
    ("dot lost on the wall", 3),
    ("dot moved within flee during a crouch", 28),
    ("dot reachable during a watch", 14),
    ("drop before any view", 3),
    ("early wakeup", 303),
    ("edge wakeup", 213),
    ("exact wakeup", 3340),
    ("fractional deadline", 6822),
    ("game end at a wakeup", 83),
    ("game refused while held", 24),
    ("gesture during the landing", 4),
    ("gesture while held", 121),
    ("half x", 85),
    ("half x left of zero", 58),
    ("halt out of reach", 1),
    ("high pounce", 6),
    ("hope leap", 26),
    ("hover with life frozen", 3),
    ("joy then speak in safe mode", 11),
    ("laser refused during a yarn", 50),
    ("laser stopped in mid-air", 11),
    ("laser stopped on the wall", 14),
    ("late wakeup", 1371),
    ("left of zero", 165),
    ("lost pointer", 59),
    ("meow gap across sounds", 8),
    ("pointer during a yarn", 59),
    ("pose belly", 26),
    ("pose curious", 48),
    ("pose sitPlay", 14),
    ("purr from no attitude", 1),
    ("purr to joy", 3),
    ("purrAsleep to purr", 3),
    ("refused game", 1116),
    ("safe", 3),
    ("scream burst again", 617),
    ("several floors", 159),
    ("sound held by the gap", 27),
    ("step crossed during a yarn run", 11),
    ("step leap at once", 16),
    ("stop laser during yarn", 13),
    ("stop yarn during laser", 13),
    ("two hopes in a row", 5),
    ("two idle moves at one wakeup", 81),
    ("two steps in one run", 4),
    ("two steps leftwards", 2),
    ("unknown gesture", 65),
    ("unusable field", 68),
    ("waited for landing", 52),
    ("wakeup during a yarn past the laser limits", 1536),
    ("walk to the nap", 27),
    ("wall left", 23),
    ("wall right", 20),
    ("watch after a slide", 9),
    ("watch from a crouch", 3),
    ("watch from a run", 10),
    ("yarn after a laser catch", 3),
    ("yarn bout after a watch", 54),
    ("yarn during the landing", 5),
    ("yarn stopped in mid-air", 6),
    ("yarn waits for the rolling ball", 8),
];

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

#[derive(Clone, Copy)]
enum Moment {
    Call,
    Wakeup(f64),
    Early,
}

struct Seen<'a> {
    at: f64,
    act: &'a Act,
    moment: Moment,
    before: &'a Value,
    after: &'a Value,
}

impl Seen<'_> {
    fn attitude_before(&self) -> Option<&str> {
        self.before.get("attitude").and_then(Value::as_str)
    }

    fn yarning_before(&self) -> bool {
        self.before.get("yarning").and_then(Value::as_bool) == Some(true)
    }

    fn catches(&self) -> (u64, u64) {
        let catches = |observation: &Value| {
            observation
                .get("catches")
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        (catches(self.before), catches(self.after))
    }

    fn deadlines(&self) -> (Option<f64>, Option<f64>) {
        let deadline = |observation: &Value| observation.get("deadline").and_then(Value::as_f64);
        (deadline(self.before), deadline(self.after))
    }
}

struct Game {
    laser: bool,
    field: Field,
    started_at: f64,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact read from the observations so far"
)]
struct Reading {
    settings: DirectorSettings,
    safe: bool,
    viewed: bool,
    carried: bool,
    pose: Option<String>,
    right: bool,
    wall: bool,
    game: Option<Game>,
    dot: Option<f64>,
    slid: bool,
    slid_in_game: bool,
    steps: Vec<f64>,
    hopes: u32,
    ball_until: Option<f64>,
    meow: Option<String>,
}

fn kind(command: &Value) -> &str {
    command.get("type").and_then(Value::as_str).unwrap_or("")
}

fn name(command: &Value) -> &str {
    command.get("name").and_then(Value::as_str).unwrap_or("")
}

fn number(command: &Value, key: &str) -> f64 {
    command.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn has(list: &[&Value], wanted: &str) -> bool {
    list.iter().any(|command| kind(command) == wanted)
}

fn named(list: &[&Value], wanted: &str, called: &str) -> bool {
    list.iter()
        .any(|command| kind(command) == wanted && name(command) == called)
}

fn wall_side(command: &Value) -> Option<&str> {
    command.get("side").and_then(Value::as_str)
}

#[expect(
    clippy::float_cmp,
    reason = "a step's leap is told by its exact seconds and its rounded peak"
)]
fn step_leap(command: &Value, scale: f64) -> bool {
    let seconds = number(command, "seconds");
    let peak = number(command, "peak");
    kind(command) == "leap"
        && ((seconds == 0.45 && peak == js::round_half_up(30.0 * scale))
            || (seconds == 0.35 && peak == js::round_half_up(20.0 * scale)))
}

fn near_an_edge(field: &Field, x: f64) -> bool {
    let zone = 300.0 * field.scale;
    let left = field
        .left
        .filter(|left| left.is_finite())
        .map_or(field.min, |left| js::min(left, field.min));
    let right = field
        .right
        .filter(|right| right.is_finite())
        .map_or(field.max, |right| js::max(right, field.max));
    x - left <= zone || right - x <= zone
}

impl Reading {
    fn new(opening: &Opening) -> Reading {
        Reading {
            settings: DirectorSettings::read(&opening.settings),
            safe: opening.safe,
            viewed: false,
            carried: false,
            pose: None,
            right: false,
            wall: false,
            game: None,
            dot: None,
            slid: false,
            slid_in_game: false,
            steps: Vec::new(),
            hopes: 0,
            ball_until: None,
            meow: None,
        }
    }

    fn laser(&self) -> Option<&Game> {
        self.game.as_ref().filter(|game| game.laser)
    }

    fn yarn(&self) -> Option<&Game> {
        self.game.as_ref().filter(|game| !game.laser)
    }

    fn read(&mut self, counts: &mut Counts, seen: &Seen) {
        let list: Vec<&Value> = commands(seen.after).collect();
        let wall = self.wall;
        self.attitudes(counts, seen);
        match seen.act {
            Act::Play(true, drawn) | Act::Yarn(true, drawn) => {
                self.start(counts, seen, drawn.as_ref(), &list);
            }
            Act::Pointer(x, _) => self.pointer(counts, seen, *x, &list),
            Act::Carry(on) => self.carry(counts, seen, *on),
            Act::Gesture(gesture, _) => self.gesture(counts, seen, *gesture, &list),
            Act::Bubble(cue, _) => self.bubble(counts, seen, cue, &list),
            Act::Tick => self.tick(counts, seen, &list),
            Act::Configure(settings) => {
                counts.add("configure");
                let after = seen.after.get("attitude").and_then(Value::as_str);
                if seen.attitude_before().is_some() && seen.attitude_before() != after {
                    counts.add("configure changes the attitude");
                }
                self.settings = DirectorSettings::read(settings);
            }
            Act::View(_) => self.viewed = true,
            Act::Play(false, _) => {
                if seen.yarning_before() {
                    counts.add("stop laser during yarn");
                }
            }
            Act::Yarn(false, _) => {
                if self.laser().is_some() {
                    counts.add("stop yarn during laser");
                }
            }
            Act::BubbleGone(_) => {}
        }
        self.stops(counts, &list);
        self.commands(counts, seen, &list);
        self.numbers(counts, seen, wall);
    }

    fn attitudes(&self, counts: &mut Counts, seen: &Seen) {
        let old = seen.attitude_before();
        let new = seen.after.get("attitude").and_then(Value::as_str);
        if old == new {
            return;
        }
        if let Some(new) = new {
            counts.add(&format!("attitude {new}"));
        }
        match (old, new) {
            (None, Some("purrAsleep")) => counts.add("purr from no attitude"),
            (Some("purrAsleep"), Some("purr")) => counts.add("purrAsleep to purr"),
            (Some("purr"), Some("joy" | "party")) => counts.add("purr to joy"),
            (Some("joy" | "party"), Some("speak")) if self.safe => {
                counts.add("joy then speak in safe mode");
            }
            _ => {}
        }
    }

    fn start(&self, counts: &mut Counts, seen: &Seen, drawn: Option<&Drawn>, list: &[&Value]) {
        let field = drawn.and_then(|drawn| drawn.field.as_ref());
        if !field.is_some_and(Field::usable) {
            counts.add("unusable field");
        }
        let laser = matches!(seen.act, Act::Play(..));
        let started = has(list, "playing") || has(list, "yarnPlaying");
        let Some(field) = field.filter(|_| started) else {
            counts.add("refused game");
            if self.carried {
                counts.add("game refused while held");
            }
            if laser && seen.yarning_before() {
                counts.add("laser refused during a yarn");
            }
            return;
        };
        let half = field.x.fract() != 0.0;
        if field.min < 0.0 {
            counts.add("left of zero");
            if half {
                counts.add("half x left of zero");
            }
        }
        if half {
            counts.add("half x");
        }
        if field.floors.len() >= 2 {
            counts.add("several floors");
        }
        if !laser && seen.attitude_before() == Some("landed") {
            counts.add("yarn during the landing");
        }
        if !laser && seen.catches().0 > 0 {
            counts.add("yarn after a laser catch");
        }
    }

    fn pointer(&mut self, counts: &mut Counts, seen: &Seen, x: Option<f64>, list: &[&Value]) {
        let found = x.filter(|x| x.is_finite());
        if found.is_none() {
            counts.add("lost pointer");
        }
        if seen.yarning_before() {
            counts.add("pointer during a yarn");
        }
        let Some(game) = self.laser() else {
            return;
        };
        let scale = game.field.scale;
        let pose = self.pose.as_deref();
        let posed = |called: &str| named(list, "pose", called);
        let halted = list
            .iter()
            .any(|command| kind(command) == "move" && number(command, "seconds") == 0.0);
        let moving = list
            .iter()
            .any(|command| kind(command) == "move" && number(command, "seconds") > 0.0);
        let dropped = list
            .iter()
            .any(|command| kind(command) == "wall" && wall_side(command).is_none());
        if found.is_none() {
            match pose {
                Some("crouch") => counts.add("dot lost during a crouch"),
                Some("curious") if posed("stand") => counts.add("dot lost during a watch"),
                _ => {}
            }
            if self.wall && dropped {
                counts.add("dot lost on the wall");
            }
        } else {
            match pose {
                Some("crouch") if list.is_empty() => {
                    counts.add("dot moved within flee during a crouch");
                }
                Some("crouch") if posed("stand") && moving => counts.add("crouch given up"),
                Some("crouch") if halted && posed("curious") => {
                    counts.add("watch from a crouch");
                }
                Some("curious") if posed("stand") && !has(list, "wall") => {
                    counts.add("dot reachable during a watch");
                }
                _ => {}
            }
            if has(list, "stop") && halted && posed("curious") {
                counts.add("watch from a run");
            }
            let halt_only = list.iter().all(|command| {
                kind(command) == "stop"
                    || (kind(command) == "move" && number(command, "seconds") == 0.0)
            });
            let far = list.iter().any(|command| {
                kind(command) == "move"
                    && found.is_some_and(|x| (x - number(command, "x")).abs() > 250.0 * scale + 1.0)
            });
            if halted && halt_only && far {
                counts.add("halt out of reach");
            }
            if self.wall {
                if has(list, "climb") && !has(list, "wall") {
                    counts.add("climb on the wall again");
                }
                if dropped && has(list, "leap") {
                    counts.add("descend from the wall");
                }
                let (before, after) = seen.catches();
                if list.is_empty() && after > before {
                    counts.add("catch on the wall without a move");
                }
            }
            if list.iter().any(|command| step_leap(command, scale)) && !has(list, "move") {
                counts.add("step leap at once");
            }
        }
        self.dot = found;
        self.hopes = 0;
    }

    fn carry(&mut self, counts: &mut Counts, seen: &Seen, on: bool) {
        if on {
            if !self.viewed {
                counts.add("carry before any view");
            }
            match seen.attitude_before() {
                Some("landed") => counts.add("carry during the landing"),
                Some("sleep") => counts.add("carry while asleep"),
                Some("purr" | "purrAsleep") => counts.add("carry during a purr"),
                _ => {}
            }
            if self.laser().is_some() {
                counts.add("carry during a laser game");
            }
        } else if !self.viewed {
            counts.add("drop before any view");
        }
        self.carried = on;
    }

    fn gesture(&self, counts: &mut Counts, seen: &Seen, gesture: Option<Gesture>, list: &[&Value]) {
        let Some(gesture) = gesture else {
            counts.add("unknown gesture");
            return;
        };
        if self.carried {
            counts.add("gesture while held");
        }
        if seen.attitude_before() == Some("landed") {
            counts.add("gesture during the landing");
        }
        if gesture == Gesture::Hover && self.settings.life == Life::Frozen && has(list, "play") {
            counts.add("hover with life frozen");
        }
    }

    fn bubble(&self, counts: &mut Counts, seen: &Seen, cue: &Cue, list: &[&Value]) {
        let attitude = seen.attitude_before();
        if attitude == Some("landed") {
            counts.add("bubble during the landing");
        }
        if self.carried {
            counts.add("bubble while held");
        }
        if list.first().is_some_and(|command| kind(command) == "sound") {
            counts.add("bubble sound first");
        }
        if matches!(attitude, Some("purr" | "purrAsleep")) && list.len() == 1 && has(list, "sound")
        {
            counts.add("bubble sound during a purr");
        }
        let sounded = list
            .iter()
            .any(|command| kind(command) == "sound" && name(command) != "purr");
        let expected = sound_for(cue.kind, cue.mood)
            .and_then(|sound| serde_json::to_value(sound).ok())
            .and_then(|sound| sound.as_str().map(str::to_owned));
        if let Some(expected) = expected
            && !self.safe
            && !sounded
        {
            counts.add("sound held by the gap");
            if MEOWS.contains(&expected.as_str())
                && self.meow.as_ref().is_some_and(|last| *last != expected)
            {
                counts.add("meow gap across sounds");
            }
        }
    }

    fn tick(&mut self, counts: &mut Counts, seen: &Seen, list: &[&Value]) {
        match seen.moment {
            Moment::Wakeup(0.0) => counts.add("exact wakeup"),
            Moment::Wakeup(2_000.0) => counts.add("edge wakeup"),
            Moment::Wakeup(offset) if offset > 2_000.0 => counts.add("late wakeup"),
            Moment::Early => counts.add("early wakeup"),
            Moment::Wakeup(_) | Moment::Call => {}
        }
        let idle = list
            .iter()
            .filter(|command| kind(command) == "play" && IDLE_MOVES.contains(&name(command)))
            .count();
        if idle >= 2 {
            counts.add("two idle moves at one wakeup");
        }
        if named(list, "play", "shake") {
            counts.add("scream burst again");
        }
        if has(list, "played") {
            counts.add("game end at a wakeup");
        }
        if let Some(game) = self.yarn().filter(|_| seen.yarning_before()) {
            self.yarn_tick(counts, seen, game, list);
        }
        if let Some(game) = self.laser() {
            if self.slid
                && named(list, "pose", "curious")
                && self.dot.is_some_and(|x| near_an_edge(&game.field, x))
            {
                counts.add("watch after a slide");
            }
            let dropped = list
                .iter()
                .any(|command| kind(command) == "wall" && wall_side(command).is_none());
            if !list.is_empty() {
                self.slid = dropped && !has(list, "leap");
                self.slid_in_game |= self.slid;
            }
        }
    }

    fn yarn_tick(&self, counts: &mut Counts, seen: &Seen, game: &Game, list: &[&Value]) {
        let elapsed = seen.at - game.started_at;
        let laser_end = js::min(self.settings.play_idle_stop_ms, self.settings.play_max_ms);
        if elapsed >= laser_end {
            counts.add("wakeup during a yarn past the laser limits");
        }
        if elapsed >= self.settings.yarn_awake_ms && has(list, "move") {
            counts.add("walk to the nap");
        }
        let turned = list.iter().all(|command| {
            kind(command) == "face" || (kind(command) == "play" && name(command) == "turn")
        });
        let (before, after) = seen.deadlines();
        if let Some(until) = self.ball_until
            && turned
            && after == Some(until)
            && before != Some(until)
            && until > seen.at
        {
            counts.add("yarn waits for the rolling ball");
        }
    }

    fn stops(&self, counts: &mut Counts, list: &[&Value]) {
        for window in list.windows(2) {
            let &[first, second] = window else {
                continue;
            };
            if kind(first) != "leap" {
                continue;
            }
            match kind(second) {
                "yarnPlayed" => counts.add("yarn stopped in mid-air"),
                "played" if self.wall => counts.add("laser stopped on the wall"),
                "played" => counts.add("laser stopped in mid-air"),
                _ => {}
            }
        }
    }

    fn commands(&mut self, counts: &mut Counts, seen: &Seen, list: &[&Value]) {
        let served = has(list, "yarnPlaying");
        let mut pounced = false;
        for &command in list {
            let kind = kind(command);
            counts.add(&format!("command {kind}"));
            if matches!(kind, "pose" | "face" | "wall")
                || (kind == "move" && number(command, "seconds") == 0.0)
            {
                self.steps.clear();
            }
            match kind {
                "pose" => self.pose(counts, command),
                "face" => self.right = command.get("right").and_then(Value::as_bool) == Some(true),
                "wall" => {
                    let side = wall_side(command);
                    if let Some(side) = side {
                        counts.add(&format!("wall {side}"));
                        if self.slid_in_game {
                            counts.add("climb again after a slide");
                        }
                    }
                    self.wall = side.is_some();
                }
                "play" => pounced = name(command) == "pounce",
                "leap" => {
                    self.leap(counts, command, pounced);
                    pounced = false;
                }
                "ball" => self.ball(counts, command, seen.at, served),
                "sound" if MEOWS.contains(&name(command)) => {
                    self.meow = Some(name(command).to_owned());
                }
                "playing" | "yarnPlaying" => {
                    self.game = seen.act.field().map(|field| Game {
                        laser: kind == "playing",
                        field: field.clone(),
                        started_at: seen.at,
                    });
                    self.dot = None;
                    self.slid = false;
                    self.slid_in_game = false;
                    self.steps.clear();
                    self.hopes = 0;
                }
                "played" | "yarnPlayed" => self.game = None,
                _ => {}
            }
        }
    }

    #[expect(
        clippy::float_cmp,
        reason = "the yarn watch ends with a stand of exactly 0.2 s"
    )]
    fn pose(&mut self, counts: &mut Counts, command: &Value) {
        let called = name(command);
        if matches!(called, "sitPlay" | "belly" | "curious") {
            counts.add(&format!("pose {called}"));
        }
        if called == "stand" && number(command, "seconds") == 0.2 && self.yarn().is_some() {
            counts.add("yarn bout after a watch");
        }
        self.pose = Some(called.to_owned());
    }

    #[expect(clippy::float_cmp, reason = "the hope's leap lasts exactly 0.75 s")]
    fn leap(&mut self, counts: &mut Counts, command: &Value, pounced: bool) {
        let Some(game) = &self.game else {
            return;
        };
        let scale = game.field.scale;
        if step_leap(command, scale) {
            if !game.laser {
                counts.add("step crossed during a yarn run");
            }
            self.steps.push(number(command, "x"));
            if let [first, second] = self.steps.as_slice() {
                counts.add("two steps in one run");
                if second < first {
                    counts.add("two steps leftwards");
                }
            }
        }
        if game.laser && pounced {
            if number(command, "seconds") == 0.75 {
                counts.add("hope leap");
                self.hopes = self.hopes.saturating_add(1);
                if self.hopes == 2 {
                    counts.add("two hopes in a row");
                }
            } else if number(command, "peak") > js::round_half_up(108.0 * scale) {
                counts.add("high pounce");
            }
        }
    }

    #[expect(
        clippy::float_cmp,
        reason = "a roll's path steps every 40 ms, a glide's every 50 ms"
    )]
    fn ball(&mut self, counts: &mut Counts, command: &Value, at: f64, served: bool) {
        let path: Vec<[f64; 3]> = command
            .get("path")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|point| {
                let coordinate =
                    |index: usize| point.get(index).and_then(Value::as_f64).unwrap_or(f64::NAN);
                [coordinate(0), coordinate(1), coordinate(2)]
            })
            .collect();
        if let Some([last, _, _]) = path.last() {
            self.ball_until = Some(at + last);
        }
        if let [[_, from, _], [time, to, _], ..] = path.as_slice()
            && !served
            && *time == 40.0
            && to != from
            && (to > from) != self.right
        {
            counts.add("ball sent back");
        }
    }

    fn numbers(&self, counts: &mut Counts, seen: &Seen, wall: bool) {
        let (before, after) = seen.catches();
        if after > before {
            counts.add("catch");
            if wall || self.wall {
                counts.add("catch on the wall");
            }
        }
        let (old, new) = seen.deadlines();
        if let Some(new) = new
            && new.fract() != 0.0
            && old != Some(new)
        {
            counts.add("fractional deadline");
        }
    }
}

struct Duel {
    place: Place,
    js: Js,
    director: Director,
    javascript: Value,
    counts: Counts,
    reading: Reading,
}

impl Duel {
    fn start(place: Place, opening: &Opening) -> Duel {
        let js = Js::new();
        if let Err(message) = js.eval(DRIVER) {
            place.threw(&json!({"call": "driver"}), &message);
        }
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
            reading: Reading::new(opening),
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
        let before = std::mem::replace(&mut self.javascript, javascript);
        let seen = Seen {
            at,
            act,
            moment,
            before: &before,
            after: &self.javascript,
        };
        self.reading.read(&mut self.counts, &seen);
    }

    fn deadline(&self) -> Option<f64> {
        self.javascript.get("deadline").and_then(Value::as_f64)
    }

    fn advance(&mut self, draw: &mut Draw, stage: &mut Stage, from: f64, target: f64) -> f64 {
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
                stage.observe(at, &Act::Tick, &self.javascript);
            }
            let offset = draw_offset(draw);
            at = js::max(at, deadline + offset);
            self.step(at, &Act::Tick, Moment::Wakeup(offset));
            stage.observe(at, &Act::Tick, &self.javascript);
            wakeups += 1;
        }
        at = js::max(at, target);
        self.call(at, &Act::Tick);
        stage.observe(at, &Act::Tick, &self.javascript);
        at
    }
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
        let (gap, acts) = draw_round(draw, opening, &mut stage);
        at = duel.advance(draw, &mut stage, at, at + gap);
        for act in &acts {
            duel.call(at, act);
            stage.observe(at, act, &duel.javascript);
        }
    }
    for _ in 0..stage.waited {
        duel.counts.add("waited for landing");
    }
    duel.counts
}

fn finish(counts: &Counts, run: Run) {
    counts.report(AGREE);
    if run.covers(DIRECTOR_SEED, SEQUENCES) {
        counts.check(FLOORS);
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
    finish(&counts, run);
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
