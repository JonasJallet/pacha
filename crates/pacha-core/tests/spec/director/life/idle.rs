use super::{DOZE, base, cue, new_director};
use crate::director::{
    NOTHING, T0, advance, animation, calm, count, drain, plays, poses, scene, stops, working,
    yarn_game::timed,
};
use pacha_core::director::{CueKind, CueMood, Director, DirectorSettings, Gesture, Life, Scene};
use pacha_core::engine::{Mood, SessionState};
use serde_json::{Value, json};
use std::collections::BTreeSet;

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
    let played = plays(&commands);
    assert!(played.iter().all(|play| *play == "sick"), "{played:?}");
    assert!(
        (8..=16).contains(&played.len()),
        "spells in two minutes: {}",
        played.len()
    );
    assert_eq!(
        stops(&commands),
        NOTHING,
        "a spell ends on its own, nothing loops"
    );
    director.view(&working(), T0 + 121_000.0);
    assert_eq!(
        count(&plays(&advance(&mut director, T0 + 240_000.0)), "sick"),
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

fn moves(commands: &[(f64, Value)]) -> Vec<(f64, String, f64)> {
    commands
        .iter()
        .filter_map(|(at, command)| match command["type"].as_str()? {
            "play" => {
                let name = command["name"].as_str()?;
                Some((*at, name.to_owned(), animation(name)?.lasts()))
            }
            "stroll" => {
                let gait = command["gait"].as_str()?;
                Some((*at, gait.to_owned(), 0.0))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn while_a_session_works_it_is_never_still_for_long() {
    for seed in 1..=12 {
        let mut director = new_director(base(), seed);
        director.view(&working(), T0);
        director.drain();
        let seen = moves(&timed(&mut director, T0, T0 + 600_000.0));
        let mut free = T0;
        let mut last = "";
        for (at, name, lasts) in &seen {
            let still = at - free;
            let stroll = ["walk", "trot", "stalk"].contains(&last);
            let most = if stroll { 14_000.0 } else { 5200.0 };
            assert!(still <= most, "{still} ms after {last} (seed {seed})");
            assert_ne!(name, last, "twice in a row (seed {seed})");
            free = at + lasts;
            last = name;
        }
        let kinds: BTreeSet<&str> = seen.iter().map(|(_, name, _)| name.as_str()).collect();
        assert!(kinds.len() >= 14, "{kinds:?} (seed {seed})");
        assert!(kinds.contains("walk"), "it goes for a walk (seed {seed})");
    }
}

#[test]
fn the_more_sessions_work_the_livelier_it_is() {
    let lively = |sessions: usize| {
        let mut director = new_director(base(), 7);
        let busy = vec![SessionState::Busy; sessions];
        director.view(&scene(&busy, false, Mood::Calm), T0);
        director.drain();
        moves(&timed(&mut director, T0, T0 + 1_200_000.0)).len()
    };
    let (one, four) = (lively(1), lively(4));
    assert!(four * 10 > one * 11, "{four} versus {one}");
}

#[test]
fn asleep_it_changes_place_dreams_and_never_goes_away() {
    let mut director = new_director(base(), 7);
    director.view(&calm(), T0);
    let commands = advance(&mut director, T0 + 1_800_000.0);
    let places: BTreeSet<&str> = poses(&commands).into_iter().collect();
    assert_eq!(
        places,
        BTreeSet::from(["belly", "curl", "doze", "loaf", "side"])
    );
    let gestures: BTreeSet<&str> = plays(&commands).into_iter().collect();
    assert_eq!(
        gestures,
        BTreeSet::from(["dream", "shift", "sideBat", "sideStretch"])
    );
    assert!(!commands.iter().any(|command| command["type"] == "stroll"));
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
        plays(&drain(&mut director)).contains(&"knock"),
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
    let many = plays(&advance(&mut lively, T0 + 600_000.0)).len();
    let still = advance(&mut quiet, T0 + 600_000.0);
    let few = plays(&still).len();
    assert!(few > 5 && few * 2 <= many, "{few} versus {many}");
    assert!(
        !still.iter().any(|command| command["type"] == "stroll"),
        "calm, it stays in its place"
    );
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
    assert!(plays(&advance(&mut director, T0 + 60000.0)).len() >= 6);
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
    assert!(plays(&advance(&mut director, T0 + 330_000.0)).len() >= 3);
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
        commands.iter().all(|command| command["now"].is_boolean()),
        "{}",
        json!(commands)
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
    let resumed = plays(&commands).len();
    assert!((5..=15).contains(&resumed), "{resumed} moves in a minute");
}

#[test]
fn a_barely_late_wakeup_still_plays_its_move() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    let next = director.next_deadline().unwrap();
    director.tick(next + 250.0);
    assert_eq!(moves(&[(next, drain(&mut director)[0].clone())]).len(), 1);
}
