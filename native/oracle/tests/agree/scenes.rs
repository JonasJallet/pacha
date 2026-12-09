mod field;
mod odd;
mod pointer;

pub(crate) use odd::LIMIT_MS;

use crate::track::Track;
use field::draw_field;
use pacha_core::director::{
    Cue, CueKind, CueMood, Director, DirectorSettings, Field, Gesture, Scene,
};
use pacha_core::engine::{Mood, SessionState};
use pacha_core::js;
use pacha_oracle::{Draw, revivable};
use pointer::draw_pointer;
use serde_json::{Map, Value, json};

const STATES: &[SessionState] = &[
    SessionState::Busy,
    SessionState::Permission,
    SessionState::Question,
    SessionState::Done,
    SessionState::Idle,
    SessionState::Failed,
];

const MOODS: &[Mood] = &[
    Mood::Calm,
    Mood::Happy,
    Mood::Error,
    Mood::Waiting,
    Mood::Insisting,
    Mood::Shouting,
    Mood::Sick,
    Mood::Quota,
    Mood::Context,
];

const KINDS: &[(&str, CueKind)] = &[
    ("permission", CueKind::Permission),
    ("question", CueKind::Question),
    ("failed", CueKind::Failed),
    ("done", CueKind::Done),
    ("doneMany", CueKind::DoneMany),
    ("test", CueKind::Test),
];

const OTHER_KINDS: &[&str] = &["cleared", "hello", "quota5h", "x"];

const CUE_MOODS: &[(&str, CueMood)] = &[
    ("waiting", CueMood::Waiting),
    ("insisting", CueMood::Insisting),
    ("shouting", CueMood::Shouting),
    ("error", CueMood::Error),
    ("happy", CueMood::Happy),
    ("party", CueMood::Party),
    ("sick", CueMood::Sick),
];

const OTHER_MOODS: &[&str] = &["calm", "quota", "context", "unknown"];

const LIVES: &[&str] = &["lively", "calm", "frozen", "turbo"];

const DOZES: &[Option<f64>] = &[
    Some(20_000.0),
    Some(0.0),
    Some(500.0),
    Some(5_000.0),
    Some(60_000.0),
    Some(-1.0),
    None,
];

const IDLE_STOPS: &[f64] = &[30_000.0, 2_000.0, 0.0];

const PLAY_MAXES: &[f64] = &[120_000.0, 10_000.0];

const YARN_AWAKES: &[f64] = &[180_000.0, 20_000.0, 5_000.0];

const SWITCH: u32 = 10;

const CLIMBING: u32 = 80;

const CLINGING: u32 = 80;

const CLING_MS: u32 = 350;

const INTO_CLING_MS: u32 = 300;

const PURRING: u32 = 50;

const PRELUDE: u32 = 50;

const PRELUDE_PET: u32 = 75;

const DROP: u32 = 50;

const ALOFT: u32 = 50;

const JUST: u32 = 15;

const RUSH: u32 = 50;

const BEFORE: &[f64] = &[0.25, 0.5, 1.0, 2.0];

const DOZE: u32 = 40;

const JOYFUL: u32 = 30;

const HOVER: u32 = 10;

const ROUSE: u32 = 30;

const LANDING: u32 = 50;

const LANDING_GAP_MS: u32 = 240;

const PATIENT_MS: u32 = 8_000;

const PATIENT_SPREAD_MS: u32 = 4_000;

const PATIENCE: u32 = 30;

const JOYS: &[(&str, CueMood)] = &[("happy", CueMood::Happy), ("party", CueMood::Party)];

const OFFSETS: &[f64] = &[0.5, 1999.5, 2000.0, 2000.5, 2001.0, 0.25];

const FRACTIONS: &[f64] = &[0.5, 0.25];

const GESTURES: &[(Option<Gesture>, &str)] =
    &[(Some(Gesture::Pet), "pet"), (Some(Gesture::Hover), "hover")];

const UNKNOWN_GESTURE: &str = "leave";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Life,
    Laser,
    Yarn,
}

pub(crate) struct Opening {
    pub(crate) settings: Map<String, Value>,
    pub(crate) seed: u32,
    pub(crate) safe: bool,
    pub(crate) mode: Mode,
}

