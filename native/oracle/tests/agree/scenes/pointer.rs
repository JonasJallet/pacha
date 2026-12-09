use super::field::{BAND, LEDGE_WIDTH, LOST, edges, floor_under, floors_of, ledge_side, within};
use super::{Act, Round, odd};
use crate::play::{EDGE_ZONE, FLEE, TOO_HIGH};
use crate::track::{Spot, Track};
use pacha_core::director::Field;
use pacha_core::js;
use pacha_core::yarn::Floor;
use pacha_oracle::Draw;

const LINGER: u32 = 60;

const HELD: u32 = 85;

const LEVELS: &[f64] = &[700.0, 745.0, 778.0];

const LEDGE_HIGH: u32 = 80;

const VANISH: u32 = 4;

const LIFT: u32 = 10;

const LIFT_CROUCH: u32 = 70;

const CLING: u32 = 80;

const CLIMB_AGAIN: u32 = 30;

const AGAIN_HEIGHT: f64 = 30.0;

const CLING_LOW: f64 = 61.0;

const CLING_HIGH: f64 = 119.0;

const WALL_LOST: u32 = 20;

const LOSE: u32 = 20;

const ACROSS: u32 = 8;

const RAISE: u32 = 50;

const OUT_OF_REACH: u32 = 40;

const UNWATCH: u32 = 30;

const CLIMB_MAX: f64 = 260.0;

const HIGH: u32 = 25;

const MARKS: &[f64] = &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

const NUDGE: u32 = 10;

const BEYOND: f64 = 100.0;

const ABOVE_TOP: f64 = 50.0;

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

fn draw_high(draw: &mut Draw, field: &Field, floors: &[Floor], cat: Option<f64>) -> (f64, f64) {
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
    (x, above(draw, field, floors, x))
}

fn draw_cling(draw: &mut Draw, field: &Field, floors: &[Floor], dot: Spot, cat: f64) -> Act {
    if draw.chance(WALL_LOST) {
        return Act::Pointer(None, None);
    }
    let floor = floor_under(floors, cat);
    let ground = floor.map_or(0.0, |floor| floor.ground);
    let top = floor.map_or(0.0, |floor| floor.top);
    let limit = js::max(ground, js::min(top, ground + CLIMB_MAX * field.scale));
    let x = dot.x + nudge(draw);
    let above = dot.y.map_or(0.0, |y| (y - limit) / field.scale);
    let height = if draw.chance(CLIMB_AGAIN) {
        AGAIN_HEIGHT
    } else if (above - CLING_LOW).abs() > (above - CLING_HIGH).abs() {
        CLING_LOW
    } else {
        CLING_HIGH
    };
    Act::Pointer(Some(x), Some(limit + height * field.scale))
}

fn draw_raise(draw: &mut Draw, field: &Field, floors: &[Floor]) -> Option<Act> {
    let zone = EDGE_ZONE * field.scale;
    let high = TOO_HIGH * field.scale;
    let left = field
        .left
        .map_or(field.min, |left| js::min(left, field.min))
        + zone
        + 1.0;
    let right = field
        .right
        .map_or(field.max, |right| js::max(right, field.max))
        - zone
        - 1.0;
    let tall: Vec<(f64, f64, &Floor)> = floors
        .iter()
        .filter(|floor| floor.top - floor.ground > high + 1.0)
        .map(|floor| {
            (
                js::max(floor.left, left),
                js::min(floor.right - 1.0, right),
                floor,
            )
        })
        .filter(|(from, to, _)| from < to)
        .collect();
    if tall.is_empty() {
        return None;
    }
    let &(from, to, floor) = draw.pick(&tall);
    let x = within(draw, from, to);
    let y = floor.ground + high + within(draw, 1.0, floor.top - floor.ground - high);
    Some(Act::Pointer(Some(x), Some(y)))
}

#[expect(
    clippy::float_cmp,
    reason = "a run to the side of the game targets its bound exactly"
)]
fn beyond(draw: &mut Draw, field: &Field, cat: f64) -> Option<Act> {
    let side = if cat == field.min {
        -1.0
    } else if cat == field.max {
        1.0
    } else {
        return None;
    };
    let away = (FLEE + within(draw, 1.0, BAND)) * field.scale;
    Some(Act::Pointer(Some(cat + side * away), Some(0.0)))
}

