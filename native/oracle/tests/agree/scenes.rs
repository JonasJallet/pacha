use pacha_core::director::{
    Cue, CueKind, CueMood, Director, DirectorSettings, Field, Gesture, Scene, YarnPoints,
};
use pacha_core::engine::{Mood, SessionState};
use pacha_core::js;
use pacha_core::yarn::Floor;
use pacha_oracle::{Draw, revivable};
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

const ORIGINS: &[f64] = &[0.0, 0.0, -1920.0, -1280.0, -2560.0, 37.5, -100.25];

const WIDTHS: &[u32] = &[1280, 1920, 2560, 1366];

const GROUNDS: &[f64] = &[0.0, 0.0, 48.0, 120.0, 24.0];

const HEIGHTS: &[f64] = &[600.0, 700.0, 300.0, 0.0];

const SCALES: &[f64] = &[0.5, 0.5, 1.0, 0.75, 1.25, 0.3];

const POINTS: YarnPoints = YarnPoints {
    near: [-60.0, 40.0],
    far: [-66.0, 44.0],
    belly: [-70.0, 0.0],
};

const LEDGE: u32 = 35;

const STAIRS: u32 = 20;

const STAIR: f64 = 24.0;

const NUDGES: &[f64] = &[-0.5, 0.0, 0.5];

const LINGER: u32 = 60;

const HELD: u32 = 85;

const SWITCH: u32 = 10;

const CLIMBING: u32 = 50;

const LEVELS: &[f64] = &[700.0, 745.0, 778.0];

const LEDGE_HIGH: u32 = 60;

const PURRING: u32 = 50;

const VANISH: u32 = 4;

const LIFT: u32 = 10;

const LIFT_CROUCH: u32 = 30;

const PRELUDE: u32 = 25;

const DROP: u32 = 50;

const HIGH: u32 = 25;

const ALOFT: u32 = 50;

const JUST: u32 = 15;

const BEFORE: &[f64] = &[0.25, 0.5, 1.0, 2.0];

const DOZE: u32 = 10;

const OFFSETS: &[f64] = &[0.5, 1999.5, 2000.0, 2000.5, 2001.0, 0.25];

const FRACTIONS: &[f64] = &[0.5, 0.25];

const LOST: &[f64] = &[f64::NAN, f64::INFINITY];

const MARKS: &[f64] = &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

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

#[derive(Clone, Copy)]
pub(crate) struct Dot {
    x: f64,
    y: Option<f64>,
    high: bool,
}

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact the draw reads from the last observation"
)]
pub(crate) struct Stage {
    pub(crate) bubble_id: u64,
    pub(crate) laser: bool,
    pub(crate) yarning: bool,
    pub(crate) landing: bool,
    pub(crate) carried: bool,
    pub(crate) opened: bool,
    pub(crate) field: Option<Field>,
    pub(crate) dot: Option<Dot>,
    pub(crate) purring: bool,
    pub(crate) watching: bool,
    pub(crate) wall: bool,
    pub(crate) crouching: bool,
    pub(crate) viewed: bool,
    pub(crate) cat: Option<f64>,
    pub(crate) deadline: Option<f64>,
    pub(crate) now: f64,
    pub(crate) aloft: f64,
    pub(crate) waited: u32,
}

impl Stage {
    pub(crate) fn observe(&mut self, at: f64, act: &Act, observation: &Value) {
        self.now = at;
        self.viewed |= matches!(act, Act::View(_));
        for command in commands(observation) {
            match command.get("type").and_then(Value::as_str) {
                Some("leap") => {
                    let seconds = command.get("seconds").and_then(Value::as_f64);
                    self.aloft = at + seconds.unwrap_or(0.0) * 1000.0;
                    self.cat = command.get("x").and_then(Value::as_f64);
                }
                Some("move") => self.cat = command.get("x").and_then(Value::as_f64),
                Some("pose") => {
                    self.crouching = command.get("name").and_then(Value::as_str) == Some("crouch");
                }
                Some("wall") => self.wall = command.get("side").is_some_and(|side| !side.is_null()),
                Some("playing") => {
                    self.laser = true;
                    self.field = act.field().cloned();
                }
                Some("yarnPlaying") => self.field = act.field().cloned(),
                Some("played") => {
                    self.laser = false;
                    self.wall = false;
                }
                _ => {}
            }
        }
        self.yarning = observation.get("yarning").and_then(Value::as_bool) == Some(true);
        let attitude = observation.get("attitude").and_then(Value::as_str);
        self.landing = attitude == Some("landed");
        self.purring = matches!(attitude, Some("purr" | "purrAsleep"));
        self.watching = attitude == Some("watch");
        self.deadline = observation.get("deadline").and_then(Value::as_f64);
    }
}

