use super::{DOZE, base, cue, first_idle, new_director};
use crate::director::{
    NOTHING, T0, advance, calm, count, drain, failed, finished, plays, poses, stops, waiting,
    working,
};
use pacha_core::director::{Attitude, CueKind, CueMood, DirectorSettings, Field, Gesture, Life};
use serde_json::{Value, json};

#[test]
fn a_pet_it_purrs_then_goes_back_to_its_place() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let start = drain(&mut director);
    assert_eq!(poses(&start), ["happy"]);
    assert_eq!(plays(&start), ["purr"]);
    director.gesture(Gesture::Pet, T0 + 1800.0);
    assert_eq!(
        drain(&mut director),
        Vec::<Value>::new(),
        "the petting goes on"
    );
    let end = advance(&mut director, T0 + 4000.0);
    assert!(stops(&end).contains(&"purr"));
    assert_eq!(poses(&end), ["sit"]);
}

#[test]
fn petted_while_asleep_it_purrs_without_getting_up() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let commands = drain(&mut director);
    assert_eq!(poses(&commands), NOTHING);
    assert_eq!(plays(&commands), ["purr"]);
}

#[test]
fn hovered_it_tilts_its_head_asleep_it_twitches_an_ear() {
    let mut awake = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    awake.view(&working(), T0);
    awake.drain();
    awake.gesture(Gesture::Hover, T0 + 1000.0);
    assert_eq!(plays(&drain(&mut awake)), ["headTilt"]);
    awake.gesture(Gesture::Hover, T0 + 2000.0);
    assert_eq!(drain(&mut awake), Vec::<Value>::new(), "not twice in a row");
    awake.gesture(Gesture::Hover, T0 + 9000.0);
    assert_eq!(plays(&drain(&mut awake)), ["headTilt"]);

    let mut asleep = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    asleep.view(&calm(), T0);
    asleep.drain();
    asleep.gesture(Gesture::Hover, T0 + 1000.0);
    let joined = plays(&drain(&mut asleep)).join(",");
    assert!(joined.starts_with("earTwitch"), "{joined:?}");
}

#[test]
fn the_bubble_that_closely_follows_the_failure_does_not_replay_the_droop() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&failed(), T0 + 5000.0);
    let before = advance(&mut director, T0 + 5600.0);
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0 + 5700.0);
    let after = advance(&mut director, T0 + 8000.0);
    let all = [before, after].concat();
    assert_eq!(poses(&all), ["sit", "sad"]);
    assert_eq!(count(&plays(&all), "droop"), 1, "{:?}", plays(&all));
}

#[test]
fn a_second_bubble_with_the_same_mood_is_said_again() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    let first = advance(&mut director, T0 + 1000.0);
    director.bubble(&cue(2, CueKind::Question, CueMood::Waiting), T0 + 10000.0);
    let second = advance(&mut director, T0 + 11000.0);
    assert_eq!(count(&plays(&first), "talk"), 1);
    assert_eq!(count(&plays(&second), "talk"), 1, "it says it again");
    assert_eq!(poses(&second), NOTHING, "without changing pose");
}

#[test]
fn petted_while_asleep_it_does_not_lie_down_again_it_never_moved() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    let commands = advance(&mut director, T0 + 5000.0);
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
    assert_eq!(poses(&commands), NOTHING);
    assert_eq!(plays(&commands), ["purr"]);
    assert_eq!(stops(&commands), ["purr"]);
}

#[test]
fn while_petted_it_does_not_lie_down_the_wait_resumes_when_the_hand_leaves() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            doze_ms: 1000.0,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 100.0);
    director.gesture(Gesture::Pet, T0 + 200.0);
    let petted = advance(&mut director, T0 + 1699.0);
    assert_eq!(
        poses(&petted),
        ["sit", "happy"],
        "the delay has passed, but the hand is still there"
    );
    let released = advance(&mut director, T0 + 2699.0);
    assert_eq!(
        poses(&released),
        ["sit"],
        "once the hand is gone, it sits back down and waits again"
    );
    let asleep = advance(&mut director, T0 + 2700.0);
    assert_eq!(poses(&asleep), ["loaf"]);
    assert!(plays(&asleep).contains(&"plop"), "{:?}", plays(&asleep));
}

