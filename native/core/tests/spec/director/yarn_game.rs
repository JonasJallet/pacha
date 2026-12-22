use super::{T0, count, drain, moves, named, number, of, plays, poses, truthy, working};
use pacha_core::director::{
    Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Field, Life, Scene, YarnPoints,
};
use pacha_core::js;
use pacha_core::yarn::{self, Floor, ROLL_MAX, ROLL_MIN};
use serde_json::{Value, json};

const SCALE: f64 = 0.5;
const REACH: f64 = 100.0 * SCALE;
const RADIUS: f64 = yarn::RADIUS * SCALE;

fn points() -> YarnPoints {
    YarnPoints {
        near: [-60.0, 40.0],
        far: [-66.0, 44.0],
        belly: [-70.0, 0.0],
    }
}

pub(super) fn flat() -> Field {
    Field {
        x: 700.0,
        min: 100.0,
        max: 1880.0,
        scale: SCALE,
        top: Some(600.0),
        left: Some(0.0),
        right: Some(2000.0),
        floors: vec![Floor {
            left: 0.0,
            right: 2000.0,
            ground: 0.0,
            top: 600.0,
        }],
        yarn_points: Some(points()),
    }
}

pub(super) fn stepped() -> Field {
    Field {
        floors: vec![
            Floor {
                left: 0.0,
                right: 1000.0,
                ground: 0.0,
                top: 600.0,
            },
            Floor {
                left: 1000.0,
                right: 2000.0,
                ground: 48.0,
                top: 648.0,
            },
        ],
        ..flat()
    }
}

pub(super) fn permission() -> Cue {
    Cue {
        id: 1,
        kind: CueKind::Permission,
        mood: CueMood::Waiting,
    }
}

fn field_ground_at(field: &Field, x: f64) -> f64 {
    field
        .floors
        .iter()
        .find(|floor| x < floor.right)
        .or(field.floors.last())
        .map_or(0.0, |floor| floor.ground)
}

pub(super) fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Frozen,
        doze_ms: 20_000.0,
        ..DirectorSettings::default()
    }
}

pub(super) fn new_director(settings: DirectorSettings, seed: u32) -> Director {
    Director::new(settings, seed, false)
}

pub(super) fn timed(director: &mut Director, from: f64, until: f64) -> Vec<(f64, Value)> {
    let mut out: Vec<(f64, Value)> = drain(director)
        .into_iter()
        .map(|command| (from, command))
        .collect();
    for _ in 0..50_000 {
        let Some(next) = director.next_deadline() else {
            break;
        };
        if next > until {
            break;
        }
        director.tick(next);
        out.extend(drain(director).into_iter().map(|command| (next, command)));
    }
    director.tick(until);
    out.extend(drain(director).into_iter().map(|command| (until, command)));
    out
}

pub(super) fn plain(list: Vec<(f64, Value)>) -> Vec<Value> {
    list.into_iter().map(|(_, command)| command).collect()
}

