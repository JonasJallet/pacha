use super::yarn_game::{base, flat, new_director, plain, started, timed};
use super::{T0, advance, drain, of, plays, working};
use pacha_core::director::{Attitude, Director, DirectorSettings, Field, Gesture};
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

pub(super) fn laser_sites() -> Director {
    let mut director = new_director(base(), 3);
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&flat()), T0 + 1000.0);
    director.drain();
    director.pointer(Some(740.0), Some(0.0), T0 + 1500.0);
    advance(&mut director, T0 + 3000.0);
    director.play(false, None, T0 + 3000.0);
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "played", "catches": 1, "x": 740}),
            json!({"type": "face", "right": false}),
            json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}),
        ]
    );
    director.configure(
        &DirectorSettings {
            play_idle_stop_ms: 500.0,
            play_max_ms: 1000.0,
            ..base()
        },
        T0 + 3000.0,
    );
    director.yarn(true, Some(&flat()), T0 + 4000.0);
    director
}

pub(super) fn left() -> Field {
    Field {
        x: -1001.5,
        min: -1500.0,
        max: -100.0,
        left: Some(-1600.0),
        right: Some(0.0),
        floors: vec![Floor {
            left: -1600.0,
            right: 0.0,
            ground: 0.0,
            top: 600.0,
        }],
        ..flat()
    }
}

pub(super) fn left_steps() -> Field {
    Field {
        x: -700.5,
        floors: vec![
            Floor {
                left: -1600.0,
                right: -800.0,
                ground: 40.0,
                top: 640.0,
            },
            Floor {
                left: -800.0,
                right: 0.0,
                ground: 0.0,
                top: 600.0,
            },
        ],
        ..left()
    }
}

#[test]
fn the_watch_is_drawn_only_after_a_bout_and_never_twice() {
    let mut director = laser_sites();
    let moves: Vec<String> = timed(&mut director, T0 + 4000.0, T0 + 14_000.0)
        .into_iter()
        .filter_map(|(at, command)| {
            let kind = command["type"].as_str()?;
            let name = command["name"].as_str()?;
            ["pose", "play", "stop"]
                .contains(&kind)
                .then(|| format!("{} {kind} {name}", at - T0))
        })
        .collect();
    assert_eq!(
        moves,
        [
            "4000 pose stand",
            "4300 play run",
            "5180 stop run",
            "5180 pose crouch",
            "5360 play wiggle",
            "5980 pose stand",
            "5980 play pounce",
            "6600 play run",
            "7400 stop run",
            "7400 pose crouch",
            "7580 play wiggle",
            "8200 pose stand",
            "8200 play pounce",
            "8820 play turn",
            "8820 play run",
            "9546.666748046875 stop run",
            "9546.666748046875 pose sit",
            "9946.666748046875 play tailSwish",
            "11713.8525390625 pose stand",
            "11713.8525390625 play swat",
            "12153.8525390625 play run",
            "13313.8525390625 stop run",
            "13313.8525390625 pose crouch",
            "13493.8525390625 play wiggle",
        ]
    );
}

#[test]
fn laser_calls_during_a_yarn_game_change_nothing() {
    let mut director = laser_sites();
    director.drain();
    director.pointer(Some(900.0), Some(0.0), T0 + 4100.0);
    director.pointer(None, None, T0 + 4100.0);
    director.play(false, None, T0 + 4100.0);
    director.play(true, Some(&flat()), T0 + 4100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.next_deadline(), Some(T0 + 4300.0));
}

#[test]
fn stopping_the_laser_leaves_the_yarn_game_alone() {
    let mut director = laser_sites();
    director.drain();
    director.play(false, None, T0 + 4200.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert!(director.yarning());
}

#[test]
fn a_pet_during_a_yarn_game_is_ignored() {
    let mut director = laser_sites();
    director.drain();
    director.gesture(Gesture::Pet, T0 + 4100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    director.yarn(false, None, T0 + 4200.0);
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "yarnPlayed", "x": 700}),
            json!({"type": "face", "right": false}),
            json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}),
        ]
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn during_a_yarn_game_the_catches_are_the_last_laser_games() {
    let mut director = laser_sites();
    assert_eq!(director.catches(), 1);
    for _ in 0..50_000 {
        let Some(next) = director
            .next_deadline()
            .filter(|next| *next <= T0 + 40_000.0)
        else {
            break;
        };
        director.tick(next);
        assert_eq!(director.catches(), 1, "at + {}", next - T0);
    }
    assert!(director.yarning());
    director.yarn(false, None, T0 + 40_000.0);
    assert_eq!(director.catches(), 1);
}

#[test]
fn a_yarn_target_left_of_zero_rounds_its_halves_up() {
    let mut director = started(base(), &left(), 1);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 22_500.0));
    assert_eq!(
        of(&commands, "move").last().copied(),
        Some(&json!({"type": "move", "x": -1122, "y": 0, "seconds": 0.987}))
    );
}

#[test]
fn a_yarn_run_goes_on_over_a_step() {
    let mut director = started(base(), &left_steps(), 1);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 48_500.0));
    assert_eq!(
        commands[commands.len() - 2..],
        [
            json!({"type": "play", "name": "walk"}),
            json!({"type": "move", "x": -866, "y": 40, "seconds": 0.464}),
        ]
    );
}

#[test]
fn the_nap_spot_is_reached_with_a_fifth_more() {
    let mut director = started(
        DirectorSettings {
            yarn_awake_ms: 4000.0,
            ..base()
        },
        &flat(),
        1,
    );
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 6000.0));
    let arrived = commands
        .iter()
        .rposition(|command| *command == json!({"type": "stop", "name": "run"}))
        .unwrap();
    assert_eq!(
        commands[arrived..arrived + 3],
        [
            json!({"type": "stop", "name": "run"}),
            json!({"type": "play", "name": "walk"}),
            json!({"type": "move", "x": 1489, "y": 0, "seconds": 0.091}),
        ]
    );
}

#[test]
fn a_swat_that_does_not_lift_draws_no_lift() {
    let mut director = started(base(), &flat(), 1);
    let commands = plain(timed(&mut director, T0 + 1000.0, T0 + 2900.0));
    assert_eq!(plays(&commands), ["walk", "swat"]);
    let sent: Value = serde_json::from_str(
        r#"{"type":"ball","path":[[0,900.7,0],[40,933.6,0],[80,965,0],[120,995,0],[160,1023.6,0],[200,1050.7,0],[240,1076.4,0],[280,1100.6,0],[320,1123.5,0],[360,1144.8,0],[400,1164.7,0],[440,1183.2,0],[480,1200.3,0],[520,1215.9,0],[560,1230,0],[600,1242.8,0],[640,1254,0],[680,1263.9,0],[720,1272.3,0],[760,1279.3,0],[800,1284.8,0],[840,1288.9,0],[880,1291.5,0],[920,1292.7,0],[933,1292.8,0]]}"#,
    )
    .unwrap();
    assert_eq!(of(&commands, "ball").last().copied(), Some(&sent));
}
