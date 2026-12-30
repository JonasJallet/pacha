use super::{DOZE, base, cue, new_director};
use crate::director::{
    NOTHING, T0, advance, calm, count, drain, failed, finished, plays, poses, scene, waiting,
    working,
};
use pacha_core::director::{Attitude, CueKind, CueMood};
use pacha_core::engine::Mood;
use serde_json::{Value, json};

#[test]
fn with_no_session_at_work_the_cat_sleeps() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    let commands = drain(&mut director);
    assert_eq!(poses(&commands), ["loaf"]);
    assert_eq!(
        commands[0]["now"], true,
        "at start, it is already lying down"
    );
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
}

#[test]
fn the_same_state_repeated_gives_no_new_command() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.view(&calm(), T0 + 10.0);
    director.view(&scene(&[], false, Mood::Calm), T0 + 20.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn a_session_at_work_wakes_it_up_it_sits_and_stretches() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.view(&working(), T0 + 5000.0);
    let commands = advance(&mut director, T0 + 6000.0);
    assert_eq!(poses(&commands), ["sit"]);
    assert!(
        plays(&commands).contains(&"stretch"),
        "{:?}",
        plays(&commands)
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn it_waits_for_the_calm_to_last_before_lying_down_again() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.view(&calm(), T0 + 1000.0);
    assert_eq!(
        poses(&advance(&mut director, T0 + 1000.0 + DOZE - 1.0)),
        NOTHING,
        "not yet"
    );
    let commands = advance(&mut director, T0 + 1000.0 + DOZE + 500.0);
    assert_eq!(poses(&commands), ["loaf"]);
}

#[test]
fn half_of_the_time_it_turns_around_before_lying_down() {
    let turns = (1..=40)
        .filter(|seed| {
            let mut director = new_director(base(), *seed);
            director.view(&working(), T0);
            director.view(&calm(), T0 + 1000.0);
            advance(&mut director, T0 + 1000.0 + DOZE - 1.0);
            let commands = advance(&mut director, T0 + 1000.0 + DOZE);
            match commands.as_slice() {
                [pose] => {
                    assert_eq!(pose["name"], "loaf");
                    false
                }
                [spin, pose] => {
                    assert_eq!(
                        (&spin["name"], &pose["name"]),
                        (&json!("spin"), &json!("loaf"))
                    );
                    true
                }
                _ => panic!("{}", json!(commands)),
            }
        })
        .count();
    assert!((10..=30).contains(&turns), "{turns} times out of 40");
}

#[test]
fn if_work_resumes_before_that_it_stays_seated() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.view(&working(), T0 + 5000.0);
    assert_eq!(
        poses(&advance(&mut director, T0 + 3.0 * DOZE))
            .into_iter()
            .filter(|pose| *pose == "loaf")
            .collect::<Vec<_>>(),
        NOTHING
    );
}

#[test]
fn a_session_waiting_for_the_user_it_stands_alert() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    assert_eq!(poses(&drain(&mut director)), ["alert"]);
    assert_eq!(director.attitude(), Some(Attitude::Waiting));
}

#[test]
fn a_request_bubble_it_knocks_then_calls_less_and_less() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 100.0);
    let first = drain(&mut director);
    assert_eq!(poses(&first), ["wave"]);
    assert_eq!(plays(&first), ["knock"]);
    let calls = |commands: &[Value]| {
        let played = plays(commands);
        count(&played, "wave") + count(&played, "knock")
    };
    let early = calls(&advance(&mut director, T0 + 30_100.0));
    assert!((4..=6).contains(&early), "{early} calls in 30 s");
    advance(&mut director, T0 + 300_000.0);
    let late = advance(&mut director, T0 + 420_000.0);
    assert!((3..=8).contains(&calls(&late)), "{} in 2 min", calls(&late));
    assert!(
        plays(&late).len() > calls(&late),
        "between two calls, it does something else"
    );

    director.bubble_gone(1, T0 + 420_100.0);
    let after = drain(&mut director);
    assert_eq!(
        poses(&after),
        ["alert"],
        "once the bubble is gone, it stays alert"
    );
}

#[test]
fn closing_a_bubble_other_than_the_one_shown_is_ignored() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.bubble(&cue(4, CueKind::Permission, CueMood::Waiting), T0);
    director.drain();
    director.bubble_gone(3, T0 + 100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Call));
}

#[test]
fn it_insists_then_shouts() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Insisting), T0);
    let insist = advance(&mut director, T0 + 1000.0);
    assert_eq!(poses(&insist), ["alert", "wave"]);
    assert_eq!(plays(&insist), ["knock"]);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 2000.0);
    let scream = advance(&mut director, T0 + 30_000.0);
    assert_eq!(poses(&scream), ["scream"]);
    let calls = plays(&scream);
    assert_eq!(calls.first(), Some(&"meow"));
    assert!(calls.len() >= 6, "it calls without a break: {calls:?}");
    assert!(
        calls
            .iter()
            .skip(1)
            .all(|play| ["knock", "wave"].contains(play))
    );
}

#[test]
fn good_news_it_jumps_for_joy_then_sits_back_down() {
    let mut director = new_director(base(), 7);
    director.view(&finished(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Done, CueMood::Happy), T0);
    let commands = drain(&mut director);
    assert_eq!(poses(&commands), ["happy"]);
    assert_eq!(plays(&commands), ["joy", "quiver"]);
    advance(&mut director, T0 + 3000.0);
    director.bubble_gone(1, T0 + 9000.0);
    assert_eq!(poses(&drain(&mut director)), ["sit"]);
    assert_eq!(director.attitude(), Some(Attitude::Pleased));
}

#[test]
fn a_failed_session_it_is_sad() {
    let mut director = new_director(base(), 7);
    director.view(&failed(), T0);
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0 + 10.0);
    let commands = advance(&mut director, T0 + 1000.0);
    assert_eq!(poses(&commands), ["sad"]);
    assert_eq!(plays(&commands), ["sad"]);
}
