use super::{
    RADIUS, base, field_ground_at, flat, kind, name, path, plain, started, stepped, timed,
};
use crate::director::{T0, animation, count, drain, named, number};
use pacha_core::basics;
use pacha_core::director::Pose;
use serde_json::Value;

#[test]
fn random_games_keep_the_cat_and_the_ball_on_the_terrain() {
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
                "pose" => assert!(Pose::named(name(&command)).is_some(), "{place}"),
                "play" | "stop" => {
                    assert!(animation(name(&command)).is_some(), "{place}");
                }
                "move" | "leap" => {
                    let x = number(&command, "x");
                    assert!(x >= field.min && x <= field.max, "{place}");
                    let below = basics::min(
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
        let mut game = String::new();
        for (_, command) in timed(&mut director, T0 + 1000.0, T0 + 171_000.0) {
            if kind(&command) == "play" {
                name(&command).clone_into(&mut game);
            }
            if kind(&command) != "ball" || !["juggle", "nibble"].contains(&game.as_str()) {
                continue;
            }
            checked += 1;
            for [ms, x, y] in path(&command) {
                for side in [x - RADIUS + 0.5, x + RADIUS - 0.5] {
                    assert!(
                        y >= field_ground_at(&field, side) - 0.5,
                        "seed {seed}, {game}: at {ms} ms the ball at {x}, {y} reaches under the floor at {side}"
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
        let played = named(&commands, "play");
        pounces += u32::try_from(count(&played, "wiggle")).unwrap();
        juggles += u32::try_from(count(&played, "juggle")).unwrap();
        nibbles += u32::try_from(count(&played, "nibble")).unwrap();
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