pub(crate) struct Drawn {
    pub(crate) field: Option<Field>,
    pub(crate) javascript: Value,
}

#[derive(Default)]
pub(crate) struct Stage {
    bubble_id: u64,
    opened: bool,
    high: bool,
    pub(crate) waited: u32,
}

struct Round<'a> {
    stage: &'a mut Stage,
    track: &'a Track,
    carried: bool,
    landing: bool,
    odd: bool,
}

pub(crate) enum Act {
    View(Scene),
    Bubble(Cue, Value),
    BubbleGone(u64),
    Play(bool, Option<Drawn>),
    Yarn(bool, Option<Drawn>),
    Pointer(Option<f64>, Option<f64>),
    Carry(bool),
    Gesture(Option<Gesture>, &'static str),
    Configure(Map<String, Value>),
    Tick,
}

impl Act {
    pub(crate) fn javascript(&self, at: f64) -> Value {
        let mut act = match self {
            Act::View(scene) => json!({"call": "view", "state": state_object(scene)}),
            Act::Bubble(_, effect) => json!({"call": "bubble", "effect": effect}),
            Act::BubbleGone(id) => json!({"call": "bubbleGone", "id": id}),
            Act::Play(on, drawn) => game_object("play", *on, drawn.as_ref()),
            Act::Yarn(on, drawn) => game_object("yarn", *on, drawn.as_ref()),
            Act::Pointer(x, y) => {
                json!({"call": "pointer", "x": coordinate(*x), "y": coordinate(*y)})
            }
            Act::Carry(on) => json!({"call": "carry", "on": on}),
            Act::Gesture(_, name) => json!({"call": "gesture", "type": name}),
            Act::Configure(settings) => json!({"call": "configure", "settings": settings}),
            Act::Tick => json!({"call": "tick"}),
        };
        if let Some(object) = act.as_object_mut() {
            object.insert("at".to_owned(), revivable(at));
        }
        act
    }

    pub(crate) fn apply(&self, director: &mut Director, at: f64) {
        match self {
            Act::View(scene) => director.view(scene, at),
            Act::Bubble(cue, _) => director.bubble(cue, at),
            Act::BubbleGone(id) => director.bubble_gone(*id, at),
            Act::Play(on, drawn) => director.play(*on, terrain(drawn.as_ref()), at),
            Act::Yarn(on, drawn) => director.yarn(*on, terrain(drawn.as_ref()), at),
            Act::Pointer(x, y) => director.pointer(*x, *y, at),
            Act::Carry(on) => director.carry(*on, at),
            Act::Gesture(gesture, _) => {
                if let Some(gesture) = gesture {
                    director.gesture(*gesture, at);
                }
            }
            Act::Configure(settings) => director.configure(&DirectorSettings::read(settings), at),
            Act::Tick => director.tick(at),
        }
    }

