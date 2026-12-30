use super::{CLIMB_LIMIT, base, field2, sides, started_high};
use crate::director::{Lcg, T0, advance, drain, number, of, poses, truthy};
use pacha_core::basics;
use pacha_core::director::{Director, DirectorSettings, Field};
use serde_json::{Value, json};

#[test]
fn sometimes_the_pounce_is_higher() {
    let mut director = started_high(
        &field2(),
        DirectorSettings {
            play_max_ms: 3_600_000.0,
            ..base()
        },
    );
    let mut peaks: Vec<f64> = Vec::new();
    let mut at = T0 + 2000.0;
    for round in 0_u32..80 {
        if peaks.len() >= 30 {
            break;
        }
        director.pointer(Some(250.0 + f64::from((round * 173) % 850)), Some(0.0), at);
        let commands = advance(&mut director, at + 6000.0);
        peaks.extend(
            of(&commands, "leap")
                .into_iter()
                .filter(|leap| leap["y"] == 0)
                .map(|leap| number(leap, "peak")),
        );
        at += 6000.0;
    }
    assert!(peaks.len() >= 30, "{} pounces", peaks.len());
    peaks.truncate(30);
    let ordinary = peaks.iter().copied().fold(f64::INFINITY, basics::min);
    let high = peaks.iter().filter(|peak| **peak >= ordinary * 1.7).count();
    let mut distinct: Vec<f64> = Vec::new();
    for peak in &peaks {
        if !distinct.contains(peak) {
            distinct.push(*peak);
        }
    }
    assert!(
        (5..=15).contains(&high),
        "{high} higher pounces out of {} ({distinct:?})",
        peaks.len()
    );
}

#[test]
fn a_high_dot_within_reach_a_big_leap_toward_it_and_a_catch() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(600.0), Some(250.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    let leaps = of(&commands, "leap");
    assert!(!leaps.is_empty(), "it leaps");
    let leap = leaps[leaps.len() - 1];
    assert!(
        (number(leap, "peak") - 250.0).abs() <= 10.0
            && (number(leap, "x") - 600.0).abs() < 12.0
            && leap["y"] == 0,
        "{leap}"
    );
    assert_eq!(director.catches(), 1);
}

#[test]
fn a_dot_too_high_in_the_middle_it_watches_it_and_tries_its_luck() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(650.0), Some(590.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 8000.0);
    assert!(
        poses(&commands).contains(&"curious"),
        "{}",
        poses(&commands).join(",")
    );
    let leaps = of(&commands, "leap");
    assert!(
        !leaps.is_empty() && leaps.iter().all(|leap| leap["y"] == 0),
        "{}",
        json!(leaps)
    );
    assert_eq!(director.catches(), 0, "it does not reach the dot");
    assert_eq!(
        of(&commands, "climb"),
        Vec::<&Value>::new(),
        "far from the edges, it does not climb"
    );
}

#[test]
fn a_very_high_dot_near_an_edge_it_climbs_a_little_then_slides_down_to_the_ground() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 6000.0);
    let moves = of(&commands, "move");
    assert_eq!(moves[0]["x"], field2().max, "it runs to the edge");
    assert_eq!(
        sides(&commands).into_iter().take(2).collect::<Vec<_>>(),
        [json!("right"), Value::Null],
        "hanging on, then it lets go"
    );
    let climbs = of(&commands, "climb");
    assert!(climbs.len() >= 2, "{}", json!(climbs));
    assert!(
        number(climbs[0], "y") > 0.0 && number(climbs[0], "y") <= CLIMB_LIMIT,
        "it climbs a little: {}",
        climbs[0]["y"]
    );
    let slide = climbs[1];
    assert!(
        slide["y"] == 0 && number(slide, "seconds") >= 0.3,
        "then it slides down to the ground: {slide}"
    );
    assert_eq!(director.catches(), 0, "it does not catch it");
}

