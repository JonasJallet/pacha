#![expect(clippy::cast_possible_truncation, reason = "pixel geometry in f32")]

use std::sync::Arc;

use pacha_puppet::anim::{FADE_OUT, Player};
use pacha_puppet::builtin;
use pacha_puppet::paint::locate;
use pacha_puppet::skin::{Ease, Model, Values};

use crate::common::model;

#[test]
fn a_player_without_its_rest_pose_rests_each_part() {
    let mut model = Model::parse(builtin::RIG, builtin::MOVES).expect("the shipped cat parses");
    model.rest_pose = "nowhere".to_string();
    let expected: Vec<Values> = model.parts.iter().map(|part| part.rest).collect();
    let player = Player::new(Arc::new(model));
    assert_eq!(player.values(0.0), expected);
}

#[test]
fn a_pose_glides_into_the_next() {
    let model = model();
    let head = model.part("head").unwrap();
    let mut player = Player::new(model.clone());
    assert_eq!(player.values(0.0)[head], Values::REST);
    assert!(player.set_pose("wave", 1.0, 0.2, Ease::Lin));
    assert!(player.moving(1.1));
    let middle = player.values(1.1)[head];
    assert!((middle.r - 3.0).abs() < 1e-4, "halfway: {middle:?}");
    assert_eq!(player.values(1.2)[head].r, 6.0);
    assert!(!player.moving(1.2));
    assert!(!player.set_pose("unknown-pose", 2.0, 0.2, Ease::Lin));
    assert_eq!(player.pose(), "wave");
}

#[test]
fn a_fading_part_leaves_early_and_an_appearing_one_arrives_late() {
    let model = model();
    let (eyes, lids) = (model.part("eyes").unwrap(), model.part("lids").unwrap());
    let mut player = Player::new(model.clone());
    player.set_pose("loaf", 0.0, 0.9, Ease::Lin);
    let early = player.values(0.3);
    assert!(
        early[eyes].o < 0.01,
        "the eyes are already closed: {}",
        early[eyes].o
    );
    assert!(
        early[lids].o < 0.01,
        "the lids are not there yet: {}",
        early[lids].o
    );
    let late = player.values(0.75);
    assert!(late[lids].o > 0.4 && late[lids].o < 0.6, "{}", late[lids].o);
}

#[test]
fn animations_add_to_the_pose_and_end() {
    let model = model();
    let cat = model.part("cat").unwrap();
    let mut player = Player::new(model.clone());
    assert!(player.play("hop", 2.0));
    assert!(!player.play("unknown-animation", 2.0));
    let up = player.values(2.0 + 0.56 * 0.5)[cat];
    assert!((up.y + 38.0).abs() < 0.01, "at the top of the hop: {up:?}");
    assert!(player.moving(2.3));
    player.prune(2.6);
    assert!(!player.moving(2.6));
    assert_eq!(player.values(2.6)[cat], Values::REST);
}

#[test]
fn a_loop_fades_in_and_out_smoothly() {
    let model = model();
    let leg = model.part("legFN").unwrap();
    let mut player = Player::new(model.clone());
    player.set_pose("stand", 0.0, 0.0, Ease::Lin);
    let still = player.values(1.0)[leg].r;
    player.play("walk", 1.0);
    player.play("walk", 1.2);
    assert!(player.is_playing("walk"));
    assert!((player.values(1.13)[leg].r - still - 22.0).abs() < 0.05);
    assert!((player.values(2.17)[leg].r - still - 22.0).abs() < 0.05);
    player.stop("walk", 2.17);
    assert!(!player.is_playing("walk"));
    let fading = player.values(2.17 + FADE_OUT / 2.0)[leg].r - still;
    assert!(
        fading.abs() < 12.0 && fading.abs() > 4.0,
        "stopping: {fading}"
    );
    assert!((player.values(2.17 + FADE_OUT)[leg].r - still).abs() < 1e-4);
    player.prune(2.17 + FADE_OUT);
    assert!(!player.moving(2.17 + FADE_OUT));
}