    pub(crate) fn field(&self) -> Option<&Field> {
        match self {
            Act::Play(_, drawn) | Act::Yarn(_, drawn) => terrain(drawn.as_ref()),
            _ => None,
        }
    }
}

fn terrain(drawn: Option<&Drawn>) -> Option<&Field> {
    drawn.and_then(|drawn| drawn.field.as_ref())
}

fn state_object(scene: &Scene) -> Value {
    let sessions: Vec<Value> = scene
        .sessions
        .iter()
        .map(|state| json!({"state": state}))
        .collect();
    let badge = if scene.badge {
        json!({"count": 1, "tone": "urgent"})
    } else {
        Value::Null
    };
    json!({"sessions": sessions, "badge": badge, "mood": scene.mood, "sick": scene.sick})
}

fn game_object(call: &str, on: bool, drawn: Option<&Drawn>) -> Value {
    let mut object = json!({"call": call, "on": on});
    if let (Some(object), Some(drawn)) = (object.as_object_mut(), drawn) {
        object.insert("field".to_owned(), drawn.javascript.clone());
    }
    object
}

fn coordinate(value: Option<f64>) -> Value {
    value.map_or(Value::Null, revivable)
}

pub(crate) fn draw_opening(draw: &mut Draw, odd: bool) -> Opening {
    let settings = draw_settings(draw, odd);
    let seed = if draw.chance(30) {
        draw.below(10)
    } else {
        draw.next()
    };
    let safe = draw.chance(10);
    let mode = match draw.below(100) {
        0..=39 => Mode::Life,
        40..=74 => Mode::Laser,
        _ => Mode::Yarn,
    };
    Opening {
        settings,
        seed,
        safe,
        mode,
    }
}

fn draw_settings(draw: &mut Draw, odd: bool) -> Map<String, Value> {
    let mut settings = Map::new();
    if draw.chance(80) {
        let life = odd::life(draw, odd).unwrap_or_else(|| json!(draw.pick(LIVES)));
        settings.insert("life".to_owned(), life);
    }
    if draw.chance(80) {
        let doze = odd::doze(draw, odd)
            .unwrap_or_else(|| draw.pick(DOZES).map_or_else(|| json!("x"), js::number));
        settings.insert("dozeMs".to_owned(), doze);
    }
    for (key, values, chance) in [
        ("playIdleStopMs", IDLE_STOPS, odd::SETTING),
        ("playMaxMs", PLAY_MAXES, odd::SETTING),
        ("yarnAwakeMs", YARN_AWAKES, odd::NAP_SOON),
    ] {
        if draw.chance(80) {
            let value = odd::limit(draw, odd, chance).unwrap_or_else(|| *draw.pick(values));
            settings.insert(key.to_owned(), js::number(value));
        }
    }
    settings
}

pub(crate) fn draw_round(
    draw: &mut Draw,
    opening: &Opening,
    stage: &mut Stage,
    track: &Track,
    odd: bool,
) -> (f64, Vec<Act>) {
    let mut round = Round {
        stage,
        track,
        carried: track.carried(),
        landing: track.attitude() == Some("landed"),
        odd,
    };
    let round = &mut round;
    let now = track.now();
    if opening.mode == Mode::Yarn && track.yarning() && track.aloft() > now && draw.chance(ALOFT) {
        return ((track.aloft() - now) / 2.0, vec![draw_stop(draw, round)]);
    }
    let before = track
        .deadline()
        .map(|deadline| deadline - now - *draw.pick(BEFORE))
        .filter(|gap| *gap > 0.0);
    let purring = matches!(track.attitude(), Some("purr" | "purrAsleep"));
    let gap = match before {
        Some(gap) if draw.chance(if at_an_edge(track) { RUSH } else { JUST }) => gap,
        _ if opening.mode == Mode::Life && purring && draw.chance(PURRING) => {
            f64::from(1 + draw.below(1_400))
        }
        _ if opening.mode == Mode::Life
            && track.attitude() == Some("landed")
            && draw.chance(LANDING) =>
        {
            f64::from(1 + draw.below(LANDING_GAP_MS))
        }
        _ if track.wall() && draw.chance(CLIMBING) => {
            let after = track
                .deadline()
                .map(|deadline| deadline - now)
                .filter(|after| *after > 0.0);
            match after {
                Some(after) if draw.chance(CLINGING) => {
                    after + f64::from(1 + draw.below(INTO_CLING_MS))
                }
                _ => f64::from(1 + draw.below(CLING_MS)),
            }
        }
        _ if track.laser().is_some()
            && track.pose() == Some("curious")
            && draw.chance(PATIENCE) =>
        {
            f64::from(PATIENT_MS + draw.below(PATIENT_SPREAD_MS))
        }
        _ => draw_gap(draw, opening.mode),
    };
    let mut acts = Vec::new();
    let first = !round.stage.opened;
    round.stage.opened = true;
    let laser = track.laser().is_some();
    match opening.mode {
        Mode::Life => draw_life(draw, round, &mut acts),
        Mode::Laser => {
            if first {
                acts.push(Act::View(draw_scene(draw, 0)));
            }
            if !laser {
                restart(draw, round, &mut acts, Mode::Laser);
            }
            draw_laser(draw, round, &mut acts);
        }
        Mode::Yarn if laser && !track.yarning() => {
            restart(draw, round, &mut acts, Mode::Yarn);
            draw_laser(draw, round, &mut acts);
        }
        Mode::Yarn => {
            if first {
                acts.push(Act::View(draw_scene(draw, 0)));
            }
            if !track.yarning() {
                restart(draw, round, &mut acts, Mode::Yarn);
            }
            draw_yarn(draw, round, &mut acts);
        }
    }
    (gap, acts)
}

#[expect(
    clippy::float_cmp,
    reason = "a run to the side of the game targets its bound exactly"
)]
fn at_an_edge(track: &Track) -> bool {
    track
        .laser()
        .zip(track.cat())
        .is_some_and(|(game, cat)| cat == game.field.min || cat == game.field.max)
}

