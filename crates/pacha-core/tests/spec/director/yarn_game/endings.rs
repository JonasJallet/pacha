use super::{
    REACH, base, field_ground_at, flat, kind, new_director, path, permission, plain, started, timed,
};
use crate::director::{T0, drain, number, of, plays, poses, working};
use pacha_core::basics;
use pacha_core::director::{Attitude, Director, DirectorSettings, Field, Life, Scene};
use serde_json::{Value, json};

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
    let posed = poses(&later);
    let lying = ["loaf", "doze", "curl", "side", "belly"];
    assert!(posed.len() > 3, "it changes place in its sleep: {posed:?}");
    assert!(
        posed.iter().all(|pose| lying.contains(pose)),
        "it never gets up: {posed:?}"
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
                farthest = basics::max(farthest, number(&command, "x"));
            }
        }
        if farthest < flat().min + 400.0 {
            stuck.push(json!({"seed": seed, "farthest": farthest}));
        }
    }
    assert_eq!(stuck, Vec::<Value>::new(), "games that never left the wall");
}
