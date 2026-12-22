use super::yarn_game::{self, flat, timed};
use super::{T0, calm, drain, failed, finished, laser, life, scene, waiting, working};
use pacha_core::director::{
    Attitude, CueKind, CueMood, Director, DirectorSettings, Gesture, Life, Scene,
};
use pacha_core::engine::{Mood, SessionState};
use serde_json::{Value, json};

pub(super) type Seen = (Vec<Value>, Option<f64>, Option<Attitude>);

pub(super) fn seen(director: &mut Director) -> Seen {
    let commands = drain(director);
    let deadline = director.next_deadline().map(|at| at - T0);
    (commands, deadline, director.attitude())
}

pub(super) fn woken(director: &mut Director, after: f64) -> Seen {
    director.tick(T0 + after);
    seen(director)
}

pub(super) fn pose(name: &str, seconds: f64, ease: &str) -> Value {
    let seconds = if seconds == 0.0 {
        json!(0)
    } else {
        json!(seconds)
    };
    json!({"type": "pose", "name": name, "seconds": seconds, "ease": ease})
}

pub(super) fn play(name: &str) -> Value {
    json!({"type": "play", "name": name})
}

pub(super) fn stop(name: &str) -> Value {
    json!({"type": "stop", "name": name})
}

pub(super) fn sound(name: &str) -> Value {
    json!({"type": "sound", "name": name})
}

pub(super) fn hush() -> Value {
    json!({"type": "hush"})
}

fn sick() -> Scene {
    Scene {
        sick: true,
        ..calm()
    }
}

fn later(director: &mut Director, from: f64, until: f64) -> Vec<(f64, Value)> {
    timed(director, T0 + from, T0 + until)
        .into_iter()
        .map(|(at, command)| (at - T0, command))
        .collect()
}

#[test]
fn in_safe_mode_it_still_sits_down_to_tell_the_good_news() {
    for (mood, attitude, told) in [
        (CueMood::Happy, Attitude::Joy, 1500.0),
        (CueMood::Party, Attitude::Party, 2000.0),
    ] {
        let mut director = Director::new(life::base(), 7, true);
        director.view(&finished(), T0);
        director.drain();
        director.bubble(&life::cue(1, CueKind::Done, mood), T0 + 100.0);
        assert_eq!(
            seen(&mut director),
            (vec![pose("happy", 0.0, "back")], Some(told), Some(attitude))
        );
        assert_eq!(
            woken(&mut director, told),
            (vec![pose("sit", 0.0, "back")], None, Some(Attitude::Speak))
        );
    }
}

#[test]
fn shouting_it_shakes_every_2600_ms_and_has_nothing_to_stop() {
    let mut director = life::new_director(life::base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&life::cue(1, CueKind::Other, CueMood::Shouting), T0 + 100.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![pose("scream", 0.25, "back"), play("shake")],
            Some(2700.0),
            Some(Attitude::Scream)
        )
    );
    assert_eq!(
        woken(&mut director, 2700.0),
        (vec![play("shake")], Some(5300.0), Some(Attitude::Scream))
    );
    assert_eq!(
        woken(&mut director, 5300.0),
        (vec![play("shake")], Some(7900.0), Some(Attitude::Scream))
    );
    director.bubble_gone(1, T0 + 6000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![pose("alert", 0.25, "back")],
            Some(10_122.0),
            Some(Attitude::Waiting)
        )
    );
}

#[test]
fn hovered_again_it_tilts_its_head_only_five_seconds_later() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.drain();
    let mut hovered = |after: f64| {
        director.gesture(Gesture::Hover, T0 + after);
        seen(&mut director)
    };
    let tilted = (vec![play("headTilt")], None, Some(Attitude::Watch));
    assert_eq!(hovered(1000.0), tilted);
    assert_eq!(hovered(5999.0), (vec![], None, Some(Attitude::Watch)));
    assert_eq!(hovered(6000.0), tilted);
    director.view(&calm(), T0 + 7000.0);
    director.gesture(Gesture::Hover, T0 + 12_000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![play("headTilt")],
            Some(27_000.0),
            Some(Attitude::Watch)
        )
    );
}

