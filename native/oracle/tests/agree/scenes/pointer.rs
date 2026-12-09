use super::field::{
    BAND, EDGE_ZONE, LEDGE_WIDTH, LOST, TOO_HIGH, edges, floor_under, floors_of, ledge_side, within,
};
use super::{Act, Stage};
use pacha_core::director::Field;
use pacha_core::yarn::Floor;
use pacha_oracle::Draw;

const LINGER: u32 = 60;

const HELD: u32 = 85;

const LEVELS: &[f64] = &[700.0, 745.0, 778.0];

const LEDGE_HIGH: u32 = 60;

const VANISH: u32 = 4;

const LIFT: u32 = 10;

const LIFT_CROUCH: u32 = 30;

const HIGH: u32 = 25;

const MARKS: &[f64] = &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

const NUDGE: u32 = 10;

const BEYOND: f64 = 100.0;

const ABOVE_TOP: f64 = 50.0;

#[derive(Clone, Copy)]
pub(super) struct Dot {
    x: f64,
    y: Option<f64>,
    high: bool,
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
    f64::from(draw.below(2 * NUDGE + 1)) - f64::from(NUDGE)
}

fn above(draw: &mut Draw, field: &Field, floors: &[Floor], x: f64) -> f64 {
    let ground = floor_under(floors, x).map_or(0.0, |floor| floor.ground);
    ground + TOO_HIGH * field.scale + within(draw, 1.0, BAND * field.scale)
}

fn draw_high(draw: &mut Draw, field: &Field, floors: &[Floor], cat: Option<f64>) -> Dot {
    let (left, right) = edges(field);
    let leftwards = match (ledge_side(field.scale, floors), cat) {
        (Some(leftwards), _) => leftwards,
        (None, Some(cat)) if draw.chance(50) => cat - left > right - cat,
        _ => draw.chance(50),
    };
    let inside = within(draw, LEDGE_WIDTH * field.scale, EDGE_ZONE * field.scale);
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

pub(super) fn draw_pointer(draw: &mut Draw, stage: &mut Stage) -> Act {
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
            let zone = EDGE_ZONE * field.scale;
            Some(within(draw, edge - zone, edge + zone))
        }
        _ => {
            let x = within(draw, left - BEYOND, right + BEYOND);
            Some(if draw.chance(50) { x + 0.5 } else { x })
        }
    };
    let y = match draw.below(100) {
        0..=39 => Some(0.0),
        40..=89 => floor_under(&floors, x.unwrap_or(field.x))
            .map(|floor| within(draw, floor.ground, floor.top + ABOVE_TOP)),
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
