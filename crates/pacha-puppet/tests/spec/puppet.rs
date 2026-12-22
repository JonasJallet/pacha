#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a failed step fails the test"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry in f32"
)]

use std::sync::Arc;

use pacha_puppet::anim::{FADE_OUT, Player};
use pacha_puppet::builtin;
use pacha_puppet::paint::{Painter, Quad, View, assemble, draw_quads, locate};
use pacha_puppet::skin::{Curve, Ease, Layer, Model, Values};
use resvg::tiny_skia::{Pixmap, Transform};

fn model() -> Arc<Model> {
    Arc::new(Model::parse(builtin::RIG, builtin::MOVES).expect("the shipped cat parses"))
}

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
    assert!(Model::parse(rig, unknown_part).unwrap_err().contains("zzz"));

    let no_rest = r#"{"rest":"upright","poses":{"sit":{}}}"#;
    assert!(Model::parse(rig, no_rest).unwrap_err().contains("upright"));

    let bad_ease = r#"{"rest":"sit","poses":{"sit":{}},"animations":{"x":{"ease":"bounce","tracks":{"a":{"r":[0,1]}}}}}"#;
    assert!(Model::parse(rig, bad_ease).unwrap_err().contains("bounce"));

    let orphan =
        r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"ghost","pivot":[0,0]}]}"#;
    assert!(Model::parse(orphan, ok).unwrap_err().contains("ghost"));

    let cycle = r#"{"canvas":[10,10],"ground":9,"parts":[{"id":"a","parent":"b","pivot":[0,0]},{"id":"b","parent":"a","pivot":[0,0]}]}"#;
    assert!(Model::parse(cycle, ok).is_err());

    let typo = r#"{"rest":"sit","poses":{"sit":{"a":{"rotation":3}}}}"#;
    assert!(
        Model::parse(rig, typo).is_err(),
        "an unknown key in a pose is a typo"
    );
}

#[test]
fn a_player_without_its_rest_pose_rests_each_part() {
    let mut model = Model::parse(builtin::RIG, builtin::MOVES).expect("the shipped cat parses");
    model.rest_pose = "nowhere".to_string();
    let expected: Vec<Values> = model.parts.iter().map(|part| part.rest).collect();
    let player = Player::new(Arc::new(model));
    assert_eq!(player.values(0.0), expected);
}

#[test]
fn what_is_missing_is_left_out() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("the drawing is prepared");
    let sprites = painter.sprites(&model, 0.25);
    let view = View::framed(0.25, 0.0, 0.0, false);
    let loaf = model.pose("loaf").expect("pose");
    let head = model.part("head").expect("head");
    let short = &loaf[..head];
    let mut hidden = loaf.to_vec();
    let mut still = loaf.to_vec();
    for index in head..loaf.len() {
        hidden[index].o = 0.0;
        still[index] = Values::REST;
    }
    let image_of = |values: &[Values]| {
        let mut pixmap = Pixmap::new(200, 200).expect("image");
        painter.paint(&model, values, &view, &mut pixmap);
        pixmap.data().to_vec()
    };
    assert_eq!(image_of(short), image_of(&hidden), "short values, painted");

    let shown = |values: &[Values]| -> Vec<usize> {
        assemble(&model, values, &view, &sprites)
            .iter()
            .map(|quad| quad.sprite)
            .collect()
    };
    assert_ne!(shown(short), [] as [usize; 0]);
    assert_eq!(shown(short), shown(&hidden), "short values, assembled");

    let point = (268.0, 92.0);
    assert_eq!(
        locate(&model, short, head, point),
        locate(&model, &still, head, point),
        "short values, located"
    );
    assert_eq!(
        locate(&model, loaf, model.parts.len(), point),
        point,
        "a part out of range"
    );

    let lost = Quad {
        sprite: sprites.items.len(),
        transform: Transform::from_translate(7.0, 9.0),
        alpha: 1.0,
    };
    assert_eq!(
        lost.corners(&sprites),
        [(7.0, 9.0); 4],
        "the corners of a sprite out of range"
    );
    let quads = assemble(&model, loaf, &view, &sprites);
    let drawn = |quads: &[Quad]| {
        let mut pixmap = Pixmap::new(200, 200).expect("image");
        draw_quads(quads, &sprites, &mut pixmap);
        pixmap.data().to_vec()
    };
    let mixed: Vec<Quad> = std::iter::once(lost).chain(quads.iter().copied()).collect();
    assert_eq!(drawn(&mixed), drawn(&quads), "a sprite out of range, drawn");

    for times in [Vec::new(), vec![0.0, 1.0]] {
        let empty = Curve::Keys {
            values: Vec::new(),
            times,
            ease: Ease::Lin,
        };
        assert_eq!(empty.sample(0.5), 0.0, "a curve without keys");
    }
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