#[test]
fn the_four_meows_share_the_same_five_seconds() {
    let mut director = laser::new_director(laser::base());
    director.view(&waiting(), T0);
    director.drain();
    let mut told = |kind: CueKind, mood: CueMood, after: f64| {
        director.bubble(&life::cue(1, kind, mood), T0 + after);
        drain(&mut director)
    };
    assert_eq!(
        told(CueKind::Permission, CueMood::Waiting, 100.0),
        [sound("meow"), pose("wave", 0.25, "back"), play("waving")]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Insisting, 1000.0),
        [stop("waving"), play("hop"), play("waving")]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Shouting, 2000.0),
        [stop("waving"), pose("scream", 0.25, "back"), play("shake")]
    );
    assert_eq!(
        told(CueKind::Failed, CueMood::Error, 3000.0),
        [pose("sad", 0.25, "back")]
    );
    assert_eq!(
        told(CueKind::Failed, CueMood::Error, 5100.0),
        [sound("meowSad")]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Insisting, 6000.0),
        [pose("wave", 0.25, "back"), play("hop"), play("waving")]
    );
}

#[test]
fn good_news_while_petted_is_only_a_mrrp_until_the_hand_leaves() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.drain();
    director.bubble(&life::cue(1, CueKind::Done, CueMood::Happy), T0 + 1200.0);
    assert_eq!(
        seen(&mut director),
        (vec![sound("mrrp")], Some(2500.0), Some(Attitude::Purr))
    );
    assert_eq!(
        woken(&mut director, 2500.0),
        (
            vec![stop("purr"), hush()],
            Some(2620.0),
            Some(Attitude::Joy)
        )
    );
}

#[test]
fn petted_before_it_has_seen_anything_it_purrs_asleep() {
    let mut director = laser::new_director(laser::base());
    director.gesture(Gesture::Pet, T0);
    assert_eq!(
        seen(&mut director),
        (
            vec![sound("purr"), pose("loaf", 0.0, "back"), play("purr")],
            Some(1500.0),
            Some(Attitude::PurrAsleep)
        )
    );
    assert_eq!(
        woken(&mut director, 1500.0),
        (vec![stop("purr"), hush()], None, Some(Attitude::Sleep))
    );
}

#[test]
fn each_idle_move_first_comes_in_its_own_time() {
    let awake: &[(&str, f64)] = &[
        ("blink", 2547.0),
        ("tailSwish", 9805.0),
        ("earTwitch", 29_584.0),
        ("look", 49_466.0),
        ("headTilt", 66_072.0),
    ];
    for (scene, moves) in [
        (working(), awake),
        (finished(), awake),
        (calm(), &[("snooze", 6547.0), ("earTwitch", 37_788.0)]),
        (failed(), &[("blink", 4047.0), ("droop", 14_620.0)]),
        (sick(), &[("sway", 9082.0)]),
    ] {
        for (name, after) in moves {
            assert_eq!(
                life::first_idle(name, &scene),
                Some(T0 + after),
                "{name} {scene:?}"
            );
        }
    }
}

#[test]
fn with_life_calm_it_moves_two_and_a_half_times_later() {
    for (scene, after) in [(working(), 6367.0), (calm(), 16_367.0)] {
        let mut director = life::new_director(
            DirectorSettings {
                life: Life::Calm,
                ..life::base()
            },
            7,
        );
        director.view(&scene, T0);
        assert_eq!(director.next_deadline(), Some(T0 + after), "{scene:?}");
    }
}

