use super::{RADIUS, REACH, base, flat, kind, name, path, plain, points, started, timed};
use crate::director::{T0, number, of, plays, poses, truthy};
use pacha_core::director::{Field, YarnPoints};
use pacha_core::js;
use pacha_core::yarn::ROLL_MAX;
use serde_json::{Value, json};

struct State {
    at: f64,
    command: Value,
    x: Option<f64>,
    right: bool,
}

fn track(list: Vec<(f64, Value)>) -> Vec<State> {
    let mut x = None;
    let mut right = false;
    list.into_iter()
        .map(|(at, command)| {
            if kind(&command) == "move" || kind(&command) == "leap" {
                x = command.get("x").and_then(Value::as_f64);
            }
            if kind(&command) == "face" {
                right = command
                    .get("right")
                    .and_then(Value::as_bool)
                    .unwrap_or_default();
            }
            State {
                at,
                command,
                x,
                right,
            }
        })
        .collect()
}

fn occurrences(list: &[State], pose: &str) -> Vec<usize> {
    list.iter()
        .enumerate()
        .filter(|(_, item)| kind(&item.command) == "pose" && name(&item.command) == pose)
        .map(|(index, _)| index)
        .collect()
}

fn found_after(
    states: &[State],
    after: Option<usize>,
    wanted: impl Fn(&State) -> bool,
) -> Option<(usize, &State)> {
    states
        .iter()
        .enumerate()
        .find(|(index, item)| after.is_some_and(|after| *index > after) && wanted(item))
}

#[expect(
    clippy::float_cmp,
    reason = "numbers compare as with === in JavaScript"
)]
fn check_juggle(states: &[State], index: usize, start: f64) -> bool {
    let (x, right) = states
        .get(index)
        .map_or((None, false), |state| (state.x, state.right));
    let cat = x.unwrap_or(start);
    let spot = |[dx, dy]: [f64; 2]| (cat + if right { -dx } else { dx }, dy);
    let near = spot(points().near);
    let far = spot(points().far);
    let play = found_after(states, Some(index), |item| {
        kind(&item.command) == "play" && name(&item.command) == "swatUp"
    });
    assert!(play.is_some(), "it starts juggling");
    let play_at = play.map_or(f64::NAN, |(_, item)| item.at);
    let juggled = found_after(states, Some(index), |item| {
        item.at == play_at && kind(&item.command) == "ball"
    })
    .map(|(_, item)| path(&item.command));
    assert!(juggled.is_some(), "a ball path comes with the juggling");
    let juggled = juggled.unwrap_or_default();
    let last = juggled.last().map_or(f64::NAN, |&[ms, _, _]| ms);
    assert!(
        (3000.0..=6000.0).contains(&last) && last % 600.0 == 0.0,
        "juggled for {last} ms"
    );
    for &[ms, bx, by] in &juggled {
        if ms % 300.0 == 0.0 {
            let expected = if (ms / 300.0) % 2.0 == 0.0 { near } else { far };
            assert!(
                (bx - expected.0).abs() <= 1.0 && (by - expected.1).abs() <= 1.0,
                "at {ms} ms the ball is at {bx}, {by}, not {}, {}",
                expected.0,
                expected.1
            );
        } else if ms % 300.0 == 150.0 {
            assert!(
                by > js::max(near.1, far.1),
                "between two touches the ball flies: {by} at {ms} ms"
            );
        }
    }
    let stop = found_after(states, play.map(|(at, _)| at), |item| {
        kind(&item.command) == "stop" && name(&item.command) == "swatUp"
    });
    let end = states.last().map_or(f64::NAN, |item| item.at);
    if stop.is_none() && play_at + last > end {
        return right;
    }
    assert!(
        stop.is_some_and(|(_, item)| item.at - play_at == last),
        "it stops juggling on the last touch"
    );
    let drop = found_after(states, stop.map(|(at, _)| at), |item| {
        kind(&item.command) == "ball"
    })
    .map_or_default(|(_, item)| path(&item.command));
    assert_eq!(
        drop.last().map(|&[_, _, y]| y),
        Some(0.0),
        "the ball falls back to the floor"
    );
    right
}

