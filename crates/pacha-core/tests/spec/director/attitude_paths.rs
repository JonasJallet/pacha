use super::timing::frozen;
use super::yarn_game::{self, flat, timed};
use super::{T0, calm, drain, failed, finished, laser, life, scene, waiting, working};
use pacha_core::director::{
    Attitude, CatCommand, CueKind, CueMood, Director, DirectorSettings, Gesture, Life, Scene,
};
use pacha_core::engine::{Mood, SessionState};
use serde_json::{Value, json};
use std::collections::BTreeSet;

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

pub(super) fn pose(name: &str, now: bool) -> Value {
    json!({"type": "pose", "name": name, "now": now})
}

pub(super) fn play(name: &str, now: bool) -> Value {
    json!({"type": "play", "name": name, "now": now})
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

pub(super) fn sick() -> Scene {
    Scene {
        sick: true,
        ..calm()
    }
}

pub(super) fn later(director: &mut Director, from: f64, until: f64) -> Vec<(f64, Value)> {
    timed(director, T0 + from, T0 + until)
        .into_iter()
        .map(|(at, command)| (at - T0, command))
        .collect()
}

#[test]
fn in_safe_mode_good_news_is_a_pose_and_nothing_else() {
    for (mood, attitude) in [
        (CueMood::Happy, Attitude::Joy),
        (CueMood::Party, Attitude::Party),
    ] {
        let mut director = Director::new(life::base(), 7, true);
        director.view(&finished(), T0);
        director.drain();
        director.bubble(&life::cue(1, CueKind::Done, mood), T0 + 100.0);
        assert_eq!(
            seen(&mut director),
            (vec![pose("happy", true)], None, Some(attitude))
        );
    }
}

#[test]
fn hovered_again_it_tilts_its_head_only_five_seconds_later() {
    let mut director = frozen();
    let mut hovered = |after: f64| {
        director.gesture(Gesture::Hover, T0 + after);
        seen(&mut director)
    };
    let tilted = (vec![play("tilt", false)], None, Some(Attitude::Watch));
    assert_eq!(hovered(1000.0), tilted);
    assert_eq!(hovered(5999.0), (vec![], None, Some(Attitude::Watch)));
    assert_eq!(hovered(6000.0), tilted);
    director.view(&calm(), T0 + 7000.0);
    director.gesture(Gesture::Hover, T0 + 12_000.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![play("tilt", false)],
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
        [sound("meow"), pose("wave", true), play("knock", true)]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Insisting, 1000.0),
        [play("knock", true)]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Shouting, 2000.0),
        [
            pose("scream", true),
            play("meow", true),
            play("knock", false)
        ]
    );
    assert_eq!(
        told(CueKind::Failed, CueMood::Error, 3000.0),
        [pose("sad", true), play("sad", true)]
    );
    assert_eq!(
        told(CueKind::Failed, CueMood::Error, 5100.0),
        [sound("meowSad"), play("sad", true)]
    );
    assert_eq!(
        told(CueKind::Permission, CueMood::Insisting, 6000.0),
        [pose("wave", true), play("knock", true)]
    );
}