fn two_floors_left(floors: &[Floor], cat: f64) -> Option<&Floor> {
    let under = floors
        .iter()
        .position(|floor| cat < floor.right)
        .unwrap_or(floors.len().saturating_sub(1));
    floors.get(under.checked_sub(2)?)
}

fn draw_aimed(
    draw: &mut Draw,
    track: &Track,
    field: &Field,
    floors: &[Floor],
) -> Option<(Act, bool)> {
    if track.wall()
        && let (Some(dot), Some(cat)) = (track.dot(), track.cat())
        && draw.chance(CLING)
    {
        return Some((draw_cling(draw, field, floors, dot, cat), false));
    }
    if let (Some(game), Some(cat)) = (track.laser(), track.cat())
        && draw.chance(OUT_OF_REACH)
        && let Some(act) = beyond(draw, &game.field, cat)
    {
        return Some((act, false));
    }
    let dot = track.dot()?;
    match track.pose() {
        Some("curious") if draw.chance(UNWATCH) => {
            let act = if draw.chance(50) {
                Act::Pointer(None, None)
            } else {
                Act::Pointer(Some(dot.x + nudge(draw)), Some(0.0))
            };
            Some((act, false))
        }
        Some("crouch") if draw.chance(RAISE) => {
            draw_raise(draw, field, floors).map(|act| (act, true))
        }
        _ => None,
    }
}

fn draw_linger(
    draw: &mut Draw,
    track: &Track,
    field: &Field,
    floors: &[Floor],
    dot: Spot,
    high: bool,
) -> Act {
    let watching = matches!(track.pose(), Some("crouch" | "curious"));
    if draw.chance(if watching { LOSE } else { VANISH }) {
        return Act::Pointer(None, None);
    }
    let x = if high { dot.x } else { dot.x + nudge(draw) };
    let y = if high {
        let ground = floor_under(floors, x).map_or(0.0, |floor| floor.ground);
        Some(ground + *draw.pick(LEVELS) * field.scale)
    } else if draw.chance(if track.pose() == Some("crouch") {
        LIFT_CROUCH
    } else {
        LIFT
    }) {
        Some(above(draw, field, floors, x))
    } else {
        dot.y.map(|y| y + nudge(draw))
    };
    Act::Pointer(Some(x), y)
}

fn draw_fresh(draw: &mut Draw, field: &Field, floors: &[Floor], cat: Option<f64>) -> (Act, bool) {
    if let Some(floor) = cat.and_then(|cat| two_floors_left(floors, cat))
        && draw.chance(ACROSS)
    {
        let x = within(draw, floor.left, floor.right);
        return (Act::Pointer(Some(x), Some(floor.ground)), false);
    }
    let (left, right) = edges(field);
    let ledge = ledge_side(field.scale, floors).is_some();
    if draw.chance(if ledge { LEDGE_HIGH } else { HIGH }) {
        let (x, y) = draw_high(draw, field, floors, cat);
        return (Act::Pointer(Some(x), Some(y)), true);
    }
    let x = match draw.below(100) {
        0..=7 => None,
        8 | 9 => Some(*draw.pick(LOST)),
        10..=24 => {
            let floor = draw.pick(floors);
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
        40..=89 => floor_under(floors, x.unwrap_or(field.x))
            .map(|floor| within(draw, floor.ground, floor.top + ABOVE_TOP)),
        90..=94 => None,
        _ => Some(*draw.pick(MARKS)),
    };
    (Act::Pointer(x, y), false)
}

pub(super) fn draw_pointer(draw: &mut Draw, round: &mut Round) -> Act {
    let fallback = fallback();
    let field = round.track.field().unwrap_or(&fallback);
    if round.odd {
        let near = round
            .track
            .dot()
            .map(|dot| dot.x)
            .or(round.track.cat())
            .unwrap_or(field.x);
        if let Some(act) = odd::pointer(draw, near) {
            round.stage.high = false;
            return act;
        }
    }
    let floors = floors_of(field);
    if let Some((act, high)) = draw_aimed(draw, round.track, field, &floors) {
        round.stage.high = high;
        return act;
    }
    let high = round.stage.high;
    if let Some(dot) = round.track.dot()
        && draw.chance(if high { HELD } else { LINGER })
    {
        return draw_linger(draw, round.track, field, &floors, dot, high);
    }
    let (act, high) = draw_fresh(draw, field, &floors, round.track.cat());
    round.stage.high = high;
    act
}
