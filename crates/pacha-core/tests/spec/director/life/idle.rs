use super::{DOZE, base, cue, new_director};
use crate::director::{
    NOTHING, T0, advance, calm, count, drain, moves, plays, poses, stops, truthy, working,
};
use pacha_core::director::{CueKind, CueMood, Director, DirectorSettings, Gesture, Life, Scene};
use serde_json::{Value, json};

#[test]
fn when_sick_it_sways_sadly_from_time_to_time_and_does_nothing_else() {
    let mut director = new_director(base(), 7);
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0,
    );
    let commands = advance(&mut director, T0 + 120_000.0);
    assert_eq!(poses(&commands), ["sad"]);
    let mut unique: Vec<&str> = Vec::new();
    for play in plays(&commands) {
        if !unique.contains(&play) {
            unique.push(play);
        }
    }
    assert_eq!(unique, ["sway"]);
    let sways = count(&plays(&commands), "sway");
    assert!((5..=14).contains(&sways), "sways in two minutes: {sways}");
    assert_eq!(
        stops(&commands),
        NOTHING,
        "a sway ends on its own, nothing loops"
    );
    assert!(
        !truthy(&moves()["animations"]["sway"]["loop"]),
        "played from time to time, \"sway\" must not be a loop"
    );
    director.view(&working(), T0 + 121_000.0);
    assert_eq!(
        count(&plays(&advance(&mut director, T0 + 240_000.0)), "sway"),
        0,
        "once healed, it no longer sways"
    );
}

#[test]
fn sick_with_life_frozen_the_sad_pose_without_a_single_move() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0,
    );
    let commands = advance(&mut director, T0 + 120_000.0);
    assert_eq!(poses(&commands), ["sad"]);
    assert_eq!(plays(&commands), NOTHING);
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn awake_and_idle_it_blinks_and_swishes_its_tail() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    let commands = advance(&mut director, T0 + 60000.0);
    assert_eq!(poses(&commands), ["sit"]);
    assert!(
        count(&plays(&commands), "blink") >= 6,
        "blinks: {}",
        count(&plays(&commands), "blink")
    );
    assert!(
        count(&plays(&commands), "tailSwish") >= 2,
        "{:?}",
        plays(&commands)
    );
    assert_eq!(count(&plays(&commands), "snooze"), 0);
}

#[test]
fn asleep_it_breathes_and_does_not_blink() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    let commands = advance(&mut director, T0 + 60000.0);
    assert!(
        count(&plays(&commands), "snooze") >= 4,
        "{:?}",
        plays(&commands)
    );
    assert_eq!(count(&plays(&commands), "blink"), 0);
}

#[test]
fn life_frozen_when_idle_nothing_moves_and_nothing_is_scheduled() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.drain();
    assert_eq!(director.next_deadline(), None);
    assert_eq!(advance(&mut director, T0 + 600_000.0), Vec::<Value>::new());
    director.bubble(
        &cue(1, CueKind::Permission, CueMood::Waiting),
        T0 + 600_001.0,
    );
    assert!(
        plays(&drain(&mut director)).contains(&"waving"),
        "the useful signals remain"
    );
}

#[test]
fn life_calm_the_same_moves_much_less_often() {
    let mut lively = new_director(
        DirectorSettings {
            life: Life::Lively,
            ..base()
        },
        7,
    );
    let mut quiet = new_director(
        DirectorSettings {
            life: Life::Calm,
            ..base()
        },
        7,
    );
    lively.view(&working(), T0);
    quiet.view(&working(), T0);
    let many = count(&plays(&advance(&mut lively, T0 + 600_000.0)), "blink");
    let few = count(&plays(&advance(&mut quiet, T0 + 600_000.0)), "blink");
    assert!(few > 5 && few * 2 <= many, "{few} versus {many}");
}

#[test]
fn an_unknown_life_setting_means_lively() {
    let mut director = new_director(
        DirectorSettings::read(
            json!({"life": "turbo", "dozeMs": 20000})
                .as_object()
                .unwrap(),
        ),
        7,
    );
    director.view(&working(), T0);
    assert!(count(&plays(&advance(&mut director, T0 + 60000.0)), "blink") >= 6);
}