fn render(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(
        &model,
        model.pose(pose).unwrap(),
        &View {
            scale: 0.5,
            dx: 0.0,
            dy: 0.0,
            flip,
            turn: 0.0,
        },
        &mut pixmap,
    );
    pixmap
}

fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let color = pixmap.pixel(x, y).unwrap();
    (color.red(), color.green(), color.blue(), color.alpha())
}

#[test]
fn the_sitting_cat_is_drawn_where_expected() {
    let image = render("sit", false);
    assert_eq!(pixel(&image, 2, 2).3, 0, "the corner is transparent");
    let fur = pixel(&image, 93, 54);
    assert!(
        fur.3 == 255 && fur.0 > 235 && fur.1 > 230,
        "light forehead: {fur:?}"
    );
    let eye = pixel(&image, 74, 70);
    assert!(eye.3 == 255 && eye.0 < 90, "dark eye: {eye:?}");
    let patch = pixel(&image, 133, 67);
    assert!(
        patch.0 > 80 && patch.0 < 140 && patch.0 > patch.2,
        "brown patch: {patch:?}"
    );
    let halo = pixel(&image, 93, 40);
    assert!(
        halo == (255, 255, 255, 255),
        "white contour above the head: {halo:?}"
    );
    let ground = pixel(&image, 100, 199);
    assert_eq!(ground.3, 0, "nothing below the ground: {ground:?}");
}

#[test]
fn the_head_outline_has_no_light_seam_under_the_dark_patch() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let lum =
        |p: (u8, u8, u8, u8)| 0.3 * f32::from(p.0) + 0.59 * f32::from(p.1) + 0.11 * f32::from(p.2);
    for scale in [0.42f32, 0.5, 0.84, 1.0, 1.6] {
        let side = (400.0 * scale).ceil() as u32;
        let mut pixmap = Pixmap::new(side, side).unwrap();
        painter.paint(
            &model,
            model.pose("sit").unwrap(),
            &View {
                scale,
                dx: 0.0,
                dy: 0.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        let at = |x: f32, y: f32| ((28.8 + 0.856 * x) * scale, (31.968 + 0.856 * y) * scale);
        let (px, py) = at(262.0, 120.0);
        let patch = lum(pixel(&pixmap, px as u32, py as u32));
        assert!(
            patch > 80.0 && patch < 110.0,
            "dark patch at scale {scale}: {patch}"
        );
        let reach = (5.0 * scale).ceil() as u32 + 4;
        for head_y in (90..=180).step_by(3) {
            let y = at(0.0, head_y as f32).1.round() as u32;
            let mut x = side - 1;
            while x > 0 && {
                let p = pixel(&pixmap, x, y);
                p.3 < 255 || lum(p) > 110.0
            } {
                x -= 1;
            }
            for step in 1..=reach {
                let p = pixel(&pixmap, x - step, y);
                assert!(
                    lum(p) <= patch + 10.0,
                    "scale {scale}, row {y}: pixel {} is lighter than the patch: {p:?} (patch {patch})",
                    x - step
                );
            }
        }
    }
}

#[test]
fn flipped_the_cat_is_its_mirror_image() {
    let (plain, flipped) = (render("sit", false), render("sit", true));
    for (x, y) in [(73, 69), (92, 55), (135, 64), (30, 120), (160, 170)] {
        let (a, b) = (pixel(&plain, x, y), pixel(&flipped, 199 - x, y));
        let near = |p: u8, q: u8| (i32::from(p) - i32::from(q)).abs() <= 40;
        assert!(
            near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3),
            "({x},{y}): {a:?} and {b:?}"
        );
    }
}

#[test]
fn the_same_state_gives_the_same_image() {
    assert_eq!(render("stand", false).data(), render("stand", false).data());
    assert_ne!(render("stand", false).data(), render("sit", false).data());
}

