use crate::place::Counts;
use crate::scenes::{Act, Drawn, Opening, commands};
use pacha_core::director::{Cue, DirectorSettings, Field, Gesture, Life, sound_for};
use pacha_core::js;
use serde_json::Value;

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

const LATE_MS: f64 = 2_000.0;

const EDGE_ZONE: f64 = 300.0;

const FLEE: f64 = 250.0;

const HIGHEST_HOP: f64 = 108.0;

const STEP_UP_SECONDS: f64 = 0.45;

const STEP_UP_PEAK: f64 = 30.0;

const STEP_DOWN_SECONDS: f64 = 0.35;

const STEP_DOWN_PEAK: f64 = 20.0;

const BIG_LEAP_SECONDS: f64 = 0.75;

const YARN_WATCH_END_SECONDS: f64 = 0.2;

const ROLL_STRIDE_MS: f64 = 40.0;

#[derive(Clone, Copy)]
pub(super) enum Moment {
    Call,
    Wakeup(f64),
    Early,
}

pub(super) struct Seen<'a> {
    pub(super) at: f64,
    pub(super) act: &'a Act,
    pub(super) moment: Moment,
    pub(super) before: &'a Value,
    pub(super) after: &'a Value,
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
pub(super) struct Reading {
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
        && ((seconds == STEP_UP_SECONDS && peak == js::round_half_up(STEP_UP_PEAK * scale))
            || (seconds == STEP_DOWN_SECONDS && peak == js::round_half_up(STEP_DOWN_PEAK * scale)))
}

fn near_an_edge(field: &Field, x: f64) -> bool {
    let zone = EDGE_ZONE * field.scale;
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
    pub(super) fn new(opening: &Opening) -> Reading {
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

    pub(super) fn read(&mut self, counts: &mut Counts, seen: &Seen) {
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
                    && found.is_some_and(|x| (x - number(command, "x")).abs() > FLEE * scale + 1.0)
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
            Moment::Wakeup(LATE_MS) => counts.add("edge wakeup"),
            Moment::Wakeup(offset) if offset > LATE_MS => counts.add("late wakeup"),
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

    fn pose(&mut self, counts: &mut Counts, command: &Value) {
        let called = name(command);
        if matches!(called, "sitPlay" | "belly" | "curious") {
            counts.add(&format!("pose {called}"));
        }
        if called == "stand"
            && number(command, "seconds") == YARN_WATCH_END_SECONDS
            && self.yarn().is_some()
        {
            counts.add("yarn bout after a watch");
        }
        self.pose = Some(called.to_owned());
    }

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
            if number(command, "seconds") == BIG_LEAP_SECONDS {
                counts.add("hope leap");
                self.hopes = self.hopes.saturating_add(1);
                if self.hopes == 2 {
                    counts.add("two hopes in a row");
                }
            } else if number(command, "peak") > js::round_half_up(HIGHEST_HOP * scale) {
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
            && *time == ROLL_STRIDE_MS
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
