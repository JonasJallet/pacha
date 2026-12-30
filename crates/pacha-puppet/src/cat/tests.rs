use super::moves::Repeats;
use super::raster::Raster;
use super::*;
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