#[test]
fn a_half_faded_part_is_half_visible() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut values = model.pose("sit").unwrap().to_vec();
    let eyes = model.part("eyes").unwrap();
    values[eyes].o = 0.5;
    let mut pixmap = Pixmap::new(200, 200).unwrap();
    painter.paint(
        &model,
        &values,
        &View {
            scale: 0.5,
            dx: 0.0,
            dy: 0.0,
            flip: false,
            turn: 0.0,
        },
        &mut pixmap,
    );
    let eye = pixel(&pixmap, 74, 70);
    assert!(
        eye.0 > 110 && eye.0 < 180,
        "eye half blended into the fur: {eye:?}"
    );
}

#[test]
fn a_drawing_missing_a_part_is_refused() {
    let model = model();
    let broken = builtin::ART.replace(r#"<g id="head">"#, r#"<g id="skull">"#);
    let error = Painter::new(&broken, &model).err().expect("refusal");
    assert!(error.contains("head"), "{error}");
}

#[test]
fn rendering_a_frame_stays_cheap() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let mut player = Player::new(model.clone());
    player.set_pose("stand", 0.0, 0.0, Ease::Lin);
    player.play("walk", 0.0);
    let (scale, mut pixmap) = (0.425f32, Pixmap::new(190, 200).unwrap());
    let started = std::time::Instant::now();
    let frames = 60;
    for frame in 0..frames {
        pixmap.fill(resvg::tiny_skia::Color::TRANSPARENT);
        painter.paint(
            &model,
            &player.values(f64::from(frame) / 60.0),
            &View {
                scale,
                dx: 0.0,
                dy: 30.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
    }
    let each = started.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    println!("one walk frame: {each:.2} ms");
    assert!(each < 25.0, "rendering a frame takes {each:.1} ms");
}

#[test]
fn a_point_on_the_head_follows_the_head() {
    let model = model();
    let head = model.part("head").unwrap();
    let rest = model.pose("sit").unwrap();
    assert_eq!(
        locate(&model, rest, head, (268.0, 92.0)),
        (268.0, 92.0),
        "at rest, nothing moves"
    );
    let (x, y) = locate(&model, model.pose("loaf").unwrap(), head, (268.0, 92.0));
    assert!(y > 92.0 + 90.0 && (x - 268.0).abs() < 60.0, "({x}, {y})");
    let mut values = rest.to_vec();
    values[model.part("cat").unwrap()].y = -30.0;
    assert_eq!(locate(&model, &values, head, (268.0, 92.0)), (268.0, 62.0));
}

fn lowest_ink(pixmap: &Pixmap) -> u32 {
    (0..pixmap.height())
        .rev()
        .find(|&y| (0..pixmap.width()).any(|x| pixel(pixmap, x, y).3 > 0))
        .unwrap_or(0)
}

#[test]
fn the_play_poses_stay_inside_their_window() {
    let sitting = lowest_ink(&framed("sit", false));
    for pose in ["sitPlay", "belly"] {
        for flip in [false, true] {
            let image = framed(pose, flip);
            let (width, height) = (image.width(), image.height());
            assert!(
                lowest_ink(&image) <= sitting,
                "{pose} (flipped {flip}) goes below the sitting cat"
            );
            for y in 0..height {
                assert_eq!(
                    pixel(&image, 0, y).3,
                    0,
                    "{pose} flipped {flip}: cut at the left edge (row {y})"
                );
                assert_eq!(
                    pixel(&image, width - 1, y).3,
                    0,
                    "{pose} flipped {flip}: cut at the right edge (row {y})"
                );
            }
            for x in 0..width {
                assert_eq!(
                    pixel(&image, x, 0).3,
                    0,
                    "{pose} flipped {flip}: cut at the top (column {x})"
                );
            }
        }
    }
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

fn framed(pose: &str, flip: bool) -> Pixmap {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).expect("drawing");
    let mut pixmap = Pixmap::new(220, 200).unwrap();
    painter.paint(
        &model,
        model.pose(pose).unwrap(),
        &View::framed(0.5, 0.0, 40.0, flip),
        &mut pixmap,
    );
    pixmap
}

#[test]
fn flipped_in_its_window_the_cat_keeps_its_whole_tail() {
    for pose in ["stand", "sit", "loaf", "crouch", "sitPlay", "belly"] {
        let (normal, flipped) = (framed(pose, false), framed(pose, true));
        let (width, height) = (normal.width(), normal.height());
        for y in 0..height {
            assert_eq!(
                pixel(&flipped, 0, y).3,
                0,
                "{pose} flipped: cut at the left edge (row {y})"
            );
            assert_eq!(
                pixel(&normal, width - 1, y).3,
                0,
                "{pose}: cut at the right edge (row {y})"
            );
        }
        let mut different = 0;
        for y in 0..height {
            for x in 0..width {
                if pixel(&flipped, x, y)
                    .3
                    .abs_diff(pixel(&normal, width - 1 - x, y).3)
                    > 48
                {
                    different += 1;
                }
            }
        }
        assert!(
            different < 40,
            "{pose}: {different} pixels differ from the mirror image"
        );
    }
}

#[test]
fn the_view_tells_where_a_drawing_point_lands() {
    let model = model();
    let normal = View::framed(0.5, 0.0, 40.0, false);
    let flipped = View::framed(0.5, 0.0, 40.0, true);
    assert_eq!(normal.x(&model, 0.0), 0.0);
    assert_eq!(normal.x(&model, 200.0), 100.0, "the middle of the cat");
    assert_eq!(
        flipped.x(&model, 200.0),
        120.0,
        "flipped, its middle shifts by the margin"
    );
    assert_eq!(flipped.x(&model, 400.0), 20.0);
    assert_eq!(flipped.x(&model, 0.0), 220.0);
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

fn ink_box(pixmap: &Pixmap) -> (u32, u32) {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..pixmap.height() {
        for x in 0..pixmap.width() {
            if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 0) {
                (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
            }
        }
    }
    (right.saturating_sub(left), bottom.saturating_sub(top))
}

#[test]
fn a_cat_turned_a_quarter_is_taller_than_wide() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let stand = model.pose("stand").unwrap();
    let draw = |turn: f32| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(
            &model,
            stand,
            &View {
                scale: 1.0,
                dx: 250.0,
                dy: 250.0,
                flip: false,
                turn,
            },
            &mut pixmap,
        );
        ink_box(&pixmap)
    };
    let (width, height) = draw(0.0);
    assert!(width > height, "standing: {width} × {height}");
    let (width, height) = draw(-90.0);
    assert!(height > width, "turned: {width} × {height}");
    assert_eq!(View::framed(1.0, 0.0, 0.0, false).turn, 0.0);
}

#[test]
fn the_badge_is_next_to_the_cat() {
    use pacha_puppet::paint::BADGE_AT;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let head = model.part("head").unwrap();
    for pose in ["sit", "loaf", "wave", "happy", "sad", "scream", "curious"] {
        let values = model.pose(pose).unwrap();
        let mut pixmap = Pixmap::new(440, 480).unwrap();
        painter.paint(
            &model,
            values,
            &View {
                scale: 1.0,
                dx: 0.0,
                dy: 70.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        let (x, y) = locate(&model, values, head, BADGE_AT);
        assert!(
            (20.0..420.0).contains(&x) && (20.0..460.0).contains(&(y + 70.0)),
            "{pose}: badge out of frame ({x}, {y})"
        );
        let wanted = if pose == "sad" {
            BADGE_DISC
        } else {
            BADGE_CLEAR
        };
        let clear = nearest_ink(&pixmap, x, y + 70.0, 60.0);
        assert!(
            clear >= wanted,
            "{pose}: the badge is {clear:.1} from the cat (at least {wanted} wanted)"
        );
    }
}

const BADGE_DISC: f32 = 28.0;
const BADGE_CLEAR: f32 = 32.0;

fn nearest_ink(pixmap: &Pixmap, x: f32, y: f32, reach: f32) -> f32 {
    let mut nearest = reach;
    let (low_x, high_x) = (
        (x - reach).max(0.0) as u32,
        ((x + reach) as u32).min(pixmap.width() - 1),
    );
    let (low_y, high_y) = (
        (y - reach).max(0.0) as u32,
        ((y + reach) as u32).min(pixmap.height() - 1),
    );
    for py in low_y..=high_y {
        for px in low_x..=high_x {
            if pixmap.pixel(px, py).is_some_and(|pixel| pixel.alpha() > 24) {
                nearest = nearest.min(((px as f32 - x).powi(2) + (py as f32 - y).powi(2)).sqrt());
            }
        }
    }
    nearest
}

const HEAD_BEFORE: u32 = 216;

fn head_height(model: &Model) -> u32 {
    let head = model.part("head").unwrap();
    let descends = |mut index: usize| loop {
        if index == head {
            return true;
        }
        match model.parts[index].parent {
            Some(parent) => index = parent,
            None => return false,
        }
    };
    let mut values = model.pose("sit").unwrap().to_vec();
    for (index, value) in values.iter_mut().enumerate() {
        if !descends(index) && model.parts[index].parent.is_some() {
            value.o = 0.0;
        }
    }
    let painter = Painter::new(builtin::ART, model).unwrap();
    let mut pixmap = Pixmap::new(900, 900).unwrap();
    painter.paint(
        model,
        &values,
        &View {
            scale: 1.0,
            dx: 250.0,
            dy: 250.0,
            flip: false,
            turn: 0.0,
        },
        &mut pixmap,
    );
    ink_box(&pixmap).1
}

#[test]
fn the_head_is_drawn_at_93_percent_of_its_former_size() {
    let height = head_height(&model());
    assert!(height > 100, "the head is drawn: {height} px");
    let former = HEAD_BEFORE as f32;
    assert!(
        (former * 0.92..=former * 0.94).contains(&(height as f32)),
        "head {height} px high, {:.3} of the former {HEAD_BEFORE}",
        height as f32 / former
    );
}

#[test]
fn the_held_pose_is_taller_and_narrower_than_sitting() {
    let model = model();
    assert!(model.pose("held").is_some(), "pose held");
    assert!(
        model
            .animation("dangle")
            .is_some_and(|index| model.animations()[index].looping),
        "dangle animation, looping"
    );
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let draw = |pose: &str| {
        let mut pixmap = Pixmap::new(900, 900).unwrap();
        painter.paint(
            &model,
            model.pose(pose).unwrap(),
            &View {
                scale: 1.0,
                dx: 250.0,
                dy: 250.0,
                flip: false,
                turn: 0.0,
            },
            &mut pixmap,
        );
        ink_box(&pixmap)
    };
    let (sit_width, sit_height) = draw("sit");
    let (width, height) = draw("held");
    assert!(
        height as f32 > sit_height as f32 * 1.1,
        "held {width} × {height}, sitting {sit_width} × {sit_height}"
    );
    assert!(
        width < sit_width,
        "held {width} × {height}, sitting {sit_width} × {sit_height}"
    );
}

fn likeness(a: &Pixmap, b: &Pixmap) -> (f32, u32) {
    let close = a
        .pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(p, q)| {
            let (p, q) = (p.demultiply(), q.demultiply());
            let near = |x: u8, y: u8| x.abs_diff(y) <= 32;
            (p.alpha() < 16 && q.alpha() < 16)
                || (near(p.red(), q.red())
                    && near(p.green(), q.green())
                    && near(p.blue(), q.blue())
                    && near(p.alpha(), q.alpha()))
        })
        .count();
    let bounds = |pixmap: &Pixmap| {
        let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..pixmap.height() {
            for x in 0..pixmap.width() {
                if pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64) {
                    (left, top, right, bottom) =
                        (left.min(x), top.min(y), right.max(x), bottom.max(y));
                }
            }
        }
        [left, top, right, bottom]
    };
    let drift = bounds(a)
        .iter()
        .zip(bounds(b))
        .map(|(x, y)| x.abs_diff(y))
        .max()
        .unwrap_or(0);
    (close as f32 / a.pixels().len() as f32, drift)
}

#[test]
fn the_assembly_looks_like_the_vector_drawing() {
    use pacha_puppet::paint::{assemble, draw_quads};
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let views = [
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: false,
            turn: 0.0,
        },
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: true,
            turn: 0.0,
        },
        View {
            scale: 0.5,
            dx: 30.0,
            dy: 40.0,
            flip: false,
            turn: 90.0,
        },
    ];
    for view in views {
        let sprites = painter.sprites(&model, view.scale * 2.0);
        for pose in [
            "sit", "stand", "loaf", "wave", "crouch", "held", "sitPlay", "belly",
        ] {
            let values = model.pose(pose).unwrap();
            let mut vector = Pixmap::new(280, 300).unwrap();
            painter.paint(&model, values, &view, &mut vector);
            let mut assembled = Pixmap::new(280, 300).unwrap();
            draw_quads(
                &assemble(&model, values, &view, &sprites),
                &sprites,
                &mut assembled,
            );
            let (share, drift) = likeness(&vector, &assembled);
            assert!(
                share >= 0.97 && drift <= 2,
                "{pose}, flipped {}, turned {}: {:.1} % close pixels, boxes {drift} px apart",
                view.flip,
                view.turn,
                share * 100.0
            );
        }
    }
}