#[test]
fn it_slides_without_taking_steps_then_tries_again_a_little_later() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 14000.0);
    let slide_at = commands
        .iter()
        .position(|command| command["type"] == "climb" && command["y"] == 0);
    assert!(slide_at.is_some_and(|at| at > 0), "a slide");
    let before: Vec<&Value> = commands[..slide_at.unwrap()]
        .iter()
        .filter(|command| {
            (command["type"] == "play" || command["type"] == "stop") && command["name"] == "climb"
        })
        .collect();
    assert_eq!(
        before.last().and_then(|command| command["type"].as_str()),
        Some("stop"),
        "its legs stop before sliding"
    );
    let walls = sides(&commands);
    assert!(
        walls.iter().filter(|side| **side == "right").count() >= 2,
        "it tries its luck again: {}",
        json!(walls)
    );
    assert!(
        of(&commands, "climb")
            .iter()
            .all(|climb| number(climb, "y") <= CLIMB_LIMIT),
        "never higher than its limit"
    );
}

fn take(director: &mut Director, at: Option<f64>, out: &mut Vec<(Option<f64>, Value)>) {
    out.extend(drain(director).into_iter().map(|command| (at, command)));
}

fn timed(director: &mut Director, until: f64) -> Vec<(Option<f64>, Value)> {
    let mut out = Vec::new();
    take(director, None, &mut out);
    for _ in 0..20_000 {
        let Some(next) = director.next_deadline() else {
            break;
        };
        if next > until {
            break;
        }
        director.tick(next);
        take(director, Some(next), &mut out);
    }
    director.tick(until);
    take(director, Some(until), &mut out);
    out
}

#[test]
fn at_the_bottom_of_the_slide_it_gets_back_on_its_feet_before_moving_on() {
    let mut scout = started_high(&field2(), base());
    scout.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let end = timed(&mut scout, T0 + 6000.0)
        .into_iter()
        .find(|(_, command)| command["type"] == "wall" && command["side"].is_null())
        .and_then(|(at, _)| at);
    assert!(truthy(&json!(end)), "a slide all the way down");
    let end = end.unwrap();
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    advance(&mut director, end - 1.0);
    director.pointer(Some(500.0), Some(0.0), end - 1.0);
    let after = timed(&mut director, end + 1500.0);
    let walls: Vec<(Option<f64>, Value)> = after
        .iter()
        .filter(|(_, command)| command["type"] == "wall")
        .map(|(at, command)| (*at, command["side"].clone()))
        .collect();
    assert_eq!(
        walls,
        [(Some(end), Value::Null)],
        "it lets go of the wall at the same moment"
    );
    let run = after.iter().find(|(_, command)| {
        ["move", "leap", "climb"].contains(&command["type"].as_str().unwrap_or_default())
    });
    assert!(run.is_some(), "then it moves on");
    let (at, _) = run.unwrap();
    assert!(
        at.is_some_and(|at| at >= end + 250.0),
        "not before landing on its feet: {:?} ms",
        at.map(|at| at - end)
    );
}

#[test]
fn the_dot_moves_away_from_the_edge_it_comes_back_down() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let climbing = advance(&mut director, T0 + 3300.0);
    assert_eq!(sides(&climbing), [json!("right")], "it is on the wall");
    director.pointer(Some(700.0), Some(0.0), T0 + 3300.0);
    let commands = advance(&mut director, T0 + 3900.0);
    let leaps = of(&commands, "leap");
    assert!(!leaps.is_empty() && leaps[0]["y"] == 0, "{}", json!(leaps));
    assert_eq!(sides(&commands), [Value::Null]);
}

