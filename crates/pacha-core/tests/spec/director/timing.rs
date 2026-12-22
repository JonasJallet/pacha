use super::{T0, calm, drain, laser, life, plays, working};
use pacha_core::director::{Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Gesture};
use serde_json::{Value, json};

pub(super) fn frozen() -> Director {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.drain();
    director
}

#[test]
fn an_insisting_bubble_hops_in_the_same_call() {
    let mut director = life::new_director(life::base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.bubble(
        &Cue {
            id: 1,
            kind: CueKind::Permission,
            mood: CueMood::Insisting,
        },
        T0 + 1000.0,
    );
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "sound", "name": "meowLong"}),
            json!({"type": "pose", "name": "wave", "seconds": 0.25, "ease": "back"}),
            json!({"type": "play", "name": "hop"}),
            json!({"type": "play", "name": "waving"}),
        ]
    );
}

#[test]
fn a_wakeup_late_by_exactly_the_late_limit_still_plays_its_move() {
    let played_when_late_by = |late: f64| {
        let mut director = life::new_director(life::base(), 7);
        director.view(&working(), T0);
        director.drain();
        let next = director.next_deadline().unwrap();
        director.tick(next + late);
        plays(&drain(&mut director)).len()
    };
    assert_eq!(played_when_late_by(2000.0), 1);
    assert_eq!(played_when_late_by(2000.5), 0);
}

#[test]
fn idle_timers_keep_their_order_when_set_again() {
    let mut director = life::new_director(life::base(), 13);
    director.view(&working(), T0);
    director.drain();
    assert_eq!(director.next_deadline(), Some(T0 + 4765.0));
    director.tick(T0 + 4765.0);
    assert_eq!(
        drain(&mut director),
        [json!({"type": "play", "name": "blink"})]
    );
    assert_eq!(director.next_deadline(), Some(T0 + 7292.0));
    director.tick(T0 + 13_682.0);
    assert_eq!(plays(&drain(&mut director)), ["tailSwish", "earTwitchL"]);
    assert_eq!(director.next_deadline(), Some(T0 + 16_547.0));
}

#[test]
fn a_pet_while_carried_sets_no_deadline() {
    let carried = || {
        let mut director = frozen();
        director.carry(true, T0 + 1000.0);
        director
    };
    let mut held = carried();
    held.gesture(Gesture::Pet, T0 + 1300.0);
    assert_eq!(held.next_deadline(), None);
    let mut dropped = carried();
    dropped.gesture(Gesture::Pet, T0 + 2700.0);
    dropped.carry(false, T0 + 3000.0);
    dropped.drain();
    dropped.tick(T0 + 3250.0);
    assert_eq!(
        drain(&mut dropped),
        [json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"})]
    );
    assert_eq!(dropped.next_deadline(), None);
    assert_eq!(dropped.attitude(), Some(Attitude::Watch));
}

#[test]
fn picking_the_cat_up_ends_its_petting() {
    let mut director = frozen();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.drain();
    assert_eq!(director.next_deadline(), Some(T0 + 2500.0));
    director.carry(true, T0 + 1500.0);
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "stop", "name": "purr"}),
            json!({"type": "hush"}),
            json!({"type": "pose", "name": "held", "seconds": 0.15, "ease": "out"}),
            json!({"type": "play", "name": "dangle"}),
        ]
    );
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn a_pet_during_a_laser_game_is_ignored() {
    let mut director = laser::started(laser::base());
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1500.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.next_deadline(), Some(T0 + 31_000.0));
    director.play(false, None, T0 + 2000.0);
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "played", "catches": 0, "x": 1000}),
            json!({"type": "face", "right": false}),
            json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}),
        ]
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn a_game_end_due_with_a_pending_run_comes_first() {
    let running = |settings: DirectorSettings, dot: f64| {
        let mut director = laser::started(settings);
        director.drain();
        director.pointer(Some(dot), Some(0.0), T0 + 2000.0);
        director.drain();
        director
    };
    let ended = |x: u32| {
        [
            json!({"type": "played", "catches": 0, "x": x}),
            json!({"type": "face", "right": false}),
            json!({"type": "stop", "name": "run"}),
            json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"}),
        ]
    };
    let mut late = running(laser::base(), 300.0);
    late.tick(T0 + 40_000.0);
    assert_eq!(drain(&mut late), ended(350));
    assert_eq!(late.next_deadline(), None);
    assert_eq!(late.attitude(), Some(Attitude::Watch));
    let mut shared = running(
        DirectorSettings {
            play_idle_stop_ms: 500.0 / 600.0 * 1000.0,
            ..laser::base()
        },
        700.0,
    );
    assert_eq!(
        shared.next_deadline(),
        Some(T0 + 2000.0 + 500.0 / 600.0 * 1000.0)
    );
    shared.tick(T0 + 2000.0 + 500.0 / 600.0 * 1000.0);
    assert_eq!(drain(&mut shared), ended(750));
}

#[test]
fn a_configure_that_changes_the_attitude_draws_the_idle_timers_again() {
    let mut director = life::new_director(life::base(), 7);
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    director.drain();
    director.configure(
        &DirectorSettings {
            doze_ms: 500.0,
            ..life::base()
        },
        T0 + 4000.0,
    );
    assert_eq!(
        drain(&mut director),
        [
            json!({"type": "pose", "name": "loaf", "seconds": 0.45, "ease": "inout"}),
            json!({"type": "play", "name": "plop"}),
        ]
    );
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
    assert_eq!(director.next_deadline(), Some(T0 + 11_460.0));
}