#[test]
fn layer_images_follow_the_scale() {
    use pacha_puppet::paint::SPRITE_PAD;
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    for scale in [0.4_f32, 1.0] {
        let sprites = painter.sprites(&model, scale);
        assert_eq!(sprites.scale, scale);
        assert!(
            sprites.items.len() >= model.parts.len(),
            "one image per drawn layer: {}",
            sprites.items.len()
        );
        for sprite in &sprites.items {
            let expected = (sprite.bounds.2 * scale).ceil() as u32 + 2 * SPRITE_PAD;
            assert!(
                sprite.pixmap.width().abs_diff(expected) <= 1,
                "{} × {scale}: {} pixels, expected {expected}",
                sprite.bounds.2,
                sprite.pixmap.width()
            );
        }
    }
}

fn left_edges(pixmap: &Pixmap, from: u32, to: u32) -> Vec<Option<u32>> {
    (from..to)
        .map(|y| {
            (0..pixmap.width())
                .find(|&x| pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 64))
        })
        .collect()
}

#[test]
fn the_far_front_leg_comes_out_of_the_chest() {
    let model = model();
    let painter = Painter::new(builtin::ART, &model).unwrap();
    let far = model.part("legFF").unwrap();
    let view = View {
        scale: 1.0,
        dx: 0.0,
        dy: 60.0,
        flip: false,
        turn: 0.0,
    };
    for pose in ["sit", "held"] {
        let shown = model.pose(pose).unwrap().to_vec();
        let mut hidden = shown.clone();
        hidden[far].o = 0.0;
        let draw = |values: &[Values]| {
            let mut pixmap = Pixmap::new(400, 560).unwrap();
            painter.paint(&model, values, &view, &mut pixmap);
            pixmap
        };
        let top = (model.parts[far].pivot.1 + shown[far].y - 20.0 + 60.0) as u32;
        let (with, without) = (
            left_edges(&draw(&shown), top, top + 65),
            left_edges(&draw(&hidden), top, top + 65),
        );
        let worst = with
            .iter()
            .zip(&without)
            .filter_map(|(a, b)| Some(b.unwrap_or(400).saturating_sub((*a)?)))
            .max()
            .unwrap_or(0);
        assert!(
            worst <= 2,
            "{pose}: the right front leg sticks out of the chest by {worst} px"
        );
    }
}

