use super::Act;
use pacha_core::director::{Field, YarnPoints};
use pacha_core::yarn::Floor;
use pacha_oracle::Draw;
use serde_json::{Value, json};

const SETTING: u32 = 30;

const NAP_SOON: u32 = 60;

const LIMIT: f64 = 1.0;

const LATEST_DOZE: f64 = 1e15;

const DOZE_TEXT: &str = "20000";

const EQUAL_LEFTS: u32 = 25;

const SHORTER_FIRST: u32 = 70;

const SHARES: &[f64] = &[0.25, 0.5, 0.75];

const RISES: &[f64] = &[48.0, 120.0, 300.0];

const REJECTED: u32 = 12;

const SCALE: u32 = 20;

const SCALES: &[f64] = &[0.05, 3.0];

const SAME_BOUNDS: u32 = 25;

const FAR_X: u32 = 8;

const FAR: f64 = 10_000.0;

const INNER_EDGES: u32 = 10;

const INSET: f64 = 100.0;

const TOP: u32 = 10;

const TOPS: &[f64] = &[-100.0, f64::NAN];

const POINTS: u32 = 20;

const HUGE_POINT: f64 = 1e6;

const FAR_AWAY: u32 = 8;

const AWAY: f64 = 1e9;

const POINTER: u32 = 15;

const WAKE: u32 = 50;

const HIGH_DOT: f64 = 1e6;

pub(super) fn life(draw: &mut Draw, odd: bool) -> Option<Value> {
    (odd && draw.chance(SETTING)).then_some(Value::Null)
}

pub(super) fn doze(draw: &mut Draw, odd: bool) -> Option<Value> {
    if !odd || !draw.chance(SETTING) {
        return None;
    }
    Some(match draw.below(4) {
        0 => json!(0),
        1 => json!(-0.0),
        2 => json!(DOZE_TEXT),
        _ => json!(LATEST_DOZE),
    })
}

pub(super) fn limit(draw: &mut Draw, odd: bool, key: &str) -> Option<f64> {
    let chance = if key == "yarnAwakeMs" {
        NAP_SOON
    } else {
        SETTING
    };
    (odd && draw.chance(chance)).then_some(LIMIT)
}

pub(super) fn reshape(draw: &mut Draw, mut field: Field) -> Field {
    if draw.chance(EQUAL_LEFTS) {
        equal_lefts(draw, &mut field);
    }
    if draw.chance(REJECTED) {
        reject(draw, &mut field.floors);
    }
    if draw.chance(SCALE) {
        field.scale = *draw.pick(SCALES);
    }
    if draw.chance(SAME_BOUNDS) {
        field.max = field.min;
    }
    if draw.chance(FAR_X) {
        field.x = if draw.chance(50) {
            field.min - FAR
        } else {
            field.max + FAR
        };
    }
    if draw.chance(INNER_EDGES) {
        field.left = Some(field.min + INSET * field.scale);
        field.right = Some(field.max - INSET * field.scale);
    }
    if draw.chance(TOP) {
        field.top = Some(*draw.pick(TOPS));
    }
    if draw.chance(POINTS) {
        field.yarn_points = Some(points(draw));
    }
    if draw.chance(FAR_AWAY) {
        if draw.chance(50) {
            shift(&mut field, if draw.chance(50) { AWAY } else { -AWAY });
        } else {
            field.left = Some(-AWAY);
            field.right = Some(AWAY);
        }
    }
    field
}

fn equal_lefts(draw: &mut Draw, field: &mut Field) {
    let x = field.x;
    let under = field
        .floors
        .iter()
        .position(|floor| floor.left <= x && x < floor.right)
        .unwrap_or(0);
    let Some(&beside) = field.floors.get(under) else {
        return;
    };
    let share = *draw.pick(SHARES);
    let ground = beside.ground + *draw.pick(RISES);
    let other = Floor {
        left: beside.left,
        right: beside.left + (beside.right - beside.left) * share,
        ground,
        top: ground + (beside.top - beside.ground),
    };
    let at = if draw.chance(SHORTER_FIRST) {
        under
    } else {
        under + 1
    };
    field.floors.insert(at, other);
}

fn reject(draw: &mut Draw, floors: &mut [Floor]) {
    let Ok(count) = u32::try_from(floors.len()) else {
        return;
    };
    if count == 0 {
        return;
    }
    let index = usize::try_from(draw.below(count)).unwrap_or(0);
    let empty = draw.chance(50);
    if let Some(floor) = floors.get_mut(index) {
        if empty {
            floor.right = floor.left;
        } else {
            floor.top = floor.ground - 1.0;
        }
    }
}

fn points(draw: &mut Draw) -> YarnPoints {
    match draw.below(3) {
        0 => YarnPoints {
            near: [0.0, 0.0],
            far: [0.0, 0.0],
            belly: [0.0, 0.0],
        },
        1 => YarnPoints {
            near: [60.0, 40.0],
            far: [66.0, 44.0],
            belly: [70.0, 0.0],
        },
        _ => YarnPoints {
            near: [HUGE_POINT, HUGE_POINT],
            far: [-HUGE_POINT, HUGE_POINT],
            belly: [HUGE_POINT, 0.0],
        },
    }
}

fn shift(field: &mut Field, by: f64) {
    field.x += by;
    field.min += by;
    field.max += by;
    field.left = field.left.map(|left| left + by);
    field.right = field.right.map(|right| right + by);
    for floor in &mut field.floors {
        floor.left += by;
        floor.right += by;
    }
}

pub(super) fn pointer(draw: &mut Draw, odd: bool, near: f64) -> Option<Act> {
    if !odd || !draw.chance(POINTER) {
        return None;
    }
    Some(match draw.below(4) {
        0 => Act::Pointer(Some(f64::INFINITY), Some(0.0)),
        1 => Act::Pointer(Some(f64::NEG_INFINITY), Some(0.0)),
        2 => Act::Pointer(Some(near), Some(f64::NAN)),
        _ => Act::Pointer(Some(near), Some(HIGH_DOT)),
    })
}

pub(super) fn wake(draw: &mut Draw, odd: bool, attitude: Option<&str>) -> Option<Act> {
    (odd && attitude == Some("yarnNap") && draw.chance(WAKE)).then_some(Act::Yarn(false, None))
}