pub(crate) fn commands(observation: &Value) -> impl Iterator<Item = &Value> {
    observation
        .get("commands")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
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
            object.insert("at".to_owned(), json!(at));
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

pub(crate) fn draw_opening(draw: &mut Draw) -> Opening {
    let settings = draw_settings(draw);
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

fn draw_settings(draw: &mut Draw) -> Map<String, Value> {
    let mut settings = Map::new();
    if draw.chance(80) {
        settings.insert("life".to_owned(), json!(draw.pick(LIVES)));
    }
    if draw.chance(80) {
        let doze = draw.pick(DOZES).map_or_else(|| json!("x"), js::number);
        settings.insert("dozeMs".to_owned(), doze);
    }
    for (key, values) in [
        ("playIdleStopMs", IDLE_STOPS),
        ("playMaxMs", PLAY_MAXES),
        ("yarnAwakeMs", YARN_AWAKES),
    ] {
        if draw.chance(80) {
            settings.insert(key.to_owned(), js::number(*draw.pick(values)));
        }
    }
    settings
}

pub(crate) fn draw_round(draw: &mut Draw, opening: &Opening, stage: &mut Stage) -> (f64, Vec<Act>) {
    if opening.mode == Mode::Yarn && stage.yarning && stage.aloft > stage.now && draw.chance(ALOFT)
    {
        return (
            (stage.aloft - stage.now) / 2.0,
            vec![draw_stop(draw, stage)],
        );
    }
    let before = stage
        .deadline
        .map(|deadline| deadline - stage.now - *draw.pick(BEFORE))
        .filter(|gap| *gap > 0.0);
    let gap = match before {
        Some(gap) if draw.chance(JUST) => gap,
        _ if opening.mode == Mode::Life && stage.purring && draw.chance(PURRING) => {
            f64::from(1 + draw.below(1_400))
        }
        _ if stage.wall && draw.chance(CLIMBING) => f64::from(1 + draw.below(350)),
        _ => draw_gap(draw, opening.mode),
    };
    let mut acts = Vec::new();
    let first = !stage.opened;
    stage.opened = true;
    match opening.mode {
        Mode::Life => draw_life(draw, stage, &mut acts),
        Mode::Laser => {
            if first {
                acts.push(Act::View(draw_scene(draw, 0)));
            }
            if !stage.laser {
                restart(draw, stage, &mut acts, Mode::Laser);
            }
            draw_laser(draw, stage, &mut acts);
        }
        Mode::Yarn if stage.laser && !stage.yarning => draw_laser(draw, stage, &mut acts),
        Mode::Yarn => {
            if first {
                acts.push(Act::View(draw_scene(draw, 0)));
            }
            if !stage.yarning {
                restart(draw, stage, &mut acts, Mode::Yarn);
            }
            draw_yarn(draw, stage, &mut acts);
        }
    }
    (gap, acts)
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

fn restart(draw: &mut Draw, stage: &mut Stage, acts: &mut Vec<Act>, mode: Mode) {
    if stage.carried {
        acts.push(carry(stage));
    } else if mode == Mode::Laser && !draw.chance(SWITCH) {
        play_on(draw, stage, acts);
    } else {
        acts.push(Act::Yarn(true, Some(draw_field(draw))));
    }
}

fn play_on(draw: &mut Draw, stage: &mut Stage, acts: &mut Vec<Act>) {
    if stage.landing {
        stage.waited = stage.waited.saturating_add(1);
    } else {
        acts.push(Act::Play(true, Some(draw_field(draw))));
    }
}

fn carry(stage: &mut Stage) -> Act {
    if stage.carried {
        stage.carried = false;
        stage.landing = true;
        Act::Carry(false)
    } else {
        stage.carried = true;
        Act::Carry(true)
    }
}

fn draw_life(draw: &mut Draw, stage: &mut Stage, acts: &mut Vec<Act>) {
    if stage.carried && !stage.viewed && draw.chance(DROP) {
        acts.push(carry(stage));
        return;
    }
    if !stage.viewed && !stage.carried && draw.chance(PRELUDE) {
        if draw.chance(50) {
            acts.push(Act::Gesture(Some(Gesture::Pet), "pet"));
        } else {
            acts.push(carry(stage));
        }
        return;
    }
    if stage.watching && draw.chance(DOZE) {
        let mut settings = draw_settings(draw);
        settings.insert("dozeMs".to_owned(), json!(0));
        acts.push(Act::Configure(settings));
        return;
    }
    match draw.below(100) {
        0..=29 => acts.push(Act::View(draw_scene(draw, 5))),
        30..=49 => acts.push(draw_bubble(draw, stage)),
        50..=61 => acts.push(draw_bubble_gone(draw, stage)),
        62..=76 => {
            let (gesture, name) = *draw.pick(GESTURES);
            acts.push(Act::Gesture(gesture, name));
        }
        77..=79 => acts.push(Act::Gesture(None, UNKNOWN_GESTURE)),
        80..=87 => acts.push(Act::Configure(draw_settings(draw))),
        88..=94 => acts.push(carry(stage)),
        _ => {
            let on = draw.chance(70);
            if draw.chance(50) {
                if on {
                    play_on(draw, stage, acts);
                } else {
                    acts.push(Act::Play(false, None));
                }
            } else {
                let field = on.then(|| draw_field(draw));
                acts.push(Act::Yarn(on, field));
            }
        }
    }
}

fn draw_laser(draw: &mut Draw, stage: &mut Stage, acts: &mut Vec<Act>) {
    match draw.below(100) {
        0..=74 => acts.push(draw_pointer(draw, stage)),
        75..=77 => acts.push(Act::Play(false, None)),
        78..=80 => acts.push(draw_bubble(draw, stage)),
        81..=85 => acts.push(Act::View(draw_scene(draw, 20))),
        86 | 87 => acts.push(carry(stage)),
        88..=90 => acts.push(draw_gesture(draw)),
        91 => acts.push(Act::Yarn(false, None)),
        _ => {}
    }
}

fn draw_yarn(draw: &mut Draw, stage: &mut Stage, acts: &mut Vec<Act>) {
    match draw.below(100) {
        64..=66 => acts.push(Act::Yarn(false, None)),
        67 | 68 => acts.push(Act::Play(false, None)),
        69..=71 => play_on(draw, stage, acts),
        72..=76 => acts.push(draw_pointer(draw, stage)),
        77..=80 => acts.push(draw_bubble(draw, stage)),
        81..=84 => acts.push(draw_bubble_gone(draw, stage)),
        85..=89 => acts.push(Act::View(draw_scene(draw, 5))),
        90..=92 => acts.push(carry(stage)),
        93..=95 => acts.push(draw_gesture(draw)),
        96..=99 => acts.push(Act::Configure(draw_settings(draw))),
        _ => {}
    }
}

fn draw_stop(draw: &mut Draw, stage: &mut Stage) -> Act {
    match draw.below(4) {
        0 => Act::Yarn(false, None),
        1 => draw_bubble(draw, stage),
        2 => carry(stage),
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

fn draw_bubble(draw: &mut Draw, stage: &mut Stage) -> Act {
    stage.bubble_id = stage.bubble_id.saturating_add(1);
    let id = stage.bubble_id;
    let (kind_name, kind) = if draw.chance(80) {
        *draw.pick(KINDS)
    } else {
        (*draw.pick(OTHER_KINDS), CueKind::Other)
    };
    let (mood_name, mood) = if draw.chance(85) {
        *draw.pick(CUE_MOODS)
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

fn within(draw: &mut Draw, low: f64, high: f64) -> f64 {
    (low + (high - low) * f64::from(draw.below(1_000_001)) / 1_000_000.0).round()
}

fn draw_screens(draw: &mut Draw, scale: f64) -> Vec<Floor> {
    let mut floors = Vec::new();
    let mut right = *draw.pick(ORIGINS);
    for _ in 0..=draw.below(3) {
        let width = f64::from(*draw.pick(WIDTHS));
        let ground = *draw.pick(GROUNDS);
        let height = *draw.pick(HEIGHTS);
        if draw.chance(STAIRS) {
            let rise = if draw.chance(50) { STAIR } else { -STAIR };
            for stair in [0.0, 1.0, 2.0] {
                let ground = js::max(0.0, ground + rise * stair);
                floors.push(Floor {
                    left: right + width * stair / 3.0,
                    right: right + width * (stair + 1.0) / 3.0,
                    ground,
                    top: ground + height,
                });
            }
        } else {
            floors.push(Floor {
                left: right,
                right: right + width,
                ground,
                top: ground + height,
            });
        }
        right += width;
    }
    if draw.chance(LEDGE) {
        let width = 100.0 * scale;
        let left_side = draw.chance(50);
        let beside = if left_side {
            floors.first_mut()
        } else {
            floors.last_mut()
        };
        if let Some(beside) = beside {
            beside.top = js::max(beside.top, beside.ground + 800.0 * scale);
            let beside = *beside;
            let ground = beside.ground + 400.0 * scale;
            let (left, right) = if left_side {
                (beside.left - width, beside.left)
            } else {
                (beside.right, beside.right + width)
            };
            let ledge = Floor {
                left,
                right,
                ground,
                top: ground + 600.0,
            };
            floors.insert(if left_side { 0 } else { floors.len() }, ledge);
        }
    }
    floors
}

fn draw_field(draw: &mut Draw) -> Drawn {
    let scale = *draw.pick(SCALES);
    let mut floors = draw_screens(draw, scale);
    let origin = floors.first().map_or(0.0, |floor| floor.left);
    let right = floors.last().map_or(0.0, |floor| floor.right);
    let min = origin + 50.0 * scale;
    let max = right - 50.0 * scale;
    let ledge = ledge_side(scale, &floors).map(|leftwards| if leftwards { min } else { max });
    let boundary = floors
        .get(1..)
        .filter(|rest| !rest.is_empty() && draw.chance(10));
    let mut x = match (boundary, ledge) {
        (Some(rest), _) => draw.pick(rest).left + *draw.pick(NUDGES),
        (None, Some(edge)) if draw.chance(50) => {
            let reach = 600.0 * scale;
            within(draw, js::max(min, edge - reach), js::min(max, edge + reach))
        }
        _ => within(draw, min - 40.0, max + 40.0),
    };
    if draw.chance(30) {
        x += 0.5;
    }
    let top = floors.first().map_or(0.0, |floor| floor.top);
    let given = draw.chance(75);
    if given && draw.chance(20) {
        floors.reverse();
    }
    let field = Field {
        x,
        min,
        max,
        scale,
        top: draw.chance(85).then_some(top),
        left: draw.chance(85).then_some(origin),
        right: draw.chance(85).then_some(right),
        floors: if given { floors } else { Vec::new() },
        yarn_points: draw_points(draw),
    };
    if !draw.chance(5) {
        return drawn(field);
    }
    match draw.below(4) {
        0 => drawn(Field {
            scale: 0.0,
            ..field
        }),
        1 => drawn(Field {
            min: field.max,
            max: field.min,
            ..field
        }),
        2 => drawn(Field {
            x: *draw.pick(LOST),
            ..field
        }),
        _ => Drawn {
            field: None,
            javascript: json!("field"),
        },
    }
}

fn draw_points(draw: &mut Draw) -> Option<YarnPoints> {
    match draw.below(10) {
        0..=6 => Some(POINTS),
        7 | 8 => None,
        _ => Some(YarnPoints {
            near: [f64::NAN, 40.0],
            ..POINTS
        }),
    }
}

fn drawn(field: Field) -> Drawn {
    Drawn {
        javascript: field_object(&field),
        field: Some(field),
    }
}

fn field_object(field: &Field) -> Value {
    let mut object = Map::new();
    for (key, value) in [
        ("x", Some(field.x)),
        ("min", Some(field.min)),
        ("max", Some(field.max)),
        ("scale", Some(field.scale)),
        ("top", field.top),
        ("left", field.left),
        ("right", field.right),
    ] {
        if let Some(value) = value {
            object.insert(key.to_owned(), revivable(value));
        }
    }
    if !field.floors.is_empty() {
        let floors: Vec<Value> = field
            .floors
            .iter()
            .map(|floor| {
                json!({
                    "left": revivable(floor.left),
                    "right": revivable(floor.right),
                    "ground": revivable(floor.ground),
                    "top": revivable(floor.top),
                })
            })
            .collect();
        object.insert("floors".to_owned(), Value::Array(floors));
    }
    if let Some(points) = field.yarn_points {
        let pair = |[a, b]: [f64; 2]| json!([revivable(a), revivable(b)]);
        object.insert(
            "yarnPoints".to_owned(),
            json!({"near": pair(points.near), "far": pair(points.far), "belly": pair(points.belly)}),
        );
    }
    Value::Object(object)
}

fn edges(field: &Field) -> (f64, f64) {
    (
        field.left.unwrap_or(field.min - 50.0 * field.scale),
        field.right.unwrap_or(field.max + 50.0 * field.scale),
    )
}

fn floors_of(field: &Field) -> Vec<Floor> {
    field.valid_floors().unwrap_or_else(|| {
        let (left, right) = edges(field);
        vec![Floor {
            left,
            right,
            ground: 0.0,
            top: field.top.map_or(0.0, |top| js::max(0.0, top)),
        }]
    })
}

fn floor_under(floors: &[Floor], x: f64) -> Option<&Floor> {
    floors
        .iter()
        .find(|floor| x < floor.right)
        .or(floors.last())
}

fn fallback() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1820.0,
        scale: 0.5,
        top: Some(600.0),
        left: Some(0.0),
        right: Some(1920.0),
        floors: Vec::new(),
        yarn_points: None,
    }
}

fn nudge(draw: &mut Draw) -> f64 {
    f64::from(draw.below(21)) - 10.0
}

fn above(draw: &mut Draw, field: &Field, floors: &[Floor], x: f64) -> f64 {
    let ground = floor_under(floors, x).map_or(0.0, |floor| floor.ground);
    ground + 680.0 * field.scale + within(draw, 1.0, 100.0 * field.scale)
}

fn ledge_side(scale: f64, floors: &[Floor]) -> Option<bool> {
    let narrow =
        |floor: Option<&Floor>| floor.is_some_and(|floor| floor.right - floor.left < 300.0 * scale);
    match (narrow(floors.first()), narrow(floors.last())) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

fn draw_high(draw: &mut Draw, field: &Field, floors: &[Floor], cat: Option<f64>) -> Dot {
    let (left, right) = edges(field);
    let leftwards = match (ledge_side(field.scale, floors), cat) {
        (Some(leftwards), _) => leftwards,
        (None, Some(cat)) if draw.chance(50) => cat - left > right - cat,
        _ => draw.chance(50),
    };
    let inside = within(draw, 100.0 * field.scale, 300.0 * field.scale);
    let x = if leftwards {
        left + inside
    } else {
        right - inside
    };
    Dot {
        x,
        y: Some(above(draw, field, floors, x)),
        high: true,
    }
}

fn draw_pointer(draw: &mut Draw, stage: &mut Stage) -> Act {
    let fallback = fallback();
    let field = stage.field.as_ref().unwrap_or(&fallback);
    let floors = floors_of(field);
    if let Some(dot) = stage.dot
        && draw.chance(if dot.high { HELD } else { LINGER })
    {
        if draw.chance(VANISH) {
            stage.dot = None;
            return Act::Pointer(None, None);
        }
        let x = if dot.high { dot.x } else { dot.x + nudge(draw) };
        let y = if dot.high {
            let ground = floor_under(&floors, x).map_or(0.0, |floor| floor.ground);
            Some(ground + *draw.pick(LEVELS) * field.scale)
        } else if draw.chance(if stage.crouching { LIFT_CROUCH } else { LIFT }) {
            Some(above(draw, field, &floors, x))
        } else {
            dot.y.map(|y| y + nudge(draw))
        };
        stage.dot = Some(Dot { x, y, ..dot });
        return Act::Pointer(Some(x), y);
    }
    let (left, right) = edges(field);
    let ledge = ledge_side(field.scale, &floors).is_some();
    if draw.chance(if ledge { LEDGE_HIGH } else { HIGH }) {
        let dot = draw_high(draw, field, &floors, stage.cat);
        stage.dot = Some(dot);
        return Act::Pointer(Some(dot.x), dot.y);
    }
    let x = match draw.below(100) {
        0..=7 => None,
        8 | 9 => Some(*draw.pick(LOST)),
        10..=24 => {
            let floor = draw.pick(&floors);
            Some(if draw.chance(50) {
                floor.left
            } else {
                floor.right
            })
        }
        25..=44 => {
            let edge = if draw.chance(50) { left } else { right };
            let zone = 300.0 * field.scale;
            Some(within(draw, edge - zone, edge + zone))
        }
        _ => {
            let x = within(draw, left - 100.0, right + 100.0);
            Some(if draw.chance(50) { x + 0.5 } else { x })
        }
    };
    let y = match draw.below(100) {
        0..=39 => Some(0.0),
        40..=89 => floor_under(&floors, x.unwrap_or(field.x))
            .map(|floor| within(draw, floor.ground, floor.top + 50.0)),
        90..=94 => None,
        _ => Some(*draw.pick(MARKS)),
    };
    stage.dot = x.filter(|x| x.is_finite()).map(|x| Dot {
        x,
        y: y.filter(|y| y.is_finite()),
        high: false,
    });
    Act::Pointer(x, y)
}
