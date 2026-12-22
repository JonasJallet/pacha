use super::attitude_paths::{Seen, hush, play, pose, seen, sound, stop, woken};
use super::{T0, calm, drain, laser, life, working};
use pacha_core::director::{Attitude, CueKind, CueMood, Director, Gesture, Scene};
use serde_json::json;

fn carried(scene: &Scene) -> Director {
    let mut director = laser::new_director(laser::base());
    director.view(scene, T0);
    director.carry(true, T0 + 1000.0);
    director.drain();
    director
}

fn landing() -> Director {
    let mut director = carried(&working());
    director.carry(false, T0 + 2000.0);
    assert_eq!(seen(&mut director), landed(2250.0));
    director
}

fn landed(until: f64) -> Seen {
    (
        vec![stop("dangle"), pose("crouch", 0.1, "out")],
        Some(until),
        Some(Attitude::Landed),
    )
}

fn held(deadline: Option<f64>) -> Seen {
    (
        vec![pose("held", 0.15, "out"), play("dangle")],
        deadline,
        Some(Attitude::Held),
    )
}

fn seated(deadline: Option<f64>) -> Seen {
    (
        vec![pose("sit", 0.25, "back")],
        deadline,
        Some(Attitude::Watch),
    )
}

fn asleep() -> Seen {
    (
        vec![pose("loaf", 0.45, "inout"), play("plop")],
        None,
        Some(Attitude::Sleep),
    )
}

#[test]
fn a_second_carry_decides_nothing_even_once_the_wait_is_over() {
    let mut director = laser::new_director(laser::base());
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.drain();
    director.carry(true, T0 + 2000.0);
    assert_eq!(seen(&mut director), held(Some(21_000.0)));
    director.carry(true, T0 + 22_000.0);
    assert_eq!(
        seen(&mut director),
        (vec![], Some(21_000.0), Some(Attitude::Held))
    );
    director.carry(false, T0 + 22_500.0);
    assert_eq!(seen(&mut director), landed(22_750.0));
    assert_eq!(woken(&mut director, 22_750.0), asleep());
}

#[test]
fn a_drop_without_a_carry_does_nothing() {
    let mut director = laser::new_director(laser::base());
    director.carry(false, T0);
    assert_eq!(seen(&mut director), (vec![], None, None));
    director.view(&working(), T0 + 1000.0);
    director.drain();
    director.carry(false, T0 + 2000.0);
    assert_eq!(seen(&mut director), (vec![], None, Some(Attitude::Watch)));
}

#[test]
fn carried_before_it_has_seen_anything_it_wakes_up_then_dozes_off() {
    let mut director = laser::new_director(laser::base());
    director.carry(true, T0);
    assert_eq!(
        seen(&mut director),
        (
            vec![pose("held", 0.0, "out"), play("dangle")],
            None,
            Some(Attitude::Held)
        )
    );
    director.carry(false, T0 + 1000.0);
    assert_eq!(seen(&mut director), landed(1250.0));
    assert_eq!(woken(&mut director, 1250.0), seated(Some(21_000.0)));
    assert_eq!(woken(&mut director, 21_000.0), asleep());
}

#[test]
fn carried_again_while_landing_it_lands_anew_at_the_next_drop() {
    let mut director = landing();
    director.carry(true, T0 + 2100.0);
    assert_eq!(seen(&mut director), held(None));
    director.carry(false, T0 + 3000.0);
    assert_eq!(seen(&mut director), landed(3250.0));
    assert_eq!(woken(&mut director, 3250.0), seated(None));
}

#[test]
fn woken_by_a_carry_it_counts_its_wait_from_the_first_drop() {
    let mut director = carried(&calm());
    director.carry(false, T0 + 2000.0);
    assert_eq!(seen(&mut director), landed(2250.0));
    director.carry(true, T0 + 2100.0);
    assert_eq!(seen(&mut director), held(Some(22_000.0)));
    director.carry(false, T0 + 2200.0);
    assert_eq!(seen(&mut director), landed(2450.0));
    assert_eq!(woken(&mut director, 2450.0), seated(Some(22_000.0)));
    assert_eq!(woken(&mut director, 22_000.0), asleep());
}

