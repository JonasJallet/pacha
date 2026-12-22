use super::{DOZE, Watch, base, cue, new_director};
use crate::director::{
    Lcg, T0, advance, calm, drain, failed, finished, moves, scene, truthy, waiting, working,
};
use pacha_core::director::{CueKind, CueMood, Director, DirectorSettings, Gesture, Life, Scene};
use pacha_core::engine::{Mood, SessionState};
use serde_json::Value;

const LIVES: [Life; 3] = [Life::Lively, Life::Calm, Life::Frozen];

const MOODS: [CueMood; 11] = [
    CueMood::Waiting,
    CueMood::Insisting,
    CueMood::Shouting,
    CueMood::Error,
    CueMood::Happy,
    CueMood::Party,
    CueMood::Other,
    CueMood::Other,
    CueMood::Other,
    CueMood::Sick,
    CueMood::Other,
];

#[test]
fn an_animation_that_does_not_loop_starts_from_rest_and_returns_to_it() {
    let moves = moves();
    for (name, animation) in moves["animations"].as_object().unwrap() {
        if truthy(&animation["loop"]) {
            continue;
        }
        for (part, tracks) in animation["tracks"].as_object().unwrap() {
            for (key, track) in tracks.as_object().unwrap() {
                let Some(wave) = track.get("wave").and_then(Value::as_array) else {
                    continue;
                };
                let phase = wave.get(1).map_or(Some(0.0), Value::as_f64);
                let cycles = wave.get(2).map_or(Some(1.0), Value::as_f64);
                assert_eq!(
                    phase,
                    Some(0.0),
                    "{name}: wave out of phase on {part}.{key}"
                );
                assert!(
                    cycles.is_some_and(|cycles| cycles.fract() == 0.0),
                    "{name}: {cycles:?} cycles on {part}.{key}"
                );
            }
        }
    }
}

#[test]
fn an_unknown_gesture_is_ignored() {
    let mut director = new_director(base(), 7);
    director.view(&working(), T0);
    director.drain();
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn the_same_seed_gives_the_same_life() {
    let run = |seed: u32| {
        let mut director = new_director(base(), seed);
        director.view(&working(), T0);
        Value::from(advance(&mut director, T0 + 120_000.0)).to_string()
    };
    assert_eq!(run(3), run(3));
    assert_ne!(run(3), run(4));
}

#[test]
fn whatever_happens_every_command_names_a_pose_or_an_animation_of_the_cat() {
    let moves = moves();
    let states = [
        calm(),
        working(),
        waiting(),
        finished(),
        failed(),
        Scene {
            sick: true,
            ..calm()
        },
        scene(
            &[
                SessionState::Busy,
                SessionState::Done,
                SessionState::Question,
            ],
            false,
            Mood::Calm,
        ),
    ];
    for seed in 1..=40_u32 {
        let mut roll = Lcg(u32::try_from(u64::from(seed) * 2_654_435_761 % 4_294_967_296).unwrap());
        let safe = seed % 5 == 0;
        let mut director = Director::new(
            DirectorSettings {
                life: *roll.pick(&LIVES),
                doze_ms: DOZE,
                ..DirectorSettings::default()
            },
            seed,
            safe,
        );
        let mut at = T0;
        let mut bubble_id: u64 = 0;
        let mut watch = Watch {
            moves: &moves,
            seed,
            safe,
            last_pose: None,
            looping: Vec::new(),
            purring: false,
        };
        for _ in 0..150 {
            let spread = roll.next();
            let range = if roll.next() < 0.2 { 120_000.0 } else { 4000.0 };
            at += (spread * range).floor() + 1.0;
            let mut commands = advance(&mut director, at);
            let choice = roll.next();
            if choice < 0.35 {
                director.view(roll.pick(&states), at);
            } else if choice < 0.55 {
                bubble_id += 1;
                director.bubble(&cue(bubble_id, CueKind::Other, *roll.pick(&MOODS)), at);
            } else if choice < 0.7 {
                let id = if roll.next() < 0.8 {
                    bubble_id
                } else {
                    bubble_id.saturating_sub(1)
                };
                director.bubble_gone(id, at);
            } else if choice < 0.9 {
                match *roll.pick(&["pet", "hover", "leave", "other"]) {
                    "pet" => director.gesture(Gesture::Pet, at),
                    "hover" => director.gesture(Gesture::Hover, at),
                    _ => {}
                }
            } else {
                director.configure(
                    &DirectorSettings {
                        life: *roll.pick(&LIVES),
                        doze_ms: DOZE,
                        ..DirectorSettings::default()
                    },
                    at,
                );
            }
            commands.extend(drain(&mut director));
            assert!(
                commands.len() < 400,
                "too many commands at once: {} (seed {seed})",
                commands.len()
            );
            for command in &commands {
                watch.see(command);
            }
            let next = director.next_deadline();
            assert!(
                next.is_none_or(|next| next > at),
                "deadline in the past (seed {seed})"
            );
        }
    }
}
