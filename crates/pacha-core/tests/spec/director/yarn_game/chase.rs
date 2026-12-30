use super::{REACH, base, flat, path, plain, started, timed};
use crate::director::{T0, drain, number, of, plays, poses};
use pacha_core::director::Attitude;
use pacha_core::yarn::{ROLL_MAX, ROLL_MIN};
use serde_json::{Value, json};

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
    for wanted in ["wiggle", "swat", "juggle", "nibble"] {
        assert!(
            played.contains(&wanted),
            "{wanted} in {}",
            distinct.join(",")
        );
    }
    for pose in ["sit", "crouch"] {
        assert!(poses(&commands).contains(&pose), "{pose}");
    }
    assert!(!of(&commands, "leap").is_empty(), "it leaps on the ball");
}
