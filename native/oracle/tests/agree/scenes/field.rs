use super::{Drawn, odd};
use crate::play::EDGE_ZONE;
use pacha_core::director::{Field, YarnPoints};
use pacha_core::js;
use pacha_core::yarn::Floor;
use pacha_oracle::{Draw, revivable};
use serde_json::{Map, Value, json};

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

const LEDGE: u32 = 50;

const STAIRS: u32 = 20;

const STAIR: f64 = 24.0;

const NUDGES: &[f64] = &[-0.5, 0.0, 0.5];

pub(super) const LOST: &[f64] = &[f64::NAN, f64::INFINITY];

const EDGE_MARGIN: f64 = 50.0;

const X_OVERSHOOT: f64 = 40.0;

pub(super) const BAND: f64 = 100.0;

pub(super) const LEDGE_WIDTH: f64 = 100.0;

const LEDGE_RISE: f64 = 400.0;

const LEDGE_HEIGHTS: &[f64] = &[600.0, 150.0];

const BESIDE_LEDGE_HEIGHT: f64 = 800.0;

const NEAR_LEDGE: f64 = 600.0;

pub(super) fn within(draw: &mut Draw, low: f64, high: f64) -> f64 {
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
        let width = LEDGE_WIDTH * scale;
        let left_side = draw.chance(50);
        let beside = if left_side {
            floors.first_mut()
        } else {
            floors.last_mut()
        };
        if let Some(beside) = beside {
            beside.top = js::max(beside.top, beside.ground + BESIDE_LEDGE_HEIGHT * scale);
            let beside = *beside;
            let ground = beside.ground + LEDGE_RISE * scale;
            let (left, right) = if left_side {
                (beside.left - width, beside.left)
            } else {
                (beside.right, beside.right + width)
            };
            let ledge = Floor {
                left,
                right,
                ground,
                top: ground + *draw.pick(LEDGE_HEIGHTS),
            };
            floors.insert(if left_side { 0 } else { floors.len() }, ledge);
        }
    }
    floors
}

pub(super) fn draw_field(draw: &mut Draw, odd: bool) -> Drawn {
    let scale = *draw.pick(SCALES);
    let mut floors = draw_screens(draw, scale);
    let origin = floors.first().map_or(0.0, |floor| floor.left);
    let right = floors.last().map_or(0.0, |floor| floor.right);
    let min = origin + EDGE_MARGIN * scale;
    let max = right - EDGE_MARGIN * scale;
    let ledge = ledge_side(scale, &floors).map(|leftwards| if leftwards { min } else { max });
    let boundary = floors
        .get(1..)
        .filter(|rest| !rest.is_empty() && draw.chance(10));
    let mut x = match (boundary, ledge) {
        (Some(rest), _) => draw.pick(rest).left + *draw.pick(NUDGES),
        (None, Some(edge)) if draw.chance(50) => {
            let reach = NEAR_LEDGE * scale;
            within(draw, js::max(min, edge - reach), js::min(max, edge + reach))
        }
        _ => within(draw, min - X_OVERSHOOT, max + X_OVERSHOOT),
    };
    if draw.chance(30) {
        x += 0.5;
    }
    let top = floors.first().map_or(0.0, |floor| floor.top);
    let given = draw.chance(75);
    if given && draw.chance(20) {
        shuffle(draw, &mut floors);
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
    let field = if odd {
        odd::reshape(draw, field)
    } else {
        field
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

fn shuffle(draw: &mut Draw, floors: &mut [Floor]) {
    for last in (1..floors.len()).rev() {
        let below = u32::try_from(last + 1).unwrap_or(u32::MAX);
        let other = usize::try_from(draw.below(below)).unwrap_or(last);
        floors.swap(last, other);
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

pub(super) fn edges(field: &Field) -> (f64, f64) {
    (
        field.left.unwrap_or(field.min - EDGE_MARGIN * field.scale),
        field.right.unwrap_or(field.max + EDGE_MARGIN * field.scale),
    )
}

pub(super) fn floors_of(field: &Field) -> Vec<Floor> {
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

pub(super) fn floor_under(floors: &[Floor], x: f64) -> Option<&Floor> {
    floors
        .iter()
        .find(|floor| x < floor.right)
        .or(floors.last())
}

pub(super) fn ledge_side(scale: f64, floors: &[Floor]) -> Option<bool> {
    let narrow = |floor: Option<&Floor>| {
        floor.is_some_and(|floor| floor.right - floor.left < EDGE_ZONE * scale)
    };
    match (narrow(floors.first()), narrow(floors.last())) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}