#[test]
fn a1_it_juggles_the_ball_with_both_paws_a_touch_every_300_ms() {
    let mut director = started(base(), &flat(), 3);
    let states = track(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    let found = occurrences(&states, "sitPlay");
    assert!(!found.is_empty(), "it juggles");
    for index in found {
        check_juggle(&states, index, flat().x);
    }
}

#[test]
fn facing_right_the_contact_points_are_mirrored() {
    let mut sides: Vec<bool> = Vec::new();
    for seed in 1..=12 {
        if sides.len() >= 2 {
            break;
        }
        let mut director = started(base(), &flat(), seed);
        let states = track(timed(&mut director, T0 + 1000.0, T0 + 121_000.0));
        for index in occurrences(&states, "sitPlay") {
            let side = check_juggle(&states, index, flat().x);
            if !sides.contains(&side) {
                sides.push(side);
            }
        }
    }
    sides.sort_unstable();
    assert_eq!(sides, [false, true], "juggles facing both ways");
}

#[test]
#[expect(
    clippy::float_cmp,
    reason = "numbers compare as with === in JavaScript"
)]
fn a2_lying_flat_it_nibbles_the_ball_between_its_paws() {
    let mut director = started(base(), &flat(), 3);
    let states = track(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    let found = occurrences(&states, "belly");
    assert!(!found.is_empty(), "it nibbles");
    for index in found {
        let State { x, right, at, .. } = states[index];
        let belly = points().belly[0];
        let spot = x.unwrap_or(flat().x) + if right { -belly } else { belly };
        let nibbled = states
            .iter()
            .enumerate()
            .find(|(i, item)| *i >= index && item.at == at && kind(&item.command) == "ball")
            .map(|(_, item)| path(&item.command));
        assert!(nibbled.is_some(), "the ball goes between its paws");
        let nibbled = nibbled.unwrap();
        let held: Vec<[f64; 3]> = nibbled
            .iter()
            .copied()
            .filter(|&[ms, _, _]| ms >= 300.0)
            .collect();
        assert!(
            held.iter()
                .all(|&[_, bx, by]| (bx - spot).abs() <= 4.0 && by == 0.0),
            "{}",
            json!(held.iter().take(3).collect::<Vec<_>>())
        );
        let total = nibbled.last().unwrap()[0];
        let lasted = total - 300.0;
        assert!(
            (2950.0..=6000.0).contains(&lasted),
            "nibbled for {lasted} ms"
        );
        let nibble = states.iter().enumerate().find(|(i, item)| {
            *i > index && kind(&item.command) == "play" && name(&item.command) == "nibble"
        });
        assert!(nibble.is_some(), "nibble is played");
        if at + total > T0 + 171_000.0 {
            continue;
        }
        let stand = states.iter().enumerate().position(|(i, item)| {
            i > index && kind(&item.command) == "pose" && name(&item.command) == "stand"
        });
        let rolled = found_after(&states, stand, |item| kind(&item.command) == "ball");
        assert!(
            stand.is_some_and(|stand| stand > index) && rolled.is_some(),
            "then it gets up and sends the ball rolling"
        );
    }
}

#[test]
fn near_an_edge_it_does_not_juggle_into_the_wall() {
    let far = YarnPoints {
        near: [-120.0, 40.0],
        far: [-126.0, 44.0],
        belly: [-130.0, 0.0],
    };
    for seed in 1..=20 {
        let field = Field {
            x: flat().min,
            yarn_points: Some(far),
            ..flat()
        };
        let mut director = started(base(), &field, seed);
        for (_, command) in timed(&mut director, T0 + 1000.0, T0 + 61_000.0) {
            if kind(&command) == "ball" {
                let rolled = path(&command);
                assert!(
                    rolled
                        .iter()
                        .all(|&[_, x, _]| (RADIUS..=2000.0 - RADIUS).contains(&x)),
                    "seed {seed}: {}",
                    json!(rolled.iter().take(2).collect::<Vec<_>>())
                );
            }
        }
    }
}

#[test]
fn without_contact_points_it_only_pounces_and_swats() {
    let mut director = started(
        base(),
        &Field {
            yarn_points: None,
            ..flat()
        },
        3,
    );
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    let posed = poses(&commands);
    assert!(
        !posed.contains(&"sitPlay") && !posed.contains(&"belly"),
        "{}",
        posed.join(",")
    );
    assert!(plays(&commands).contains(&"pounce") && plays(&commands).contains(&"swat"));
}

#[test]
fn it_never_rolls_onto_its_back_any_more() {
    let mut director = started(base(), &flat(), 3);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    assert!(!poses(&commands).contains(&"back"));
    assert!(
        !plays(&commands)
            .iter()
            .any(|name| *name == "bat" || *name == "kick")
    );
    assert!(
        !of(&commands, "ball")
            .iter()
            .any(|command| truthy(&command["hold"]))
    );
}

#[test]
fn now_and_then_it_sits_to_watch_the_ball() {
    let mut director = started(base(), &flat(), 3);
    let list = timed(&mut director, T0 + 1000.0, T0 + 171_000.0);
    let sit = list
        .iter()
        .position(|(_, command)| kind(command) == "pose" && name(command) == "sit");
    assert!(sit.is_some(), "it sits during the game");
    let sit = sit.unwrap();
    let next = list
        .iter()
        .enumerate()
        .position(|(index, (_, command))| index > sit && kind(command) == "pose")
        .unwrap();
    let waited = list[next].0 - list[sit].0;
    assert!(
        (2000.0..=4000.0).contains(&waited),
        "it watches for {waited} ms"
    );
    assert!(director.yarning(), "the game goes on");
}

#[test]
fn no_run_is_longer_than_the_longest_roll() {
    let mut director = started(base(), &flat(), 3);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    let mut here = flat().x;
    for command in &commands {
        if kind(command) == "move" {
            let x = number(command, "x");
            assert!(
                (x - here).abs() <= ROLL_MAX + REACH + 1.0,
                "from {here} to {x}"
            );
            here = x;
        } else if kind(command) == "leap" {
            here = number(command, "x");
        }
    }
}
