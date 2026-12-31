use super::moves::Repeats;
use super::pose::SIT;
use super::raster::Raster;
use super::skeleton::Dot;
use super::*;
use crate::builtin::COATS;
use crate::coat::{Coats, DEFAULT_COAT};
use resvg::tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};

const POSTURES: [Posture; 9] = [
    Posture::Sit,
    Posture::Stand,
    Posture::Loaf,
    Posture::Doze,
    Posture::Curl,
    Posture::Side,
    Posture::Belly,
    Posture::Crouch,
    Posture::Held,
];

fn gap(one: &Pose, other: &Pose) -> f64 {
    let (one, other) = (one.values(), other.values());
    one.iter()
        .zip(&other)
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f64::max)
}

fn posture_of(posture: Posture) -> Pose {
    score(posture.act()).at(0.0)
}

fn run(cat: &mut Cat, seconds: f64, mut seen: impl FnMut(&Cat)) {
    let mut time = 0.0;
    while time < seconds {
        cat.step(STEP);
        time += STEP;
        seen(cat);
    }
}

#[test]
fn every_act_is_written_once_with_its_own_name() {
    for act in Act::ALL {
        assert_eq!(score(*act).plan.act, *act);
        assert!(act.lasts() > 0.0, "{act:?}");
    }
    let mut names: Vec<&str> = Act::ALL.iter().map(|act| act.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Act::ALL.len());
}

#[test]
fn an_act_starts_and_ends_on_the_posture_it_announces() {
    let most = 36.0;
    for from in POSTURES {
        for to in POSTURES.into_iter().filter(|to| *to != from) {
            let lying = from.is_lying() && to.is_lying();
            let apart = gap(&posture_of(from), &posture_of(to));
            assert!(lying || apart > most, "{from:?} and {to:?}: {apart:.1}");
        }
    }
    for act in Act::ALL {
        let score = score(*act);
        let plan = score.plan;
        if plan.repeats == Repeats::Loops {
            continue;
        }
        let start = gap(&score.at(0.0), &posture_of(plan.from));
        let mut end = score.at(plan.lasts);
        end.ahead = 0.0;
        let end = gap(&end, &posture_of(plan.to));
        assert!(start < most && end < most, "{act:?}: {start:.1}, {end:.1}");
    }
}

#[test]
fn a_way_leads_from_any_posture_to_any_other() {
    for from in POSTURES {
        for to in POSTURES {
            let mut at = from;
            for act in way(from, to) {
                let plan = score(act).plan;
                assert_eq!(plan.from, at, "{from:?} to {to:?}");
                at = plan.to;
            }
            assert_eq!(at, to, "{from:?} to {to:?}");
        }
    }
}

#[test]
fn any_act_is_reached_from_any_posture_without_a_jump() {
    let mut worst: Vec<(f64, usize, Act, Act)> = Vec::new();
    for from in POSTURES {
        for act in Act::ALL {
            let mut cat = Cat::new(from.act(), 5);
            run(&mut cat, 1.0, |_| {});
            cat.play(*act, true);
            let mut before = cat.marks();
            let mut last = [0.0; 36];
            let mut played = false;
            run(&mut cat, 9.0, |cat| {
                let marks = cat.marks();
                for (index, ((after, before), last)) in
                    marks.0.iter().zip(&before.0).zip(&mut last).enumerate()
                {
                    assert!(after.is_finite(), "{from:?} then {act:?}: {index}");
                    let whole = if index == 2 { 62.0 * TAU } else { f64::MAX };
                    let moved = (after - before + whole / 2.0).rem_euclid(whole) - whole / 2.0;
                    let moved = if index == 2 { moved } else { after - before };
                    if index != 34 {
                        worst.push(((moved - *last).abs(), index, from.act(), cat.act()));
                    }
                    *last = moved;
                }
                before = marks;
                played |= cat.act() == *act;
            });
            assert!(played, "{from:?} then {act:?}");
        }
        worst.sort_by(|one, other| other.0.total_cmp(&one.0));
        worst.truncate(400);
    }
    for (jolt, index, from, act) in worst {
        let most = if act == Act::HeldToCrouch { 32.0 } else { 10.0 };
        assert!(
            jolt < most,
            "{jolt:.1} at {index}, from {from:?} in {act:?}"
        );
    }
}

#[test]
fn the_paws_stay_where_they_land_while_it_walks() {
    for act in [Act::Walk, Act::Trot, Act::Stalk, Act::Gallop] {
        let mut cat = Cat::new(Act::Stand, 5);
        cat.play(act, true);
        run(&mut cat, 2.0, |_| {});
        let mut before: Option<[(f64, f64); 4]> = None;
        let (mut steps, mut far) = (0, 0.0f64);
        run(&mut cat, 2.0, |cat| {
            let frame = Frame::new(&cat.stance);
            let paws = Paw::ALL.map(|paw| {
                let foot = cat.stance.pose.foot(paw);
                let dot = frame.dot(foot.f, 0.0, foot.s, 0.0);
                (cat.x + dot.x, foot.y)
            });
            if let Some(before) = before {
                for ((x, y), (was_x, was_y)) in paws.iter().zip(&before) {
                    if y.max(*was_y) < 15.6 {
                        far = far.max((x - was_x).abs());
                        steps += 1;
                    }
                }
            }
            before = Some(paws);
        });
        assert!(steps > 0, "{act:?} touches the ground");
        let most = if act == Act::Gallop { 3.0 } else { 0.5 };
        assert!(far < most, "{act:?} slides by {far:.2} in an image");
    }
}