#[test]
fn only_a_session_at_work_or_asking_keeps_it_awake() {
    for (states, attitude) in [
        (vec![SessionState::Permission], Attitude::Watch),
        (
            vec![SessionState::Done, SessionState::Question],
            Attitude::Watch,
        ),
        (
            vec![SessionState::Done, SessionState::Failed, SessionState::Idle],
            Attitude::Sleep,
        ),
    ] {
        let mut director = laser::new_director(laser::base());
        director.view(&scene(&states, false, Mood::Calm), T0);
        assert_eq!(director.attitude(), Some(attitude), "{states:?}");
    }
}

#[test]
fn sick_with_a_session_waiting_it_looks_sick() {
    let mut director = laser::new_director(laser::base());
    director.view(
        &Scene {
            sick: true,
            ..waiting()
        },
        T0,
    );
    assert_eq!(
        seen(&mut director),
        (vec![pose("sad", 0.0, "back")], None, Some(Attitude::Sick))
    );
}

#[test]
fn from_one_state_to_the_next_it_takes_a_quarter_of_a_second() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.drain();
    for (after, scene, name, attitude) in [
        (1000.0, failed(), "sad", Attitude::Error),
        (2000.0, working(), "sit", Attitude::Watch),
        (3000.0, sick(), "sad", Attitude::Sick),
        (4000.0, waiting(), "alert", Attitude::Waiting),
        (5000.0, finished(), "sit", Attitude::Pleased),
    ] {
        director.view(&scene, T0 + after);
        assert_eq!(
            seen(&mut director),
            (vec![pose(name, 0.25, "back")], None, Some(attitude))
        );
    }
}

#[test]
fn woken_up_it_stretches_unless_something_is_wrong() {
    for (scene, name, stretches) in [
        (waiting(), "alert", true),
        (finished(), "sit", true),
        (failed(), "sad", false),
        (sick(), "sad", false),
    ] {
        let mut director = laser::new_director(laser::base());
        director.view(&calm(), T0);
        director.drain();
        director.view(&scene, T0 + 1000.0);
        assert_eq!(drain(&mut director), [pose(name, 0.25, "back")]);
        let stretch = if stretches {
            vec![(1250.0, play("stretch"))]
        } else {
            vec![]
        };
        assert_eq!(later(&mut director, 1000.0, 2000.0), stretch, "{scene:?}");
    }
}

#[test]
fn every_bubble_is_played_in_its_own_time() {
    let alert = || pose("alert", 0.25, "back");
    let happy = || vec![pose("happy", 0.25, "back")];
    for (mood, shown, played, gone) in [
        (
            CueMood::Waiting,
            vec![pose("wave", 0.25, "back"), play("waving")],
            vec![
                (1200.0, play("talk")),
                (2800.0, stop("waving")),
                (5122.0, play("blink")),
                (8000.0, play("waving")),
                (8653.0, play("blink")),
            ],
            vec![stop("talk"), stop("waving"), alert()],
        ),
        (
            CueMood::Insisting,
            vec![pose("wave", 0.25, "back"), play("hop"), play("waving")],
            vec![
                (1600.0, play("talk")),
                (2800.0, stop("waving")),
                (5122.0, play("blink")),
                (5500.0, play("waving")),
                (7300.0, stop("waving")),
                (8653.0, play("blink")),
            ],
            vec![stop("talk"), alert()],
        ),
        (
            CueMood::Error,
            vec![pose("sad", 0.25, "back")],
            vec![(1300.0, play("droop")), (6622.0, play("blink"))],
            vec![alert()],
        ),
        (
            CueMood::Happy,
            happy(),
            vec![
                (1120.0, play("hop")),
                (2400.0, pose("sit", 0.25, "back")),
                (2550.0, play("talk")),
                (3300.0, play("nod")),
                (6522.0, play("blink")),
            ],
            vec![stop("talk"), alert()],
        ),
        (
            CueMood::Party,
            happy(),
            vec![
                (1120.0, play("hop")),
                (1720.0, play("hop")),
                (2900.0, pose("sit", 0.25, "back")),
                (3050.0, play("talk")),
                (3800.0, play("nod")),
                (7022.0, play("blink")),
            ],
            vec![stop("talk"), alert()],
        ),
        (
            CueMood::Sick,
            vec![pose("sad", 0.25, "back")],
            vec![],
            vec![alert()],
        ),
        (
            CueMood::Other,
            vec![pose("sit", 0.25, "back")],
            vec![
                (1150.0, play("talk")),
                (1900.0, play("nod")),
                (5122.0, play("blink")),
                (8653.0, play("blink")),
            ],
            vec![stop("talk"), alert()],
        ),
    ] {
        let mut director = life::new_director(life::base(), 7);
        director.view(&waiting(), T0);
        director.drain();
        director.bubble(&life::cue(1, CueKind::Other, mood), T0 + 1000.0);
        assert_eq!(drain(&mut director), shown, "{mood:?}");
        assert_eq!(later(&mut director, 1000.0, 9000.0), played, "{mood:?}");
        director.bubble_gone(1, T0 + 9000.0);
        assert_eq!(drain(&mut director), gone, "{mood:?}");
        director.view(&working(), T0 + 9100.0);
        assert_eq!(
            drain(&mut director),
            [pose("sit", 0.25, "back")],
            "{mood:?}"
        );
    }
}

