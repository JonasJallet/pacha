#![expect(clippy::panic, reason = "a failed step fails the test")]

use pacha_puppet::skin::{Layer, Model};

use crate::common::model;

fn place(model: &Model, layer: Layer, id: &str) -> usize {
    let part = model.part(id).unwrap_or_else(|| panic!("part {id}"));
    model
        .draw
        .iter()
        .position(|&(l, p)| l == layer && p == part)
        .unwrap_or_else(|| panic!("{id} is not drawn as {layer:?}"))
}

#[test]
fn the_shipped_cat_has_its_parts_poses_and_animations() {
    let model = model();
    assert_eq!(model.parts.len(), 19);
    assert_eq!(model.rest_pose, "sit");
    for pose in [
        "sit", "stand", "loaf", "wave", "sad", "happy", "scream", "crouch", "sitPlay", "belly",
    ] {
        assert!(model.pose(pose).is_some(), "pose {pose}");
    }
    for animation in [
        "blink", "walk", "hop", "snooze", "waving", "talk", "purr", "pounce", "swat", "swatUp",
        "nibble",
    ] {
        assert!(
            model.animation(animation).is_some(),
            "animation {animation}"
        );
    }
    assert!(
        model.pose("back").is_none(),
        "no more rolling onto its back"
    );
    assert!(model.animation("bat").is_none() && model.animation("kick").is_none());
    for (index, part) in model.parts.iter().enumerate() {
        if let Some(parent) = part.parent {
            assert!(parent < index, "{} before its parent", part.id);
        }
    }
    let lids = model.part("lids").unwrap();
    assert_eq!(model.pose("sit").unwrap()[lids].o, 0.0);
    assert_eq!(model.pose("loaf").unwrap()[lids].o, 1.0);
}

#[test]
fn contours_go_behind_everything_else() {
    let model = model();
    let first_color = model
        .draw
        .iter()
        .position(|&(layer, _)| layer != Layer::Contour)
        .unwrap();
    assert!(
        model.draw[first_color..]
            .iter()
            .all(|&(layer, _)| layer != Layer::Contour)
    );
    assert!(first_color >= 10);
}

#[test]
fn tail_inks_go_under_all_its_colors() {
    let model = model();
    let inks = ["tail1", "tail2", "tail3"].map(|id| place(&model, Layer::Ink, id));
    let arts = ["tail1", "tail2", "tail3"].map(|id| place(&model, Layer::Art, id));
    assert!(
        inks.iter().max() < arts.iter().min(),
        "inks {inks:?}, colors {arts:?}"
    );
    assert!(arts[0] < arts[1] && arts[1] < arts[2]);
}

#[test]
fn each_part_is_drawn_in_its_rank() {
    let model = model();
    let art = |id: &str| place(&model, Layer::Art, id);
    assert!(art("tail3") < art("body"), "the tail is behind the body");
    assert!(
        art("legFF") < art("body") && art("body") < art("legFN"),
        "one leg behind, one in front"
    );
    assert!(art("body") < art("head"));
    assert!(
        art("earL") < art("head") && art("earR") < art("head"),
        "the ears are behind the head"
    );
    assert!(art("head") < art("eyes") && art("head") < art("mouth"));
}

#[test]
fn a_faulty_file_is_refused_with_the_reason() {
    let rig = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":null,"pivot":[0,0]},{"id":"b","parent":"a","pivot":[1,1]}]}"#;
    let ok = r#"{"rest":"sit","poses":{"sit":{}},"animations":{}}"#;
    assert!(Model::parse(rig, ok).is_ok());

    let unknown_part = r#"{"rest":"sit","poses":{"sit":{"zzz":{"r":1}}}}"#;
    assert!(
        Model::parse(rig, unknown_part)
            .unwrap_err()
            .to_string()
            .contains("zzz")
    );

    let no_rest = r#"{"rest":"upright","poses":{"sit":{}}}"#;
    assert!(
        Model::parse(rig, no_rest)
            .unwrap_err()
            .to_string()
            .contains("upright")
    );

    let bad_ease = r#"{"rest":"sit","poses":{"sit":{}},"animations":{"x":{"ease":"bounce","tracks":{"a":{"r":[0,1]}}}}}"#;
    assert!(
        Model::parse(rig, bad_ease)
            .unwrap_err()
            .to_string()
            .contains("bounce")
    );

    let orphan =
        r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"ghost","pivot":[0,0]}]}"#;
    assert!(
        Model::parse(orphan, ok)
            .unwrap_err()
            .to_string()
            .contains("ghost")
    );

    let cycle = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"b","pivot":[0,0]},{"id":"b","parent":"a","pivot":[0,0]}]}"#;
    assert!(Model::parse(cycle, ok).is_err());

    let typo = r#"{"rest":"sit","poses":{"sit":{"a":{"rotation":3}}}}"#;
    assert!(
        Model::parse(rig, typo).is_err(),
        "an unknown key in a pose is a typo"
    );
}

#[test]
fn in_loaf_pose_the_front_legs_stay_under_the_chin() {
    let model = model();
    let loaf = model.pose("loaf").expect("loaf pose");
    let opacity = |id: &str| loaf[model.part(id).unwrap_or_else(|| panic!("part {id}"))].o;
    assert_eq!(
        (opacity("legFN"), opacity("legFF")),
        (1.0, 1.0),
        "front legs visible"
    );
    assert_eq!(
        (opacity("legHN"), opacity("legHF")),
        (0.0, 0.0),
        "hind legs hidden"
    );
}