#[test]
fn a_cat_that_turns_round_as_it_runs_keeps_its_face_clear() {
    let outfit = Coats::parse(COATS)
        .unwrap()
        .outfit(DEFAULT_COAT, Pattern::Spots)
        .unwrap();
    let side = 512.0;
    let view = View {
        x: side / 2.0,
        y: side - 100.0,
        scale: 1.0,
    };
    for right in [false, true] {
        for step in 0..8 {
            let mut cat = Cat::new(Act::Stand, 5);
            cat.right = !right;
            cat.play(Act::Gallop, true);
            run(&mut cat, 1.0 + 0.05 * f64::from(step), |_| {});
            cat.face(right);
            run(&mut cat, 0.4, |cat| {
                let stance = cat.stance();
                let squash = stance.pose.squash as f32;
                let place = Transform::from_translate(view.x as f32, view.y as f32)
                    .pre_scale(1.0 / squash.sqrt(), squash);
                let mut whole = Pixmap::new(side as u32, side as u32).unwrap();
                let mut alone = whole.clone();
                draw(&mut whole, cat, &outfit, view);
                paint::draw_head(&mut alone, stance, &outfit, place);
                let head = Skeleton::new(stance).head;
                let (x, y) = (view.x + head.x, view.y + head.y);
                let pixels = whole.pixels().iter().zip(alone.pixels()).enumerate();
                let hidden = pixels.filter(|(index, (one, other))| {
                    let (across, down) = (index % side as usize, index / side as usize);
                    let far = (across as f64 - x).hypot(down as f64 - y);
                    far < 50.0 && one.green().abs_diff(other.green()) > 30
                });
                let hidden = hidden.count();
                let face = stance.face;
                assert!(hidden < 20, "step {step}, turned to {face:.2}: {hidden}");
            });
        }
    }
}

fn turned(act: Act, right: bool, alive: bool) -> Cat {
    let mut cat = Cat::new(score(act).plan.from.act(), 5);
    cat.enliven(alive);
    cat.pin(true);
    cat.face(right);
    run(&mut cat, 2.0, |_| {});
    cat.play(act, true);
    while cat.act() != act {
        cat.step(STEP);
    }
    cat
}

fn parts(cat: &Cat) -> Vec<(&'static str, Vec<Dot>)> {
    let skeleton = Skeleton::new(cat.stance());
    let mut parts = vec![
        ("head", vec![skeleton.head]),
        ("body", skeleton.body),
        ("tail", skeleton.tail),
    ];
    let mut legs = skeleton.legs;
    legs.sort_by(|one, other| one.z.total_cmp(&other.z));
    parts.extend(legs.map(|leg| {
        let depth = Dot {
            z: leg.z,
            ..leg.foot
        };
        ("leg", leg.dots.into_iter().chain([depth]).collect())
    }));
    parts
}

#[test]
fn it_does_to_the_right_all_it_does_to_the_left() {
    for act in Act::ALL {
        let (mut left, mut right) = (turned(*act, false, false), turned(*act, true, false));
        let mut time = 0.0;
        while time < act.lasts().min(6.0) {
            for ((name, one), (_, other)) in parts(&left).iter().zip(&parts(&right)) {
                for (one, other) in one.iter().zip(other) {
                    let apart = (one.x + other.x).hypot(one.y - other.y);
                    let apart = apart.max((one.z - other.z).abs());
                    assert!(
                        apart < 0.1,
                        "{act:?} at {time:.2} s: the {name} is {apart:.1} away"
                    );
                }
            }
            left.step(STEP);
            right.step(STEP);
            time += STEP;
        }
    }
}

#[test]
fn it_turns_round_in_any_act_without_a_jump() {
    for act in Act::ALL {
        for moment in [0.2, 0.5, 0.8] {
            for right in [false, true] {
                let mut cat = turned(*act, !right, true);
                run(&mut cat, moment * act.lasts().min(6.0), |_| {});
                cat.face(right);
                let mut before = cat.marks();
                let mut last: Option<[f64; 36]> = None;
                run(&mut cat, 0.8, |cat| {
                    let marks = cat.marks();
                    let mut moved = [0.0; 36];
                    for (moved, (now, before)) in
                        moved.iter_mut().zip(marks.0.iter().zip(&before.0))
                    {
                        *moved = now - before;
                    }
                    if let Some(last) = last.filter(|_| cat.act() == *act) {
                        let jolts = moved
                            .iter()
                            .zip(&last)
                            .map(|(now, last)| (now - last).abs());
                        for (index, jolt) in jolts.enumerate().take(30).skip(13) {
                            assert!(jolt < 16.0, "{act:?} at {moment}: {jolt:.1} at {index}");
                        }
                    }
                    last = Some(moved);
                    before = marks;
                });
            }
        }
    }
}