#[test]
fn the_eyes_look_at_the_point() {
    use pacha_puppet::paint::gaze;
    let model = model();
    let eye = (186.0, 135.0);
    let reach = (7.0, 5.0);
    let plain = View {
        scale: 0.5,
        dx: 0.0,
        dy: 0.0,
        flip: false,
        turn: 0.0,
    };
    let (x, y) = gaze(&model, &plain, eye, (900.0, 67.5), reach);
    assert!(
        (x - 7.0).abs() < 0.2 && y.abs() < 0.3,
        "to the right: ({x}, {y})"
    );
    let (x, y) = gaze(&model, &plain, eye, (93.0, -400.0), reach);
    assert!(y < -4.5 && x.abs() < 0.5, "up: ({x}, {y})");
    let flipped = View {
        flip: true,
        ..plain
    };
    let (x, _) = gaze(&model, &flipped, eye, (-900.0, 67.5), reach);
    assert!(
        (x - 7.0).abs() < 0.2,
        "flipped, a point left of the image: ({x})"
    );
    let turned = View {
        turn: 90.0,
        ..plain
    };
    let (x, y) = gaze(&model, &turned, eye, (2000.0, 0.0), reach);
    assert!(y < -3.0 && x.abs() < 3.0, "turned: ({x}, {y})");
    let (x, _) = gaze(&model, &plain, eye, (98.0, 67.5), reach);
    assert!(x > 0.0 && x < 3.5, "very close: ({x})");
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