fn draw_gap(draw: &mut Draw, mode: Mode) -> f64 {
    let long = draw.chance(if mode == Mode::Laser { 5 } else { 20 });
    let span = match mode {
        _ if long => 120_000,
        Mode::Life => 4_000,
        Mode::Laser | Mode::Yarn => 900,
    };
    let gap = f64::from(1 + draw.below(span));
    if draw.chance(20) {
        gap + *draw.pick(FRACTIONS)
    } else {
        gap
    }
}

pub(crate) fn draw_offset(draw: &mut Draw) -> f64 {
    if draw.chance(55) {
        0.0
    } else if draw.chance(50) {
        *draw.pick(OFFSETS)
    } else {
        f64::from(draw.below(6_001))
    }
}

fn restart(draw: &mut Draw, round: &mut Round, acts: &mut Vec<Act>, mode: Mode) {
    if round.carried {
        acts.push(carry(round));
    } else if mode == Mode::Laser && !draw.chance(SWITCH) {
        play_on(draw, round, acts);
    } else {
        acts.push(Act::Yarn(true, Some(draw_field(draw, round.odd))));
    }
}

fn play_on(draw: &mut Draw, round: &mut Round, acts: &mut Vec<Act>) {
    if round.landing {
        round.stage.waited = round.stage.waited.saturating_add(1);
    } else {
        acts.push(Act::Play(true, Some(draw_field(draw, round.odd))));
    }
}

fn carry(round: &mut Round) -> Act {
    round.carried = !round.carried;
    round.landing |= !round.carried;
    Act::Carry(round.carried)
}

fn draw_life(draw: &mut Draw, round: &mut Round, acts: &mut Vec<Act>) {
    let viewed = round.track.viewed();
    if round.carried && !viewed && draw.chance(DROP) {
        acts.push(carry(round));
        return;
    }
    if !viewed && !round.carried && draw.chance(PRELUDE) {
        if draw.chance(PRELUDE_PET) {
            acts.push(Act::Gesture(Some(Gesture::Pet), "pet"));
        } else {
            acts.push(carry(round));
        }
        return;
    }
    if round.track.attitude() == Some("watch")
        && round.track.scene().is_some_and(asleep)
        && draw.chance(DOZE)
    {
        let mut settings = draw_settings(draw, round.odd);
        settings.insert("dozeMs".to_owned(), json!(0));
        acts.push(Act::Configure(settings));
        return;
    }
    if round.track.attitude() == Some("purrAsleep") && draw.chance(ROUSE) {
        acts.push(Act::View(Scene {
            sessions: vec![SessionState::Busy],
            badge: false,
            mood: Mood::Calm,
            sick: false,
        }));
        return;
    }
    if matches!(round.track.attitude(), Some("purr" | "purrAsleep")) && draw.chance(JOYFUL) {
        acts.push(draw_bubble(draw, round.stage, JOYS));
        return;
    }
    if matches!(
        round.track.attitude(),
        Some("watch" | "sleep" | "waiting" | "pleased")
    ) && draw.chance(HOVER)
    {
        acts.push(Act::Gesture(Some(Gesture::Hover), "hover"));
        return;
    }
    match draw.below(100) {
        0..=29 => acts.push(Act::View(draw_scene(draw, 5))),
        30..=49 => acts.push(draw_bubble(draw, round.stage, CUE_MOODS)),
        50..=61 => acts.push(draw_bubble_gone(draw, round.stage)),
        62..=76 => {
            let (gesture, name) = *draw.pick(GESTURES);
            acts.push(Act::Gesture(gesture, name));
        }
        77..=79 => acts.push(Act::Gesture(None, UNKNOWN_GESTURE)),
        80..=87 => acts.push(Act::Configure(draw_settings(draw, round.odd))),
        88..=94 => acts.push(carry(round)),
        _ => {
            let on = draw.chance(70);
            if draw.chance(50) {
                if on {
                    play_on(draw, round, acts);
                } else {
                    acts.push(Act::Play(false, None));
                }
            } else {
                let field = on.then(|| draw_field(draw, round.odd));
                acts.push(Act::Yarn(on, field));
            }
        }
    }
}

