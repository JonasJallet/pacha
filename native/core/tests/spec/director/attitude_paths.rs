use super::{T0, calm, drain, finished, laser, life, waiting, working};
use pacha_core::director::{Attitude, CueKind, CueMood, Director, Gesture};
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

pub(super) fn frozen() -> Director {
    life::new_director(laser::base(), 7)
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
    let mut director = frozen();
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
    let mut director = frozen();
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
    let mut director = frozen();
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
    let mut director = frozen();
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