#[test]
fn hovered_while_it_shows_a_bubble_it_does_not_react() {
    let mut director = laser::new_director(laser::base());
    director.view(&waiting(), T0);
    director.bubble(&life::cue(1, CueKind::Other, CueMood::Waiting), T0 + 1000.0);
    director.drain();
    director.gesture(Gesture::Hover, T0 + 1100.0);
    assert_eq!(
        seen(&mut director),
        (vec![], Some(1200.0), Some(Attitude::Call))
    );
}

#[test]
fn woken_late_it_plays_all_it_missed_in_order() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.bubble(&life::cue(1, CueKind::Other, CueMood::Other), T0 + 1000.0);
    director.drain();
    assert_eq!(
        woken(&mut director, 3000.0),
        (vec![play("talk"), play("nod")], None, Some(Attitude::Speak))
    );
}

#[test]
fn closing_a_bubble_when_none_is_shown_decides_nothing() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.drain();
    director.bubble_gone(1, T0 + 22_000.0);
    assert_eq!(
        seen(&mut director),
        (vec![], Some(21_000.0), Some(Attitude::Watch))
    );
}

#[test]
fn its_first_hover_and_its_first_sounds_never_wait() {
    let mut awake = laser::new_director(laser::base());
    awake.view(&working(), 0.0);
    awake.drain();
    awake.gesture(Gesture::Hover, 100.0);
    assert_eq!(drain(&mut awake), [play("headTilt")]);
    awake.bubble(&life::cue(1, CueKind::Permission, CueMood::Waiting), 200.0);
    assert_eq!(
        drain(&mut awake),
        [sound("meow"), pose("wave", 0.25, "back"), play("waving")]
    );
    awake.bubble(&life::cue(1, CueKind::Done, CueMood::Happy), 300.0);
    assert_eq!(
        drain(&mut awake),
        [sound("mrrp"), stop("waving"), pose("happy", 0.25, "back")]
    );
    let mut asleep = life::new_director(laser::base(), 7);
    asleep.view(&calm(), 0.0);
    asleep.drain();
    asleep.gesture(Gesture::Hover, 100.0);
    assert_eq!(drain(&mut asleep), [play("earTwitch")]);
}

#[test]
fn it_twitches_one_ear_or_the_other_with_even_odds() {
    for (seed, ear) in [(4_173_404_078, "earTwitch"), (3_010_807_083, "earTwitchL")] {
        let mut director = life::new_director(laser::base(), seed);
        director.view(&calm(), T0);
        director.drain();
        director.gesture(Gesture::Hover, T0 + 1000.0);
        assert_eq!(drain(&mut director), [play(ear)]);
    }
}