#[test]
fn configure_changes_the_life_setting_live() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    advance(&mut director, T0 + 10000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0 + 10000.0,
    );
    assert_eq!(plays(&advance(&mut director, T0 + 300_000.0)), NOTHING);
    director.configure(
        &DirectorSettings {
            life: Life::Lively,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0 + 300_000.0,
    );
    assert!(plays(&advance(&mut director, T0 + 330_000.0)).contains(&"blink"));
}

#[test]
fn safe_mode_immediate_poses_no_moves_no_needless_wakeups() {
    let mut director = Director::new(base(), 7, true);
    director.view(&calm(), T0);
    director.view(&working(), T0 + 1000.0);
    let mut commands = advance(&mut director, T0 + 60000.0);
    assert_eq!(
        director.next_deadline(),
        None,
        "awake and idle, nothing is scheduled"
    );
    director.bubble(&cue(1, CueKind::Permission, CueMood::Waiting), T0 + 60000.0);
    commands.extend(advance(&mut director, T0 + 90000.0));
    director.bubble(&cue(2, CueKind::Done, CueMood::Happy), T0 + 90000.0);
    commands.extend(advance(&mut director, T0 + 95000.0));
    director.bubble_gone(2, T0 + 95000.0);
    director.gesture(Gesture::Pet, T0 + 96000.0);
    commands.extend(advance(&mut director, T0 + 98000.0));
    director.gesture(Gesture::Hover, T0 + 99000.0);
    director.view(
        &Scene {
            sick: true,
            ..calm()
        },
        T0 + 100_000.0,
    );
    commands.extend(advance(&mut director, T0 + 200_000.0));
    assert_eq!(
        commands
            .iter()
            .filter(|command| command["type"] != "pose")
            .collect::<Vec<_>>(),
        Vec::<&Value>::new()
    );
    assert_eq!(
        poses(&commands),
        ["loaf", "sit", "wave", "happy", "sit", "happy", "sit", "sad"]
    );
    assert!(
        commands.iter().all(|command| command["seconds"] == 0),
        "without transitions"
    );
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_shorter() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 5000.0,
            ..DirectorSettings::default()
        },
        T0 + 2000.0,
    );
    assert_eq!(director.next_deadline(), Some(T0 + 6000.0));
    assert_eq!(poses(&advance(&mut director, T0 + 5999.0)), ["sit"]);
    assert_eq!(poses(&advance(&mut director, T0 + 6000.0)), ["loaf"]);
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_already_over_it_lies_down() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.drain();
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 500.0,
            ..DirectorSettings::default()
        },
        T0 + 4000.0,
    );
    assert_eq!(poses(&drain(&mut director)), ["loaf"]);
}

#[test]
fn configure_updates_the_wait_before_lying_down_again_longer() {
    let mut director = new_director(
        DirectorSettings {
            life: Life::Frozen,
            ..base()
        },
        7,
    );
    director.view(&working(), T0);
    director.view(&calm(), T0 + 1000.0);
    director.configure(
        &DirectorSettings {
            life: Life::Frozen,
            doze_ms: 60000.0,
            ..DirectorSettings::default()
        },
        T0 + 2000.0,
    );
    assert_eq!(poses(&advance(&mut director, T0 + 60999.0)), ["sit"]);
    assert_eq!(poses(&advance(&mut director, T0 + 61000.0)), ["loaf"]);
}

#[test]
fn configure_before_the_first_state_decides_nothing() {
    let mut director = new_director(base(), 7);
    director.configure(
        &DirectorSettings {
            life: Life::Calm,
            doze_ms: DOZE,
            ..DirectorSettings::default()
        },
        T0,
    );
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), None);
}

#[test]
fn after_a_long_absence_late_moves_do_not_all_start_at_once() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    director.tick(T0 + 3_600_000.0);
    assert_eq!(plays(&drain(&mut director)), NOTHING);
    assert!(
        director
            .next_deadline()
            .is_some_and(|next| next > T0 + 3_600_000.0)
    );
    let commands = advance(&mut director, T0 + 3_660_000.0);
    let resumed = plays(&commands);
    assert!(count(&resumed, "blink") >= 6, "life then goes on as usual");
    assert!(
        count(&resumed, "tailSwish") <= 8 && count(&resumed, "headTilt") <= 2,
        "{resumed:?}"
    );
}

#[test]
fn a_barely_late_wakeup_still_plays_its_move() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    let next = director.next_deadline().unwrap();
    director.tick(next + 250.0);
    assert_eq!(plays(&drain(&mut director)).len(), 1);
}