#[test]
fn end_of_game_while_climbing_it_is_on_the_ground_afterwards() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let climbing = advance(&mut director, T0 + 3300.0);
    assert_eq!(sides(&climbing), [json!("right")], "it is on the wall");
    director.play(false, None, T0 + 3300.0);
    let commands = drain(&mut director);
    let leaps = of(&commands, "leap");
    assert!(leaps.len() == 1 && leaps[0]["y"] == 0, "{}", json!(leaps));
    assert_eq!(sides(&commands), [Value::Null]);
    let played = of(&commands, "played").first().copied();
    assert!(
        played.is_some_and(
            |played| number(played, "x") >= field2().min && number(played, "x") <= field2().max
        ),
        "{}",
        json!(played)
    );
    assert_eq!(
        of(&advance(&mut director, T0 + 20000.0), "climb"),
        Vec::<&Value>::new()
    );
}

#[test]
fn a_short_screen_caps_the_leaps() {
    let mut director = started_high(
        &Field {
            top: Some(300.0),
            ..field2()
        },
        base(),
    );
    director.pointer(Some(600.0), Some(290.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    for leap in of(&commands, "leap") {
        assert!(
            number(leap, "peak") <= 300.0 && number(leap, "y") <= 300.0,
            "{leap}"
        );
    }
}

#[test]
fn across_the_whole_screen_the_cat_never_leaves_its_field_and_ends_on_the_ground() {
    let field = field2();
    let top = field.top.unwrap();
    let left = field.left.unwrap();
    let right = field.right.unwrap();
    let mut director = started_high(&field, base());
    let mut random = Lcg(777);
    let mut at = T0 + 1500.0;
    let mut commands = Vec::new();
    for _ in 0..300 {
        at += (random.next() * 900.0).floor() + 1.0;
        commands.extend(advance(&mut director, at));
        let x = (random.next() * 1300.0).floor();
        let x = if random.next() < 0.08 { None } else { Some(x) };
        director.pointer(x, Some((random.next() * 650.0).floor()), at);
        commands.extend(drain(&mut director));
        let next = director.next_deadline();
        assert!(next.is_none_or(|next| next > at), "deadline in the past");
    }
    director.play(false, None, at);
    commands.extend(drain(&mut director));
    let mut wall = Value::Null;
    let mut ended = false;
    for command in &commands {
        let kind = command["type"].as_str().unwrap_or("undefined");
        if kind == "played" {
            ended = true;
        } else if ended {
            assert!(
                !["leap", "climb", "move"].contains(&kind) || command["y"] == 0,
                "after the end: {command}"
            );
        }
        match kind {
            "leap" => {
                assert!(
                    number(command, "y") >= 0.0
                        && number(command, "y") <= top
                        && number(command, "peak") >= 0.0
                        && number(command, "peak") <= top,
                    "{command}"
                );
                assert!(
                    number(command, "x") >= left && number(command, "x") <= right,
                    "{command}"
                );
            }
            "climb" => {
                assert!(!wall.is_null(), "a climb happens while hanging on an edge");
                assert!(
                    number(command, "y") >= 0.0 && number(command, "y") <= top,
                    "{command}"
                );
            }
            "wall" => wall = command.get("side").cloned().unwrap_or_default(),
            "move" => {
                assert!(wall.is_null(), "no running on the wall: {command}");
                assert!(
                    number(command, "x") >= field.min && number(command, "x") <= field.max,
                    "{command}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(
        wall,
        Value::Null,
        "once the game is over, it is no longer on the wall"
    );
}

#[test]
fn on_the_wall_a_dot_too_high_can_no_longer_be_caught_even_on_a_short_screen() {
    let mut director = started_high(
        &Field {
            top: Some(470.0),
            ..field2()
        },
        base(),
    );
    director.pointer(Some(1270.0), Some(450.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 12000.0);
    assert_eq!(sides(&commands).first(), Some(&json!("right")));
    assert!(
        of(&commands, "climb")
            .iter()
            .all(|climb| number(climb, "y") <= CLIMB_LIMIT),
        "{}",
        json!(of(&commands, "climb"))
    );
    assert_eq!(
        director.catches(),
        0,
        "it does not climb high enough to catch it"
    );
}