#[test]
fn while_it_purrs_no_idle_move_is_drawn() {
    let mut awake = life::new_director(life::base(), 7);
    awake.view(&working(), T0);
    awake.gesture(Gesture::Pet, T0 + 1000.0);
    awake.drain();
    assert_eq!(
        woken(&mut awake, 2500.0),
        (
            vec![stop("purr"), hush(), pose("sit", 0.25, "back")],
            Some(6622.0),
            Some(Attitude::Watch)
        )
    );
    let mut asleep = life::new_director(life::base(), 7);
    asleep.view(&calm(), T0);
    asleep.gesture(Gesture::Pet, T0 + 1000.0);
    asleep.drain();
    assert_eq!(
        woken(&mut asleep, 2500.0),
        (
            vec![stop("purr"), hush()],
            Some(12_908.0),
            Some(Attitude::Sleep)
        )
    );
}

#[test]
fn petted_in_its_sleep_under_a_bubble_it_lies_down_to_purr() {
    let mut director = laser::new_director(laser::base());
    director.view(&calm(), T0);
    director.bubble(&life::cue(1, CueKind::Other, CueMood::Other), T0 + 1000.0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1100.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![sound("purr"), pose("loaf", 0.25, "back"), play("purr")],
            Some(2600.0),
            Some(Attitude::PurrAsleep)
        )
    );
}

#[test]
fn a_game_hides_the_bubble_until_it_ends() {
    let mut director = laser::new_director(laser::base());
    director.view(&waiting(), T0);
    director.bubble(
        &life::cue(1, CueKind::Other, CueMood::Shouting),
        T0 + 1000.0,
    );
    director.drain();
    director.play(true, Some(&flat()), T0 + 2000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![json!({"type": "playing"}), pose("stand", 0.22, "out")],
            Some(32_000.0),
            Some(Attitude::Play)
        )
    );
    director.play(false, None, T0 + 3000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![
                json!({"type": "played", "catches": 0, "x": 700}),
                json!({"type": "face", "right": false}),
                pose("scream", 0.25, "back"),
                play("shake"),
            ],
            Some(5600.0),
            Some(Attitude::Scream)
        )
    );
}

#[test]
fn woken_by_a_game_it_waits_before_it_lies_down_again() {
    let mut director = life::new_director(life::base(), 7);
    director.view(&calm(), T0);
    director.play(true, Some(&flat()), T0 + 1000.0);
    director.drain();
    director.play(false, None, T0 + 2000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![
                json!({"type": "played", "catches": 0, "x": 700}),
                json!({"type": "face", "right": false}),
                pose("sit", 0.25, "back"),
            ],
            Some(8408.0),
            Some(Attitude::Watch)
        )
    );
    assert_eq!(
        later(&mut director, 2000.0, 22_000.0),
        [
            (8408.0, play("blink")),
            (11_868.0, play("blink")),
            (16_581.0, play("blink")),
            (20_087.0, play("tailSwish")),
            (22_000.0, pose("loaf", 0.45, "inout")),
            (22_000.0, play("plop")),
        ]
    );
}

#[test]
fn it_lies_down_with_a_plop_to_nap_next_to_the_ball() {
    let mut director = yarn_game::started(
        DirectorSettings {
            yarn_awake_ms: 20_000.0,
            ..yarn_game::base()
        },
        &flat(),
        3,
    );
    let nap = 21_917.651_855_468_75;
    let commands = later(&mut director, 1000.0, nap);
    assert_eq!(director.attitude(), Some(Attitude::YarnNap));
    assert_eq!(
        commands
            .into_iter()
            .skip_while(|(at, _)| *at < nap)
            .map(|(_, command)| command)
            .collect::<Vec<_>>(),
        [stop("walk"), pose("loaf", 0.45, "inout"), play("plop")]
    );
}