fn close(pixmap: &Pixmap, (x, y): (f64, f64), [red, green, blue]: Rgb) -> bool {
    let pixel = pixmap.pixel(x as u32, y as u32).unwrap();
    pixel.red().abs_diff(red) < 12
        && pixel.green().abs_diff(green) < 12
        && pixel.blue().abs_diff(blue) < 12
}

fn pink_of(pixmap: &Pixmap, left: bool) -> (f64, (f64, f64)) {
    const PINK: Rgb = [0xf2, 0xb4, 0xbb];
    let (wide, tall) = (pixmap.width(), pixmap.height());
    let middle = f64::from(wide) / 2.0;
    let (mut count, mut x, mut y) = (0.0, 0.0, 0.0);
    for index in 0..wide * (tall / 2 - 70) {
        let at = (f64::from(index % wide), f64::from(index / wide));
        if (at.0 < middle) == left && close(pixmap, at, PINK) {
            count += 1.0;
            x += at.0;
            y += at.1;
        }
    }
    (count, (x / count, y / count))
}

#[test]
fn the_ears_and_the_head_are_one_whatever_the_turn() {
    let coats = Coats::parse(COATS).unwrap();
    let side = 512.0;
    let middle = side / 2.0;
    for pattern in [Pattern::Plain, Pattern::Siamese] {
        let outfit = coats.outfit(DEFAULT_COAT, pattern).unwrap();
        let mut before: [Option<f64>; 2] = [None; 2];
        for step in -20..=20 {
            let turn = f64::from(step) * 0.04;
            let stance = Stance {
                pose: Pose { turn: 0.0, ..SIT },
                glance: Glance {
                    turn,
                    ..Glance::default()
                },
                ..*Cat::new(Act::Sit, 1).stance()
            };
            let head = Skeleton::new(&stance).head;
            let place = Transform::from_scale(2.0, 2.0).post_translate(
                (middle - head.x * 2.0) as f32,
                (middle - head.y * 2.0) as f32,
            );
            let mut pixmap = Pixmap::new(side as u32, side as u32).unwrap();
            paint::draw_head(&mut pixmap, &stance, &outfit, place);
            let ears = [(true, outfit.left_ear), (false, outfit.right_ear)];
            for ((left, color), before) in ears.into_iter().zip(&mut before) {
                let (pink, heart) = pink_of(&pixmap, left);
                assert!(pink > 200.0, "turned by {turn:.2}: {pink} pink pixels");
                let change = before.map_or(0.0, |before| (pink - before).abs() / pink);
                assert!(
                    change < 0.12,
                    "turned by {turn:.2}: {change:.2} of the pink"
                );
                *before = Some(pink);
                let down = (0..120).map(|step| {
                    let share = f64::from(step) / 200.0;
                    let toward = |from: f64| from + (middle - from) * share;
                    (toward(heart.0), toward(heart.1))
                });
                let fur: Vec<bool> = down
                    .skip_while(|at| !close(&pixmap, *at, color))
                    .map(|at| close(&pixmap, at, color))
                    .collect();
                let parts = fur.chunk_by(|one, other| one == other).count();
                assert!(
                    parts <= 2,
                    "{pattern:?} turned by {turn:.2}: a line crosses an ear"
                );
            }
        }
    }
}

#[test]
fn a_shape_is_filled_like_the_reference_painter_does() {
    let mut random = Random(11);
    let mut raster = Raster::default();
    let side = 64;
    let mut worst = 0.0f64;
    for rule in [FillRule::Winding, FillRule::EvenOdd] {
        for _ in 0..200 {
            let mut at = || (random.next() * 90.0 - 13.0) as f32;
            let mut builder = PathBuilder::new();
            builder.move_to(at(), at());
            builder.line_to(at(), at());
            builder.quad_to(at(), at(), at(), at());
            builder.cubic_to(at(), at(), at(), at(), at(), at());
            builder.close();
            let Some(path) = builder.finish() else {
                continue;
            };
            let mut ours = Pixmap::new(side, side).unwrap();
            let mut theirs = ours.clone();
            let color = ([200, 40, 90], 1.0);
            raster.fill(&mut ours, &path, (rule, Transform::identity()), None, color);
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(200, 40, 90, 255));
            paint.anti_alias = true;
            theirs.fill_path(&path, &paint, rule, Transform::identity(), None);
            let far = ours
                .data()
                .iter()
                .zip(theirs.data())
                .map(|(one, other)| f64::from(one.abs_diff(*other)))
                .sum::<f64>()
                / ours.data().len() as f64;
            worst = worst.max(far);
        }
    }
    assert!(worst < 0.6, "{worst} levels apart");
}