fn asleep(scene: &Scene) -> bool {
    let active = |state: &SessionState| {
        matches!(
            state,
            SessionState::Busy | SessionState::Permission | SessionState::Question
        )
    };
    !scene.sick && !scene.badge && !scene.sessions.iter().any(active)
}

fn draw_laser(draw: &mut Draw, round: &mut Round, acts: &mut Vec<Act>) {
    match draw.below(100) {
        0..=74 => acts.push(draw_pointer(draw, round)),
        75..=77 => acts.push(Act::Play(false, None)),
        78..=80 => acts.push(draw_bubble(draw, round.stage, CUE_MOODS)),
        81..=85 => acts.push(Act::View(draw_scene(draw, 20))),
        86 | 87 => acts.push(carry(round)),
        88..=90 => acts.push(draw_gesture(draw)),
        91 => acts.push(Act::Yarn(false, None)),
        _ => {}
    }
}

fn draw_yarn(draw: &mut Draw, round: &mut Round, acts: &mut Vec<Act>) {
    if let Some(act) = odd::wake(draw, round.odd, round.track.attitude()) {
        acts.push(act);
        return;
    }
    match draw.below(100) {
        64..=66 => acts.push(Act::Yarn(false, None)),
        67 | 68 => acts.push(Act::Play(false, None)),
        69..=71 => play_on(draw, round, acts),
        72..=76 => acts.push(draw_pointer(draw, round)),
        77..=80 => acts.push(draw_bubble(draw, round.stage, CUE_MOODS)),
        81..=84 => acts.push(draw_bubble_gone(draw, round.stage)),
        85..=89 => acts.push(Act::View(draw_scene(draw, 5))),
        90..=92 => acts.push(carry(round)),
        93..=95 => acts.push(draw_gesture(draw)),
        96..=99 => acts.push(Act::Configure(draw_settings(draw, round.odd))),
        _ => {}
    }
}

fn draw_stop(draw: &mut Draw, round: &mut Round) -> Act {
    match draw.below(4) {
        0 => Act::Yarn(false, None),
        1 => draw_bubble(draw, round.stage, CUE_MOODS),
        2 => carry(round),
        _ => Act::View(Scene {
            sick: true,
            ..draw_scene(draw, 0)
        }),
    }
}

fn draw_gesture(draw: &mut Draw) -> Act {
    if draw.chance(20) {
        Act::Gesture(None, UNKNOWN_GESTURE)
    } else {
        let (gesture, name) = *draw.pick(GESTURES);
        Act::Gesture(gesture, name)
    }
}

fn draw_scene(draw: &mut Draw, sick: u32) -> Scene {
    let sessions = (0..draw.below(4)).map(|_| *draw.pick(STATES)).collect();
    Scene {
        sessions,
        badge: draw.chance(40),
        mood: *draw.pick(MOODS),
        sick: draw.chance(sick),
    }
}

fn draw_bubble(draw: &mut Draw, stage: &mut Stage, moods: &[(&'static str, CueMood)]) -> Act {
    stage.bubble_id = stage.bubble_id.saturating_add(1);
    let id = stage.bubble_id;
    let (kind_name, kind) = if draw.chance(80) {
        *draw.pick(KINDS)
    } else {
        (*draw.pick(OTHER_KINDS), CueKind::Other)
    };
    let (mood_name, mood) = if draw.chance(85) {
        *draw.pick(moods)
    } else {
        (*draw.pick(OTHER_MOODS), CueMood::Other)
    };
    Act::Bubble(
        Cue { id, kind, mood },
        json!({"id": id, "kind": kind_name, "mood": mood_name}),
    )
}

fn draw_bubble_gone(draw: &mut Draw, stage: &Stage) -> Act {
    if draw.chance(80) {
        Act::BubbleGone(stage.bubble_id)
    } else {
        Act::BubbleGone(stage.bubble_id.saturating_sub(1))
    }
}
