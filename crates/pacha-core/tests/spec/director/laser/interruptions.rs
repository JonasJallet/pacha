use super::{base, field, new_director, started};
use crate::director::{
    Lcg, T0, advance, calm, drain, moves, number, of, poses, stops, truthy, working,
};
use pacha_core::director::{Attitude, Director, DirectorSettings, Field, Gesture, Life, Scene};
use serde_json::{Value, json};

#[test]
fn the_dot_leaves_the_strip_it_stops_where_it_is_and_waits() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.pointer(None, Some(0.0), T0 + 2500.0);
    let commands = drain(&mut director);
    assert!(stops(&commands).contains(&"run"), "{}", json!(commands));
    let movement = of(&commands, "move")[0];
    assert!(
        number(movement, "seconds") == 0.0
            && number(movement, "x") < 1000.0
            && number(movement, "x") > 700.0,
        "it stops where it is: {movement}"
    );
    assert_eq!(
        of(&advance(&mut director, T0 + 6000.0), "move"),
        Vec::<&Value>::new(),
        "and does not start again on its own"
    );
    assert_eq!(director.attitude(), Some(Attitude::Play));
}

#[test]
fn during_the_game_petting_and_hovering_do_not_count_the_mouse_is_the_red_dot() {
    let mut director = started(base());
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1500.0);
    director.gesture(Gesture::Hover, T0 + 1600.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Play));
}

#[test]
fn when_sick_the_cat_stops_playing() {
    let mut director = started(base());
    director.drain();
    director.view(
        &Scene {
            sick: true,
            ..working()
        },
        T0 + 2000.0,
    );
    let commands = drain(&mut director);
    assert_eq!(of(&commands, "played").len(), 1);
    assert_eq!(director.attitude(), Some(Attitude::Sick));
    director.play(true, Some(&field()), T0 + 3000.0);
    assert_eq!(
        drain(&mut director),
        Vec::<Value>::new(),
        "and does not start a game"
    );
}

#[test]
fn in_safe_mode_no_game() {
    let mut director = Director::new(
        DirectorSettings {
            life: Life::Lively,
            ..DirectorSettings::default()
        },
        3,
        true,
    );
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn an_unusable_field_does_not_start_a_game() {
    for field in [
        None,
        None,
        Some(Field {
            x: f64::NAN,
            min: f64::NAN,
            max: f64::NAN,
            scale: f64::NAN,
            ..field()
        }),
        Some(Field {
            x: f64::NAN,
            min: 0.0,
            max: 10.0,
            scale: 1.0,
            ..field()
        }),
        Some(Field {
            x: 5.0,
            min: 10.0,
            max: 0.0,
            scale: 1.0,
            ..field()
        }),
        Some(Field {
            x: 5.0,
            min: 0.0,
            max: 10.0,
            scale: 0.0,
            ..field()
        }),
    ] {
        let mut director = new_director(base());
        director.view(&working(), T0);
        director.drain();
        director.play(true, field.as_ref(), T0 + 1000.0);
        assert_eq!(drain(&mut director), Vec::<Value>::new(), "{field:?}");
        assert_eq!(director.attitude(), Some(Attitude::Watch));
    }
}

#[test]
fn asking_for_the_game_twice_does_not_restart_it() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.play(true, Some(&field()), T0 + 9100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.catches(), 1);
}

#[test]
fn woken_up_to_play_it_lies_down_again_once_the_game_is_over_and_calm_is_back() {
    let mut director = new_director(base());
    director.view(&calm(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    assert_eq!(poses(&drain(&mut director)), ["stand"]);
    director.play(false, None, T0 + 5000.0);
    let commands = advance(&mut director, T0 + 40000.0);
    assert_eq!(poses(&commands).pop(), Some("loaf"));
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
}

#[test]
fn the_end_of_the_game_stops_the_current_run() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(200.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.play(false, None, T0 + 2400.0);
    let commands = advance(&mut director, T0 + 10000.0);
    assert!(stops(&commands).contains(&"run"));
    assert_eq!(
        of(&commands, "move"),
        Vec::<&Value>::new(),
        "no more movement once the game is over"
    );
    assert_eq!(of(&commands, "played").len(), 1);
    let played = of(&commands, "played")[0];
    assert!(
        number(played, "x") < 1000.0 && number(played, "x") > 800.0,
        "it stops where the run had taken it: {}",
        played["x"]
    );
}

#[test]
fn outside_the_game_the_red_dot_is_ignored() {
    let mut director = new_director(base());
    director.view(&working(), T0);
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 1000.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn during_the_game_every_command_names_a_pose_or_an_animation_of_the_cat() {
    let mut director = started(base());
    let mut commands = drain(&mut director);
    let mut random = Lcg(12345);
    let mut at = T0 + 1500.0;
    for _ in 0..300 {
        at += (random.next() * 900.0).floor() + 1.0;
        commands.extend(advance(&mut director, at));
        let x = if random.next() < 0.1 {
            None
        } else {
            Some((random.next() * 1400.0).floor())
        };
        director.pointer(x, Some(0.0), at);
        commands.extend(drain(&mut director));
        let next = director.next_deadline();
        assert!(next.is_none_or(|next| next > at), "deadline in the past");
    }
    let moves = moves();
    let field = field();
    for command in &commands {
        let kind = command["type"].as_str().unwrap_or("undefined");
        let name = command["name"].as_str().unwrap_or("undefined");
        match kind {
            "pose" => assert!(truthy(&moves["poses"][name]), "unknown pose: {name}"),
            "play" | "stop" => assert!(
                truthy(&moves["animations"][name]),
                "unknown animation: {name}"
            ),
            "move" => assert!(
                number(command, "x") >= field.min
                    && number(command, "x") <= field.max
                    && number(command, "seconds") >= 0.0
                    && number(command, "seconds") < 10.0,
                "{command}"
            ),
            "leap" => assert!(
                number(command, "x") >= field.min
                    && number(command, "x") <= field.max
                    && command["y"] == 0
                    && number(command, "seconds") > 0.0
                    && number(command, "seconds") < 3.0,
                "{command}"
            ),
            _ => assert!(
                ["face", "played", "playing"].contains(&kind),
                "unknown command: {command}"
            ),
        }
    }
}