#[test]
fn a_bubble_while_landing_is_heard_at_once_and_shown_once_on_its_feet() {
    let mut called = landing();
    called.bubble(
        &life::cue(1, CueKind::Permission, CueMood::Waiting),
        T0 + 2100.0,
    );
    assert_eq!(
        seen(&mut called),
        (vec![sound("meow")], Some(2250.0), Some(Attitude::Landed))
    );
    assert_eq!(
        woken(&mut called, 2250.0),
        (
            vec![pose("wave", 0.25, "back"), play("waving")],
            Some(2450.0),
            Some(Attitude::Call)
        )
    );
    let mut told = landing();
    told.bubble(&life::cue(1, CueKind::Done, CueMood::Happy), T0 + 2050.0);
    assert_eq!(
        seen(&mut told),
        (vec![sound("mrrp")], Some(2250.0), Some(Attitude::Landed))
    );
    told.bubble_gone(1, T0 + 2150.0);
    assert_eq!(
        seen(&mut told),
        (vec![], Some(2250.0), Some(Attitude::Landed))
    );
    assert_eq!(woken(&mut told, 2250.0), seated(None));
}

#[test]
fn a_shout_while_carried_waits_for_the_end_of_the_landing() {
    let mut director = carried(&working());
    director.bubble(
        &life::cue(1, CueKind::Permission, CueMood::Shouting),
        T0 + 1500.0,
    );
    assert_eq!(
        seen(&mut director),
        (vec![sound("meowDouble")], None, Some(Attitude::Held))
    );
    director.carry(false, T0 + 2000.0);
    assert_eq!(seen(&mut director), landed(2250.0));
    assert_eq!(
        woken(&mut director, 2250.0),
        (
            vec![pose("scream", 0.25, "back"), play("shake")],
            Some(4850.0),
            Some(Attitude::Scream)
        )
    );
}

#[test]
fn petted_while_landing_it_purrs_once_on_its_feet() {
    let mut director = landing();
    director.gesture(Gesture::Pet, T0 + 2100.0);
    assert_eq!(
        seen(&mut director),
        (vec![], Some(2250.0), Some(Attitude::Landed))
    );
    assert_eq!(
        woken(&mut director, 2250.0),
        (
            vec![sound("purr"), pose("happy", 0.25, "back"), play("purr")],
            Some(3600.0),
            Some(Attitude::Purr)
        )
    );
    assert_eq!(
        woken(&mut director, 3600.0),
        (
            vec![stop("purr"), hush(), pose("sit", 0.25, "back")],
            None,
            Some(Attitude::Watch)
        )
    );
}

#[test]
fn hovered_while_carried_or_landing_it_does_not_react() {
    let mut director = carried(&working());
    director.gesture(Gesture::Hover, T0 + 1500.0);
    assert_eq!(seen(&mut director), (vec![], None, Some(Attitude::Held)));
    director.carry(false, T0 + 2000.0);
    assert_eq!(seen(&mut director), landed(2250.0));
    director.gesture(Gesture::Hover, T0 + 2100.0);
    assert_eq!(
        seen(&mut director),
        (vec![], Some(2250.0), Some(Attitude::Landed))
    );
    assert_eq!(woken(&mut director, 2250.0), seated(None));
    director.gesture(Gesture::Hover, T0 + 3000.0);
    assert_eq!(drain(&mut director), [play("headTilt")]);
}

#[test]
fn dropped_at_an_unreadable_time_it_stays_down_until_carried_again() {
    let mut director = carried(&calm());
    let endless = |director: &mut Director| {
        let (commands, deadline, attitude) = seen(director);
        assert!(deadline.is_some_and(f64::is_nan), "{deadline:?}");
        assert_eq!(attitude, Some(Attitude::Landed));
        commands
    };
    director.carry(false, f64::NAN);
    assert_eq!(
        endless(&mut director),
        [stop("dangle"), pose("crouch", 0.1, "out")]
    );
    director.tick(T0 + 3000.0);
    assert_eq!(endless(&mut director), Vec::<serde_json::Value>::new());
    director.carry(true, T0 + 4000.0);
    assert_eq!(seen(&mut director), held(None));
    director.carry(false, T0 + 5000.0);
    assert_eq!(seen(&mut director), landed(5250.0));
    assert_eq!(woken(&mut director, 5250.0), seated(Some(25_000.0)));
}

#[test]
fn carried_during_a_run_it_ends_the_game_first() {
    let mut director = laser::started(laser::base());
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.carry(true, T0 + 2250.0);
    assert_eq!(
        seen(&mut director),
        (
            vec![
                json!({"type": "played", "catches": 0, "x": 925}),
                json!({"type": "face", "right": false}),
                stop("run"),
                pose("held", 0.15, "out"),
                play("dangle"),
            ],
            None,
            Some(Attitude::Held)
        )
    );
    director.carry(false, T0 + 3000.0);
    assert_eq!(seen(&mut director), landed(3250.0));
    assert_eq!(woken(&mut director, 3250.0), seated(None));
}