#[test]
fn the_player_computes_like_the_mockup() {
    let reference: serde_json::Value =
        serde_json::from_str(include_str!("../data/story.json")).expect("reference values");
    let model = model();
    let names: Vec<&str> = reference["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    let indices: Vec<usize> = names.iter().map(|name| model.part(name).unwrap()).collect();
    let commands = reference["commands"].as_array().unwrap();
    let mut player = Player::new(model.clone());
    let mut next = 0;
    let mut worst = 0f32;
    for sample in reference["samples"].as_array().unwrap() {
        let at = sample["at"].as_f64().unwrap();
        while next < commands.len() && commands[next]["at"].as_f64().unwrap() <= at {
            let command = &commands[next];
            let (when, name) = (
                command["at"].as_f64().unwrap(),
                command["name"].as_str().unwrap(),
            );
            match command["kind"].as_str().unwrap() {
                "pose" => {
                    let ease = Ease::parse(command["ease"].as_str().unwrap()).unwrap();
                    assert!(player.set_pose(
                        name,
                        when,
                        command["seconds"].as_f64().unwrap(),
                        ease
                    ));
                }
                "play" => assert!(player.play(name, when)),
                "stop" => player.stop(name, when),
                other => panic!("command {other}"),
            }
            next += 1;
        }
        let values = player.values(at);
        for (row, &index) in sample["values"].as_array().unwrap().iter().zip(&indices) {
            let expected: Vec<f32> = row
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            let got = values[index];
            for (key, (a, b)) in [got.r, got.x, got.y, got.sx, got.sy, got.o]
                .into_iter()
                .zip(expected)
                .enumerate()
            {
                worst = worst.max((a - b).abs());
                assert!(
                    (a - b).abs() < 3e-3,
                    "at {at} s, part {}, quantity {key}: {a} instead of {b}",
                    model.parts[index].id
                );
            }
        }
        player.prune(at);
    }
    assert_eq!(next, commands.len(), "all commands were played");
    println!("largest gap with the mockup: {worst}");
}

#[test]
fn each_paw_comes_back_to_its_contact_point_every_stroke() {
    let model = model();
    let mut player = Player::new(model.clone());
    assert!(player.set_pose("sitPlay", 0.0, 0.0, Ease::Lin));
    assert!(player.play("swatUp", 0.0));
    let tip = |part: &str, at: f64| {
        let index = model.part(part).unwrap();
        let (px, py) = model.parts[index].pivot;
        locate(&model, &player.values(at), index, (px, py + 84.0))
    };
    for (part, first) in [("legFN", 1.2), ("legFF", 1.5)] {
        let (a, b) = (tip(part, first), tip(part, first + 0.6));
        let gap = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        assert!(gap < 0.5, "{part}: {a:?} then {b:?}");
        assert!(a.0 < 140.0, "{part} strikes in front of the cat: {a:?}");
    }
    let (near, far) = (tip("legFN", 1.2), tip("legFF", 1.5));
    assert!(
        ((near.0 - far.0).powi(2) + (near.1 - far.1).powi(2)).sqrt() >= 3.0,
        "two distinct touches: {near:?} {far:?}"
    );
}

#[test]
fn sleeping_breath_is_drawn_at_a_reduced_rate() {
    use pacha_puppet::anim::DEFAULT_FPS;
    let model = model();
    let snooze = model.animation("snooze").expect("breathing");
    assert_eq!(model.animations()[snooze].fps, Some(6.0));
    let mut player = Player::new(model.clone());
    assert_eq!(player.wanted_fps(0.0), None, "at rest, nothing to redraw");
    player.set_pose("loaf", 0.0, 0.5, Ease::InOut);
    assert_eq!(
        player.wanted_fps(0.2),
        Some(DEFAULT_FPS),
        "during a pose change, full rate"
    );
    player.play("snooze", 1.0);
    assert_eq!(
        player.wanted_fps(1.5),
        Some(6.0),
        "breathing alone: reduced rate"
    );
    assert!(player.play("earTwitch", 1.6));
    assert_eq!(
        player.wanted_fps(1.7),
        Some(DEFAULT_FPS),
        "a moving ear: full rate"
    );
}

#[test]
fn while_it_juggles_both_eyes_stay_in_place_on_the_face() {
    let model = model();
    let mut player = Player::new(model.clone());
    assert!(player.set_pose("sitPlay", 0.0, 0.0, Ease::Lin));
    assert!(player.play("swatUp", 0.0));
    let (eyes, mouth) = (model.part("eyes").unwrap(), model.part("mouth").unwrap());
    let ((ex, ey), mouth_pivot) = (model.parts[eyes].pivot, model.parts[mouth].pivot);
    for (side, dx) in [("left", -33.0), ("right", 33.0)] {
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for step in 0..120 {
            let values = player.values(1.0 + f64::from(step) * 0.005);
            let eye = locate(&model, &values, eyes, (ex + dx, ey));
            let face = locate(&model, &values, mouth, mouth_pivot);
            low = low.min(eye.1 - face.1);
            high = high.max(eye.1 - face.1);
        }
        assert!(
            high - low <= 0.5,
            "the {side} eye moves {} units up and down on the face",
            high - low
        );
    }
}