fn kind(command: &Value) -> &str {
    command
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn name(command: &Value) -> &str {
    command
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn started(settings: DirectorSettings, field: &Field, seed: u32) -> Director {
    let mut director = new_director(settings, seed);
    director.view(&working(), T0);
    director.drain();
    director.yarn(true, Some(field), T0 + 1000.0);
    director
}

pub(super) fn path(command: &Value) -> Vec<[f64; 3]> {
    command
        .get("path")
        .and_then(Value::as_array)
        .map_or_default(|points| {
            points
                .iter()
                .map(|point| {
                    let at = |index: usize| point.get(index).and_then(Value::as_f64);
                    [at(0), at(1), at(2)].map(|value| value.unwrap_or(f64::NAN))
                })
                .collect()
        })
}

fn span(path: &[[f64; 3]]) -> f64 {
    match (path.first(), path.last()) {
        (Some(&[_, first, _]), Some(&[_, last, _])) => (last - first).abs(),
        _ => f64::NAN,
    }
}

#[test]
fn the_yarn_game_starts_the_cat_stands_up_and_the_ball_rolls_away() {
    let mut director = started(base(), &flat(), 3);
    let commands = drain(&mut director);
    assert_eq!(
        commands[0]["type"], "yarnPlaying",
        "it first tells the view that the game starts"
    );
    assert!(
        poses(&commands).contains(&"stand"),
        "{}",
        poses(&commands).join(",")
    );
    let balls = of(&commands, "ball");
    assert!(
        balls.first().is_some_and(|ball| ball["path"].is_array()),
        "{}",
        json!(balls.first())
    );
    let rolled = span(&path(balls[0]));
    assert!(
        (ROLL_MIN - 1.0..=ROLL_MAX + 1.0).contains(&rolled),
        "rolled {rolled}"
    );
    assert_eq!(director.attitude(), Some(Attitude::Play));
    assert!(director.yarning());
}

#[test]
fn the_cat_runs_to_the_ball_and_stops_within_paw_reach() {
    let mut director = started(base(), &flat(), 3);
    let first = drain(&mut director);
    let end = *path(of(&first, "ball")[0]).last().unwrap();
    let commands = plain(timed(
        &mut director,
        T0 + 1000.0,
        T0 + 1000.0 + end[0] + 400.0,
    ));
    let moves = of(&commands, "move");
    assert!(!moves.is_empty(), "it runs");
    let side = if end[1] > flat().x { 1.0 } else { -1.0 };
    assert!(
        (number(moves[0], "x") - (end[1] - side * REACH)).abs() <= 2.0,
        "stops at {}, ball at {}",
        moves[0]["x"],
        end[1]
    );
    let faces: Vec<Value> = of(&commands, "face")
        .into_iter()
        .map(|command| command["right"].clone())
        .collect();
    assert_eq!(faces.last(), Some(&json!(side > 0.0)), "it faces the ball");
}

#[test]
fn at_the_ball_it_pounces_swats_juggles_or_nibbles() {
    let mut director = started(base(), &flat(), 3);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
    let played = plays(&commands);
    let mut distinct: Vec<&str> = Vec::new();
    for item in &played {
        if !distinct.contains(item) {
            distinct.push(item);
        }
    }
    for wanted in ["pounce", "swat", "swatUp", "nibble", "wiggle"] {
        assert!(
            played.contains(&wanted),
            "{wanted} in {}",
            distinct.join(",")
        );
    }
    for pose in ["sitPlay", "belly", "crouch"] {
        assert!(poses(&commands).contains(&pose), "{pose}");
    }
}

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

#[test]
fn after_yarnawakems_it_curls_up_against_the_ball_and_sleeps_until_stopped() {
    let mut director = started(
        DirectorSettings {
            yarn_awake_ms: 20_000.0,
            life: Life::Lively,
            ..base()
        },
        &flat(),
        3,
    );
    timed(&mut director, T0 + 1000.0, T0 + 40_000.0);
    assert_eq!(director.attitude(), Some(Attitude::YarnNap));
    assert!(director.yarning(), "the game is still open");
    let later = plain(timed(&mut director, T0 + 40_000.0, T0 + 640_000.0));
    let moved: Vec<&Value> = of(&later, "move")
        .into_iter()
        .chain(of(&later, "leap"))
        .chain(of(&later, "ball"))
        .collect();
    assert_eq!(moved, Vec::<&Value>::new(), "it no longer moves");
    assert!(
        plays(&later).contains(&"snooze"),
        "it breathes in its sleep"
    );
}

#[test]
fn it_naps_in_a_loaf_next_to_the_ball() {
    let mut director = started(
        DirectorSettings {
            yarn_awake_ms: 20_000.0,
            ..base()
        },
        &flat(),
        3,
    );
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 40_000.0));
    let posed = poses(&commands);
    assert_eq!(posed.last(), Some(&"loaf"));
    let balls = of(&commands, "ball");
    let rest = path(balls[balls.len() - 1]).last().unwrap()[1];
    let mut here = flat().x;
    for command in &commands {
        if kind(command) == "move" || kind(command) == "leap" {
            here = number(command, "x");
        }
    }
    assert!(
        (here - rest).abs() <= 2.0 * REACH,
        "cat at {here}, ball at {rest}"
    );
}

#[test]
fn a_click_during_the_nap_wakes_it_with_a_stretch() {
    let mut director = started(
        DirectorSettings {
            yarn_awake_ms: 20_000.0,
            ..base()
        },
        &flat(),
        3,
    );
    timed(&mut director, T0 + 1000.0, T0 + 40_000.0);
    director.yarn(false, None, T0 + 41_000.0);
    let commands = plain(timed(&mut director, T0 + 41_000.0, T0 + 42_000.0));
    assert_eq!(of(&commands, "yarnPlayed").len(), 1);
    assert!(
        plays(&commands).contains(&"stretch"),
        "{}",
        plays(&commands).join(",")
    );
    assert!(poses(&commands).contains(&"sit"));
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert!(!director.yarning());
}