#[test]
fn hovered_just_before_tilting_its_head_on_its_own_it_tilts_it_only_once() {
    let due = first_idle("headTilt", &working()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    advance(&mut director, due - 300.0);
    director.gesture(Gesture::Hover, due - 200.0);
    assert_eq!(plays(&drain(&mut director)), ["headTilt"]);
    assert_eq!(
        count(&plays(&advance(&mut director, due + 4000.0)), "headTilt"),
        0,
        "the planned move is postponed"
    );
}

#[test]
fn hovered_just_after_tilting_its_head_on_its_own_it_does_not_do_it_again() {
    let due = first_idle("headTilt", &working()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    assert_eq!(count(&plays(&advance(&mut director, due)), "headTilt"), 1);
    director.gesture(Gesture::Hover, due + 400.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn asleep_and_hovered_just_before_twitching_an_ear_on_its_own_it_twitches_it_only_once() {
    let due = first_idle("earTwitch", &calm()).unwrap();
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    advance(&mut director, due - 300.0);
    director.gesture(Gesture::Hover, due - 200.0);
    let joined = plays(&drain(&mut director)).join(",");
    assert!(
        joined == "earTwitch" || joined == "earTwitchL",
        "{joined:?}"
    );
    assert_eq!(
        plays(&advance(&mut director, due + 4000.0))
            .into_iter()
            .filter(|play| play.starts_with("earTwitch"))
            .count(),
        0
    );
}

#[test]
fn it_stops_talking_when_changing_attitude() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 100.0);
    advance(&mut director, T0 + 400.0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 500.0);
    let commands = drain(&mut director);
    assert!(
        stops(&commands).contains(&"talk"),
        "{}",
        Value::from(commands.clone())
    );
    let names: Vec<String> = commands
        .iter()
        .map(|command| {
            format!(
                "{} {}",
                command["type"].as_str().unwrap_or("undefined"),
                command["name"].as_str().unwrap_or("undefined")
            )
        })
        .collect();
    let index = |wanted: &str| names.iter().position(|name| name == wanted);
    assert!(
        index("stop talk") < index("pose scream"),
        "it stops talking before changing pose"
    );
}

#[test]
fn without_having_talked_there_is_nothing_to_silence() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&waiting(), T0 + 1000.0);
    director.view(&finished(), T0 + 2000.0);
    assert_eq!(stops(&advance(&mut director, T0 + 3000.0)), NOTHING);
}

#[test]
fn carried_dangling_no_idle_life_no_game() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.carry(true, T0 + 1000.0);
    let start = drain(&mut director);
    assert_eq!(poses(&start), ["held"]);
    assert!(plays(&start).contains(&"dangle"), "{}", json!(start));
    assert_eq!(director.attitude(), Some(Attitude::Held));
    director.gesture(Gesture::Pet, T0 + 1500.0);
    director.play(
        true,
        Some(&Field {
            x: 100.0,
            min: 0.0,
            max: 500.0,
            scale: 0.5,
            top: None,
            left: None,
            right: None,
            floors: Vec::new(),
            yarn_points: None,
        }),
        T0 + 1600.0,
    );
    let during = advance(&mut director, T0 + 60000.0);
    assert_eq!(poses(&during), NOTHING, "it keeps dangling");
    assert_eq!(plays(&during), NOTHING, "no idle life, no purr, no game");
    assert!(
        !during
            .iter()
            .any(|command| command["type"] == "playing" || command["type"] == "sound"),
        "{}",
        json!(during)
    );
}

#[test]
fn dropped_it_crouches_then_sits() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.carry(true, T0 + 1000.0);
    director.drain();
    director.carry(false, T0 + 5000.0);
    let landing = drain(&mut director);
    assert!(stops(&landing).contains(&"dangle"), "{}", json!(landing));
    assert_eq!(poses(&landing), ["crouch"]);
    let after = advance(&mut director, T0 + 5400.0);
    assert_eq!(poses(&after), ["sit"]);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn being_carried_while_asleep_wakes_it_up() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    advance(&mut director, T0 + DOZE + 5000.0);
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
    director.carry(true, T0 + DOZE + 6000.0);
    director.carry(false, T0 + DOZE + 8000.0);
    advance(&mut director, T0 + DOZE + 9000.0);
    assert_eq!(
        director.attitude(),
        Some(Attitude::Watch),
        "it does not lie down again right away"
    );
}
