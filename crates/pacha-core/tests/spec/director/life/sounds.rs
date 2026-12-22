use super::{base, cue, new_director};
use crate::director::{
    NOTHING, T0, advance, calm, drain, failed, finished, named, waiting, working,
};
use pacha_core::director::{CueKind, CueMood, Director, Gesture, sound_for};
use serde_json::Value;

fn sounds(commands: &[Value]) -> Vec<&str> {
    named(commands, "sound")
}

fn hushes(commands: &[Value]) -> usize {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) == Some("hush"))
        .count()
}

#[test]
fn a_permission_makes_it_meow() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
}

#[test]
fn the_reminder_insists_then_shouts() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Question, CueMood::Insisting), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meowLong"]);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Shouting), T0 + 6000.0);
    assert_eq!(sounds(&drain(&mut director)), ["meowDouble"]);
}

#[test]
fn an_error_makes_a_sad_meow() {
    let mut director = new_director(base(), 7);
    director.view(&failed(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Failed, CueMood::Error), T0);
    assert_eq!(sounds(&drain(&mut director)), ["meowSad"]);
}

#[test]
fn an_end_of_turn_makes_a_mrrp() {
    for kind in [CueKind::Done, CueKind::DoneMany, CueKind::Test] {
        let mut director = new_director(base(), 7);
        director.view(&finished(), T0);
        director.drain();
        director.bubble(&cue(1, kind, CueMood::Happy), T0);
        assert_eq!(sounds(&drain(&mut director)), ["mrrp"], "{kind:?}");
    }
}

#[test]
fn the_other_bubbles_stay_silent() {
    for kind in [
        "cleared",
        "welcomeBack",
        "quotaBack",
        "playEnd",
        "pet",
        "quota5h",
        "context",
    ] {
        let mut director = new_director(base(), 7);
        director.view(&working(), T0);
        director.drain();
        director.bubble(&cue(1, CueKind::Other, CueMood::Happy), T0);
        assert_eq!(sounds(&drain(&mut director)), NOTHING, "{kind}");
        assert_eq!(sound_for(CueKind::Other, CueMood::Happy), None, "{kind}");
    }
}

#[test]
fn two_meows_within_5_s_make_only_one() {
    let mut director = new_director(base(), 7);
    director.view(&waiting(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Waiting), T0 + 4000.0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
    director.bubble(&cue(3, CueKind::Permission, CueMood::Waiting), T0 + 9100.0);
    assert_eq!(sounds(&drain(&mut director)), ["meow"]);
}

#[test]
fn in_safe_mode_no_sound() {
    let mut director = Director::new(base(), 7, true);
    director.view(&waiting(), T0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0);
    director.gesture(Gesture::Pet, T0 + 100.0);
    let commands = advance(&mut director, T0 + 5000.0);
    assert_eq!(sounds(&commands), NOTHING);
    assert_eq!(hushes(&commands), 0);
}

#[test]
fn petting_purrs_then_goes_quiet() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.gesture(Gesture::Pet, T0 + 1400.0);
    director.gesture(Gesture::Pet, T0 + 1800.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr"]);
    let end = advance(&mut director, T0 + 5000.0);
    assert_eq!(sounds(&end), NOTHING);
    assert_eq!(hushes(&end), 1);
}

#[test]
fn asleep_and_petted_a_single_purr_and_it_goes_quiet_when_the_hand_leaves() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr"]);
    assert_eq!(hushes(&advance(&mut director, T0 + 5000.0)), 1);
}

#[test]
fn a_bubble_during_petting_meows_without_restarting_the_purr() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1000.0);
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 1200.0);
    assert_eq!(sounds(&drain(&mut director)), ["purr", "meow"]);
}

#[test]
fn a_mrrp_does_not_prevent_the_meow_of_a_session_waiting_right_after() {
    let mut director = new_director(base(), 7);
    director.view(&finished(), T0);
    director.drain();
    director.bubble(&cue(1, CueKind::Done, CueMood::Happy), T0);
    director.bubble(&cue(2, CueKind::Permission, CueMood::Waiting), T0 + 2000.0);
    assert_eq!(sounds(&drain(&mut director)), ["mrrp", "meow"]);
    director.bubble(&cue(3, CueKind::DoneMany, CueMood::Happy), T0 + 3000.0);
    assert_eq!(
        sounds(&drain(&mut director)),
        NOTHING,
        "two \"mrrp\" within 5 s make only one"
    );
}