#[test]
fn a_bubble_ends_the_game_in_every_phase() {
    let mut at = T0 + 1000.0;
    while at <= T0 + 61_000.0 {
        let mut director = started(
            DirectorSettings {
                yarn_awake_ms: 50_000.0,
                ..base()
            },
            &flat(),
            3,
        );
        let before = plain(timed(&mut director, T0 + 1000.0, at));
        director.bubble(&permission(), at);
        let commands = drain(&mut director);
        let played = of(&commands, "yarnPlayed");
        assert_eq!(played.len(), 1, "at +{} ms", at - T0);
        for leap in of(&commands, "leap") {
            assert_eq!(
                number(leap, "y"),
                field_ground_at(&flat(), number(leap, "x")),
                "at +{} ms it lands on the ground",
                at - T0
            );
        }
        let x = number(played[0], "x");
        assert!(
            x >= flat().min && x <= flat().max,
            "at +{} ms: {x}",
            at - T0
        );
        assert_eq!(
            director.attitude(),
            Some(Attitude::Call),
            "at +{} ms",
            at - T0
        );
        assert!(!director.yarning());
        assert_eq!(
            of(&plain(timed(&mut director, at, at + 30_000.0)), "ball"),
            Vec::<&Value>::new(),
            "no ball afterwards"
        );
        assert_ne!(before, Vec::<Value>::new());
        at += 700.0;
    }
}

#[test]
fn carrying_the_cat_ends_the_game() {
    let mut director = started(base(), &flat(), 3);
    timed(&mut director, T0 + 1000.0, T0 + 5000.0);
    director.carry(true, T0 + 5000.0);
    assert_eq!(of(&drain(&mut director), "yarnPlayed").len(), 1);
    assert_eq!(director.attitude(), Some(Attitude::Held));
}

#[test]
fn a_sick_cat_stops_playing() {
    let mut director = started(base(), &flat(), 3);
    timed(&mut director, T0 + 1000.0, T0 + 5000.0);
    director.view(
        &Scene {
            sick: true,
            ..working()
        },
        T0 + 5000.0,
    );
    assert_eq!(of(&drain(&mut director), "yarnPlayed").len(), 1);
    assert!(!director.yarning());
}

#[test]
fn it_does_not_start_while_a_bubble_is_shown_in_safe_mode_when_sick_while_carried_or_during_a_laser_game()
 {
    let mut refused: Vec<(&str, Director)> = Vec::new();
    let mut bubble = new_director(base(), 3);
    bubble.view(&working(), T0);
    bubble.bubble(&permission(), T0 + 100.0);
    refused.push(("bubble", bubble));
    let mut safe = Director::new(
        DirectorSettings {
            life: Life::Frozen,
            ..DirectorSettings::default()
        },
        3,
        true,
    );
    safe.view(&working(), T0);
    refused.push(("safe", safe));
    let mut sick = new_director(base(), 3);
    sick.view(
        &Scene {
            sick: true,
            ..working()
        },
        T0,
    );
    refused.push(("sick", sick));
    let mut carried = new_director(base(), 3);
    carried.view(&working(), T0);
    carried.carry(true, T0 + 100.0);
    refused.push(("carried", carried));
    let mut laser = new_director(base(), 3);
    laser.view(&working(), T0);
    laser.play(true, Some(&flat()), T0 + 100.0);
    refused.push(("laser", laser));
    let fresh = new_director(base(), 3);
    refused.push(("not yet viewed", fresh));
    for (why, mut director) in refused {
        director.drain();
        director.yarn(true, Some(&flat()), T0 + 1000.0);
        assert_eq!(
            of(&drain(&mut director), "yarnPlaying"),
            Vec::<&Value>::new(),
            "{why}"
        );
        assert!(!director.yarning(), "{why}");
    }
    let mut twice = started(base(), &flat(), 3);
    twice.drain();
    twice.yarn(true, Some(&flat()), T0 + 2000.0);
    assert_eq!(
        of(&drain(&mut twice), "yarnPlaying"),
        Vec::<&Value>::new(),
        "one game at a time"
    );
}

#[test]
fn the_laser_does_not_start_during_a_yarn_game() {
    let mut director = started(base(), &flat(), 3);
    director.drain();
    director.play(true, Some(&flat()), T0 + 2000.0);
    assert_eq!(of(&drain(&mut director), "playing"), Vec::<&Value>::new());
    assert!(director.yarning());
}

#[test]
fn against_a_wall_it_sends_the_ball_back_toward_open_space() {
    let mut stuck: Vec<Value> = Vec::new();
    for seed in 1..=20 {
        let field = Field {
            x: flat().min,
            ..flat()
        };
        let mut director = started(base(), &field, seed);
        let mut farthest = flat().min;
        for command in plain(timed(&mut director, T0 + 1000.0, T0 + 61_000.0)) {
            if kind(&command) == "move" || kind(&command) == "leap" {
                farthest = js::max(farthest, number(&command, "x"));
            }
        }
        if farthest < flat().min + 400.0 {
            stuck.push(json!({"seed": seed, "farthest": farthest}));
        }
    }
    assert_eq!(stuck, Vec::<Value>::new(), "games that never left the wall");
}

