use super::reading::{Seen, has, kept_floors};
use crate::place::Counts;
use crate::scenes::{Act, LIMIT_MS};
use crate::track::commands;
use pacha_core::director::Field;
use serde_json::Value;

const TINY: f64 = 0.1;

const NAP_MS: f64 = 2_000.0;

pub(super) fn read(counts: &mut Counts, seen: &Seen) {
    let list: Vec<&Value> = commands(seen.after).collect();
    match seen.act {
        Act::Play(true, drawn) | Act::Yarn(true, drawn)
            if has(&list, "playing") || has(&list, "yarnPlaying") =>
        {
            if let Some(field) = drawn.as_ref().and_then(|drawn| drawn.field.as_ref()) {
                read_started_field(counts, field);
            }
        }
        Act::Pointer(x, y) if seen.track.laser().is_some() => {
            if [x, y]
                .into_iter()
                .flatten()
                .any(|value| value.is_infinite())
            {
                counts.add("infinite pointer");
            }
        }
        Act::Tick => {
            let (due, _) = seen.deadlines();
            if let (Some(game), Some(due)) = (seen.track.running(), due) {
                if has(&list, "played") && game.laser && due <= game.started_at + LIMIT_MS {
                    counts.add("immediate end");
                }
                let napping = seen.after.get("attitude").and_then(Value::as_str) == Some("yarnNap");
                if napping
                    && seen.attitude_before() != Some("yarnNap")
                    && !game.laser
                    && due < game.started_at + NAP_MS
                {
                    counts.add("immediate nap");
                }
            }
        }
        _ => {}
    }
}

#[expect(
    clippy::float_cmp,
    reason = "two floors start from the same edge when a.left - b.left is 0, as in the JavaScript sort"
)]
fn read_started_field(counts: &mut Counts, field: &Field) {
    match kept_floors(field) {
        Some(floors) => {
            if floors
                .windows(2)
                .any(|pair| matches!(pair, [first, second] if first.left == second.left))
            {
                counts.add("equal lefts");
            }
        }
        None if !field.floors.is_empty() => counts.add("rejected floors"),
        None => {}
    }
    if field.scale < TINY {
        counts.add("tiny scale");
    }
    if field.x.is_finite() && (field.x < field.min || field.x > field.max) {
        counts.add("outside x");
    }
}