#[test]
fn good_news_while_petted_is_only_a_mrrp_until_the_hand_leaves() {
    let mut director = frozen();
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
            vec![
                stop("purr"),
                hush(),
                play("joy", true),
                play("quiver", false)
            ],
            None,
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
            vec![sound("purr"), pose("loaf", true), play("purr", true)],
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
fn the_first_gesture_comes_soon_and_sleep_settles_first() {
    for (scene, after) in [
        (working(), 1200.0),
        (finished(), 1200.0),
        (waiting(), 1200.0),
        (failed(), 1200.0),
        (sick(), 1200.0),
        (calm(), 5000.0),
    ] {
        for life in [Life::Lively, Life::Calm] {
            let settings = DirectorSettings {
                life,
                ..life::base()
            };
            let mut director = life::new_director(settings, 7);
            director.view(&scene, T0);
            assert_eq!(director.next_deadline(), Some(T0 + after), "{scene:?}");
        }
    }
}

#[test]
fn a_gesture_waits_for_the_one_before_it_to_end() {
    let mut director = life::new_director(life::base(), 7);
    director.view(&working(), T0);
    director.drain();
    for _ in 0..200 {
        let at = director.next_deadline().unwrap_or(f64::NAN);
        director.tick(at);
        let commands = director.drain();
        let [command] = commands.as_slice() else {
            panic!("{commands:?}");
        };
        if let CatCommand::Play { name, now } = command {
            assert!(!now, "{name:?} waits for its turn");
            let next = director.next_deadline().unwrap_or(f64::NAN);
            assert!(next >= at + name.lasts() + 500.0, "{name:?}");
        }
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
        (vec![pose("sad", true)], None, Some(Attitude::Sick))
    );
}

#[test]
fn from_one_state_to_the_next_it_changes_pose_in_its_own_time() {
    let mut director = frozen();
    for (after, scene, commands, attitude) in [
        (1000.0, failed(), vec![pose("sad", false)], Attitude::Error),
        (2000.0, working(), vec![pose("sit", false)], Attitude::Watch),
        (
            3000.0,
            sick(),
            vec![pose("sad", true), play("sick", true)],
            Attitude::Sick,
        ),
        (
            4000.0,
            waiting(),
            vec![pose("alert", false)],
            Attitude::Waiting,
        ),
        (
            5000.0,
            finished(),
            vec![pose("sit", false)],
            Attitude::Pleased,
        ),
    ] {
        director.view(&scene, T0 + after);
        assert_eq!(seen(&mut director), (commands, None, Some(attitude)));
    }
}

#[test]
fn woken_up_it_stretches_unless_something_is_wrong() {
    let stretch = || play("stretch", false);
    for (scene, commands) in [
        (waiting(), vec![pose("alert", false), stretch()]),
        (finished(), vec![pose("sit", false), stretch()]),
        (failed(), vec![pose("sad", false)]),
        (sick(), vec![pose("sad", true), play("sick", true)]),
    ] {
        let mut director = laser::new_director(laser::base());
        director.view(&calm(), T0);
        director.drain();
        director.view(&scene, T0 + 1000.0);
        assert_eq!(drain(&mut director), commands, "{scene:?}");
    }
}

#[test]
fn from_its_curl_it_opens_its_eyes_before_it_sits_and_from_anywhere_else_it_stretches() {
    let mut places = BTreeSet::new();
    for seed in 1..=40 {
        let mut director = life::new_director(life::base(), seed);
        director.view(&calm(), T0);
        let slept = later(&mut director, 0.0, 20_000.0);
        let place = slept
            .iter()
            .rev()
            .find(|(_, command)| command["type"] == "pose")
            .and_then(|(_, command)| command["name"].as_str())
            .map(str::to_owned);
        director.view(&working(), T0 + 20_000.0);
        let woken = if place.as_deref() == Some("curl") {
            [play("wake", false), pose("sit", false)]
        } else {
            [pose("sit", false), play("stretch", false)]
        };
        assert_eq!(drain(&mut director), woken, "seed {seed}, {place:?}");
        places.insert(place);
    }
    assert!(places.contains(&Some("curl".to_owned())), "{places:?}");
    assert!(places.len() > 1, "{places:?}");
}

#[test]
fn every_bubble_has_its_own_entrance() {
    let entrances = [
        (
            CueMood::Waiting,
            vec![pose("wave", true), play("knock", true)],
            5200.0,
        ),
        (
            CueMood::Insisting,
            vec![pose("wave", true), play("knock", true)],
            5200.0,
        ),
        (
            CueMood::Shouting,
            vec![
                pose("scream", true),
                play("meow", true),
                play("knock", false),
            ],
            7100.0,
        ),
        (
            CueMood::Error,
            vec![pose("sad", true), play("sad", true)],
            4400.0,
        ),
        (
            CueMood::Happy,
            vec![
                pose("happy", true),
                play("joy", true),
                play("quiver", false),
            ],
            5100.0,
        ),
        (
            CueMood::Party,
            vec![
                pose("happy", true),
                play("joy", true),
                play("joy", false),
                play("quiver", false),
            ],
            7000.0,
        ),
        (
            CueMood::Sick,
            vec![pose("sad", true), play("sick", true)],
            5000.0,
        ),
        (
            CueMood::Other,
            vec![pose("sit", true), play("meow", true), play("nod", false)],
            3100.0,
        ),
    ];
    for (mood, shown, busy) in entrances {
        let mut director = life::new_director(life::base(), 7);
        director.view(&waiting(), T0);
        director.drain();
        director.bubble(&life::cue(1, CueKind::Other, mood), T0 + 1000.0);
        assert_eq!(drain(&mut director), shown, "{mood:?}");
        assert_eq!(
            director.next_deadline(),
            Some(T0 + 2200.0 + busy),
            "its next gesture comes after the entrance, {mood:?}"
        );
        director.bubble_gone(1, T0 + 9000.0);
        assert_eq!(drain(&mut director), [pose("alert", false)], "{mood:?}");
        director.view(&working(), T0 + 9100.0);
        assert_eq!(drain(&mut director), [pose("sit", false)], "{mood:?}");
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
        (vec![], Some(7400.0), Some(Attitude::Call))
    );
}

#[test]
fn sad_it_still_reacts_to_a_hover_but_not_when_sick() {
    for (scene, tilts, attitude) in [
        (failed(), vec![play("tilt", false)], Attitude::Error),
        (sick(), vec![], Attitude::Sick),
    ] {
        let mut director = laser::new_director(laser::base());
        director.view(&scene, T0);
        director.drain();
        director.gesture(Gesture::Hover, T0 + 1000.0);
        assert_eq!(seen(&mut director), (tilts, None, Some(attitude)));
    }
}

#[test]
fn closing_a_bubble_when_none_is_shown_decides_nothing() {
    let mut director = frozen();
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
    assert_eq!(drain(&mut awake), [play("tilt", false)]);
    awake.bubble(&life::cue(1, CueKind::Permission, CueMood::Waiting), 200.0);
    assert_eq!(
        drain(&mut awake),
        [sound("meow"), pose("wave", true), play("knock", true)]
    );
    awake.bubble(&life::cue(1, CueKind::Done, CueMood::Happy), 300.0);
    assert_eq!(
        drain(&mut awake),
        [
            sound("mrrp"),
            pose("happy", true),
            play("joy", true),
            play("quiver", false)
        ]
    );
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
            vec![stop("purr"), hush(), pose("sit", false)],
            Some(3700.0),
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
            Some(7500.0),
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
            vec![sound("purr"), pose("loaf", true), play("purr", true)],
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
            vec![json!({"type": "playing"}), pose("stand", true)],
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
                pose("scream", true),
                play("meow", true),
                play("knock", false),
            ],
            Some(11_300.0),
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
                pose("sit", false),
            ],
            Some(3200.0),
            Some(Attitude::Watch)
        )
    );
    let commands = later(&mut director, 2000.0, 22_000.0);
    let lies = |(_, command): &&(f64, Value)| command["name"] == "loaf";
    assert_eq!(
        commands.iter().find(lies),
        Some(&(22_000.0, pose("loaf", false)))
    );
}

#[test]
fn it_lies_down_to_nap_next_to_the_ball() {
    let mut director = yarn_game::started(
        DirectorSettings {
            yarn_awake_ms: 20_000.0,
            ..yarn_game::base()
        },
        &flat(),
        3,
    );
    let nap = 21_794.318_603_515_625;
    let commands = later(&mut director, 1000.0, nap);
    assert_eq!(director.attitude(), Some(Attitude::YarnNap));
    assert_eq!(
        commands
            .into_iter()
            .skip_while(|(at, _)| *at < nap)
            .map(|(_, command)| command)
            .collect::<Vec<_>>(),
        [stop("walk"), pose("loaf", false)]
    );
}