#[test]
fn random_games_keep_the_cat_and_the_ball_on_the_terrain() {
    let moves = moves();
    let field = stepped();
    let (left, right) = (field.left.unwrap(), field.right.unwrap());
    for seed in 1..=30 {
        let mut director = started(base(), &field, seed);
        let mut list = timed(&mut director, T0 + 1000.0, T0 + 241_000.0);
        director.yarn(false, None, T0 + 241_000.0);
        list.extend(
            drain(&mut director)
                .into_iter()
                .map(|command| (T0 + 241_000.0, command)),
        );
        let mut last_move: Option<Value> = None;
        for (_, command) in list {
            let text: String = command.to_string().chars().take(160).collect();
            let place = format!("seed {seed}: {text}");
            match kind(&command) {
                "pose" => assert!(truthy(&moves["poses"][name(&command)]), "{place}"),
                "play" | "stop" => {
                    assert!(truthy(&moves["animations"][name(&command)]), "{place}");
                }
                "move" | "leap" => {
                    let x = number(&command, "x");
                    assert!(x >= field.min && x <= field.max, "{place}");
                    let below = js::min(
                        field_ground_at(&field, x - 1.0),
                        field_ground_at(&field, x + 1.0),
                    );
                    assert!(
                        number(&command, "y") >= below - 0.5 || kind(&command) == "leap",
                        "{place}"
                    );
                    last_move = Some(command);
                }
                "ball" => {
                    for [_, x, y] in path(&command) {
                        assert!(x >= left + RADIUS && x <= right - RADIUS, "{place}");
                        assert!(y >= field_ground_at(&field, x), "{place}");
                    }
                }
                other => assert!(
                    ["face", "yarnPlaying", "yarnPlayed", "ball", "sound", "hush"].contains(&other),
                    "{place}"
                ),
            }
        }
        if let Some(last) = last_move {
            let x = number(&last, "x");
            let grounds = [
                field_ground_at(&field, x - 1.0),
                field_ground_at(&field, x + 1.0),
            ];
            assert!(
                grounds
                    .iter()
                    .any(|ground| (number(&last, "y") - ground).abs() <= 0.5),
                "seed {seed}: ends at {last}"
            );
        }
    }
}

#[test]
fn beside_a_higher_floor_the_ball_of_a1_and_a2_never_sinks_into_it() {
    let field = stepped();
    let mut checked = 0;
    for seed in 1..=60 {
        let mut director = started(base(), &field, seed);
        let mut pose: Option<String> = None;
        for (_, command) in timed(&mut director, T0 + 1000.0, T0 + 171_000.0) {
            if kind(&command) == "pose" {
                pose = Some(name(&command).to_owned());
            }
            if kind(&command) != "ball"
                || (pose.as_deref() != Some("sitPlay") && pose.as_deref() != Some("belly"))
            {
                continue;
            }
            checked += 1;
            for [ms, x, y] in path(&command) {
                for side in [x - RADIUS + 0.5, x + RADIUS - 0.5] {
                    assert!(
                        y >= field_ground_at(&field, side) - 0.5,
                        "seed {seed}, {}: at {ms} ms the ball at {x}, {y} reaches under the floor at {side}",
                        pose.as_deref().unwrap_or_default()
                    );
                }
            }
        }
    }
    assert!(checked > 100, "{checked} paths checked");
}

#[test]
fn at_the_ball_it_juggles_about_one_time_in_fourteen_against_one_in_three_for_a_pounce_and_one_in_six_for_a_nibble()
 {
    let mut pounces = 0;
    let mut juggles = 0;
    let mut nibbles = 0;
    for seed in 1..=40 {
        let mut director = started(base(), &flat(), seed);
        let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 171_000.0));
        let posed = named(&commands, "pose");
        pounces += u32::try_from(count(&posed, "crouch")).unwrap();
        juggles += u32::try_from(count(&posed, "sitPlay")).unwrap();
        nibbles += u32::try_from(count(&posed, "belly")).unwrap();
    }
    let juggle_ratio = f64::from(juggles) / f64::from(pounces);
    let nibble_ratio = f64::from(nibbles) / f64::from(pounces);
    assert!(
        juggle_ratio > 0.15 && juggle_ratio < 0.28,
        "{juggles} juggles for {pounces} pounces"
    );
    assert!(
        nibble_ratio > 0.4 && nibble_ratio < 0.6,
        "{nibbles} nibbles for {pounces} pounces"
    );
}
