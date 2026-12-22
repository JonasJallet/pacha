use super::{base, field, started};
use crate::director::{T0, advance, count, drain, finished, number, of, plays, poses, stops};
use pacha_core::director::{Attitude, Cue, CueKind, CueMood, DirectorSettings};
use serde_json::{Value, json};

fn rights(commands: &[Value]) -> Vec<Value> {
    of(commands, "face")
        .into_iter()
        .map(|command| command.get("right").cloned().unwrap_or_default())
        .collect()
}

#[test]
fn the_game_starts_the_cat_stands_up_and_waits_for_the_dot() {
    let mut director = started(base());
    let commands = drain(&mut director);
    assert_eq!(
        commands[0]["type"], "playing",
        "it first tells the view that the game starts"
    );
    assert_eq!(poses(&commands), ["stand"]);
    assert_eq!(director.attitude(), Some(Attitude::Play));
    assert_eq!(
        of(&commands, "move"),
        Vec::<&Value>::new(),
        "without a red dot, it does not move"
    );
}

#[test]
fn the_dot_is_far_to_the_left_it_runs_toward_it_facing_left() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(400.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(false)]);
    assert!(
        plays(&commands).contains(&"run"),
        "{}",
        plays(&commands).join(",")
    );
    let movement = of(&commands, "move")[0];
    let x = number(movement, "x");
    assert!(x > 400.0 && x < 470.0, "it stops within paw reach: {x}");
    let seconds = number(movement, "seconds");
    assert!(seconds > 1.0 && seconds < 4.0, "duration {seconds}");
}

#[test]
fn the_dot_is_to_the_right_it_turns_around() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(1150.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(true)]);
    let x = number(of(&commands, "move")[0], "x");
    assert!(x < 1150.0 && x > 1080.0, "{x}");
}

#[test]
fn the_dot_is_very_close_it_walks_instead_of_running() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(900.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert!(plays(&commands).contains(&"walk") && !plays(&commands).contains(&"run"));
}

#[test]
fn once_within_reach_it_crouches_wiggles_pounces_and_counts_a_catch() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    let posed = poses(&commands);
    assert!(posed.contains(&"crouch"), "{}", posed.join(","));
    assert!(plays(&commands).contains(&"wiggle") && plays(&commands).contains(&"pounce"));
    assert!(
        stops(&commands).contains(&"run") || stops(&commands).contains(&"walk"),
        "it stops running before crouching"
    );
    let leaps = of(&commands, "leap");
    assert!(
        leaps.len() == 1 && (number(leaps[0], "x") - 700.0).abs() < 12.0 && leaps[0]["y"] == 0,
        "the pounce ends on the dot: {}",
        json!(leaps)
    );
    assert_eq!(director.catches(), 1);
}

#[test]
fn the_dot_moves_during_the_run_it_changes_course_without_going_back_to_its_starting_point() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.pointer(Some(1100.0), Some(0.0), T0 + 2500.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(true)]);
    let movement = of(&commands, "move")[0];
    assert!(
        number(movement, "x") > 1000.0 && number(movement, "seconds") < 1.0,
        "{movement}"
    );
}

#[test]
fn the_dot_never_takes_the_cat_out_of_its_field() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(-500.0), Some(0.0), T0 + 2000.0);
    assert!(number(of(&drain(&mut director), "move")[0], "x") >= field().min);
    director.pointer(Some(99999.0), Some(0.0), T0 + 2100.0);
    assert!(number(of(&drain(&mut director), "move")[0], "x") <= field().max);
}

#[test]
fn end_of_game_requested_it_sits_where_it_is_and_reports_its_score() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.play(false, None, T0 + 9500.0);
    let commands = drain(&mut director);
    let played = of(&commands, "played")[0];
    assert_eq!(played["catches"], 1);
    assert!(
        (number(played, "x") - 700.0).abs() < 12.0,
        "{}",
        played["x"]
    );
    assert!(poses(&commands).contains(&"sit"));
    assert_eq!(
        rights(&commands),
        [json!(false)],
        "it faces the screen again"
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn when_the_dot_does_not_move_the_game_stops_on_its_own() {
    let mut director = started(DirectorSettings {
        play_idle_stop_ms: 5000.0,
        ..base()
    });
    director.drain();
    director.pointer(Some(900.0), Some(0.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 20000.0);
    assert_eq!(of(&commands, "played").len(), 1);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn the_game_never_lasts_longer_than_its_maximum_duration() {
    let mut director = started(DirectorSettings {
        play_max_ms: 8000.0,
        play_idle_stop_ms: 60000.0,
        ..base()
    });
    director.drain();
    let mut commands = Vec::new();
    for step in 0..40_u32 {
        let at = T0 + 1500.0 + f64::from(step) * 500.0;
        let x = if step % 2 == 1 { 300.0 } else { 1100.0 };
        director.pointer(Some(x), Some(0.0), at);
        commands.extend(advance(&mut director, at + 400.0));
    }
    assert_eq!(of(&commands, "played").len(), 1);
}

#[test]
fn a_bubble_stops_the_game_what_it_has_to_say_comes_first() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.bubble(
        &Cue {
            id: 1,
            kind: CueKind::Permission,
            mood: CueMood::Waiting,
        },
        T0 + 2500.0,
    );
    let commands = drain(&mut director);
    assert_eq!(of(&commands, "played").len(), 1);
    assert!(poses(&commands).contains(&"wave"));
    assert_eq!(director.attitude(), Some(Attitude::Call));
}

#[test]
fn once_the_dot_is_caught_it_does_not_pounce_twice_on_the_same_catch() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.pointer(Some(702.0), Some(0.0), T0 + 9100.0);
    let commands = advance(&mut director, T0 + 15000.0);
    assert_eq!(director.catches(), 1, "the dot barely moved");
    assert_eq!(count(&plays(&commands), "pounce"), 0);
    director.pointer(Some(900.0), Some(0.0), T0 + 15100.0);
    advance(&mut director, T0 + 22000.0);
    assert_eq!(
        director.catches(),
        2,
        "the dot moved away: new chase, new catch"
    );
}

#[test]
fn the_dot_runs_off_while_it_gets_ready_it_gives_up_the_pounce_and_chases_it_again() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 3100.0);
    director.pointer(Some(200.0), Some(0.0), T0 + 3150.0);
    let commands = advance(&mut director, T0 + 3700.0);
    assert_eq!(
        count(&plays(&commands), "pounce"),
        0,
        "no pounce into thin air"
    );
    assert!(
        plays(&commands).contains(&"run"),
        "{}",
        plays(&commands).join(",")
    );
    assert_eq!(director.catches(), 0);
}

#[test]
fn during_the_game_the_session_state_changes_without_interrupting_it() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    director.view(&finished(), T0 + 2200.0);
    assert_eq!(director.attitude(), Some(Attitude::Play));
    director.play(false, None, T0 + 2600.0);
    assert_eq!(
        director.attitude(),
        Some(Attitude::Pleased),
        "once the game is over, it takes the attitude that fits the current state"
    );
}
