use pacha_core::js;
use pacha_core::yarn::{self, Floor, Ground, Point, Push, Roll, roll};

const SCALE: f64 = 0.5;
const RADIUS: f64 = yarn::RADIUS * SCALE;

fn flat() -> Ground {
    Ground {
        floors: vec![Floor {
            left: 0.0,
            right: 2000.0,
            ground: 0.0,
            top: 700.0,
        }],
        left: 0.0,
        right: 2000.0,
        scale: SCALE,
    }
}

fn stepped() -> Ground {
    Ground {
        floors: vec![
            Floor {
                left: 0.0,
                right: 1000.0,
                ground: 0.0,
                top: 700.0,
            },
            Floor {
                left: 1000.0,
                right: 2000.0,
                ground: 48.0,
                top: 748.0,
            },
        ],
        left: 0.0,
        right: 2000.0,
        scale: SCALE,
    }
}

fn ground_at(terrain: &Ground, x: f64) -> f64 {
    terrain
        .floors
        .iter()
        .find(|floor| x < floor.right)
        .or(terrain.floors.last())
        .map_or(f64::NAN, |floor| floor.ground)
}

fn random(seed: u32) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state) / 4_294_967_296.0
    }
}

#[test]
fn a_ball_rolls_the_given_distance_and_slows_down_to_a_stop() {
    let Roll { path, end } = roll(
        Point { x: 500.0, y: 0.0 },
        Push {
            distance: 300.0,
            direction: 1.0,
            lift: 0.0,
        },
        &flat(),
    );
    assert_eq!(path[0], [0.0, 500.0, 0.0], "it starts where it is");
    assert!(
        (end.x - 500.0).abs() >= 295.0 && (end.x - 500.0).abs() <= 305.0,
        "distance {}",
        end.x - 500.0
    );
    assert_eq!(end.x, path[path.len() - 1][1]);
    let steps: Vec<f64> = path[1..]
        .iter()
        .enumerate()
        .map(|(index, point)| point[1] - path[index][1])
        .collect();
    for index in 1..steps.len() {
        assert!(
            steps[index] <= steps[index - 1] + 1e-9,
            "step {index}: {} after {}",
            steps[index],
            steps[index - 1]
        );
    }
    assert!(
        steps[steps.len() - 1] < 1.0,
        "last step {}",
        steps[steps.len() - 1]
    );
    for index in 1..path.len() - 1 {
        assert_eq!(path[index][0] - path[index - 1][0], yarn::STEP_MS);
    }
}

#[test]
fn it_rolls_to_the_left_as_well() {
    let Roll { end, .. } = roll(
        Point { x: 1500.0, y: 0.0 },
        Push {
            distance: 200.0,
            direction: -1.0,
            lift: 0.0,
        },
        &flat(),
    );
    assert!((end.x - 1300.0).abs() <= 5.0, "end {}", end.x);
}

#[test]
#[expect(clippy::float_cmp, reason = "the JavaScript test compares with ===")]
fn it_bounces_off_the_outer_edges_and_stays_inside() {
    let flat = flat();
    let Roll { path, end } = roll(
        Point { x: 1950.0, y: 0.0 },
        Push {
            distance: 400.0,
            direction: 1.0,
            lift: 0.0,
        },
        &flat,
    );
    for &[_, x, _] in &path {
        assert!(x >= flat.left + RADIUS && x <= flat.right - RADIUS, "x {x}");
    }
    assert!(
        path.iter()
            .any(|&[_, x, _]| x == flat.right - RADIUS || x > 1980.0),
        "it reaches the edge"
    );
    assert!(end.x < 1950.0, "it comes back: {}", end.x);
}

#[test]
fn it_bounces_back_from_the_step_of_a_higher_screen() {
    let Roll { path, end } = roll(
        Point { x: 900.0, y: 0.0 },
        Push {
            distance: 400.0,
            direction: 1.0,
            lift: 0.0,
        },
        &stepped(),
    );
    for &[_, x, y] in &path {
        if y < 48.0 {
            assert!(x + RADIUS <= 1000.0 + 1e-9, "{x} with its bottom at {y}");
        }
    }
    assert!(
        end.x < 1000.0 - RADIUS + 1e-9 && end.y == 0.0,
        "end {}",
        serde_json::to_string(&end).unwrap()
    );
}

#[test]
fn it_falls_from_the_step_of_a_lower_screen_then_rolls_on() {
    let Roll { path, end } = roll(
        Point { x: 1100.0, y: 48.0 },
        Push {
            distance: 400.0,
            direction: -1.0,
            lift: 0.0,
        },
        &stepped(),
    );
    assert!(
        path.iter().any(|&[_, x, y]| y == 0.0 && x < 1000.0),
        "it lands on the lower floor"
    );
    assert!(
        path.iter().all(|&[_, _, y]| y >= 0.0),
        "never under the floor"
    );
    assert!(
        path.iter()
            .any(|&[_, x, y]| y > 0.0 && y < 48.0 && x < 1000.0),
        "it falls rather than teleports"
    );
    assert_eq!(end.y, 0.0);
    assert!(end.x < 1000.0);
}

#[test]
#[expect(clippy::float_cmp, reason = "the JavaScript test compares with ===")]
fn a_lifted_ball_follows_an_arc_and_lands_on_its_floor() {
    let flat = flat();
    let Roll { path, end } = roll(
        Point { x: 600.0, y: 0.0 },
        Push {
            distance: 250.0,
            direction: 1.0,
            lift: 500.0,
        },
        &flat,
    );
    let top = path
        .iter()
        .map(|&[_, _, y]| y)
        .fold(f64::NEG_INFINITY, js::max);
    assert!(top > 20.0, "it rises: {top}");
    let peak = path.iter().position(|&[_, _, y]| y == top);
    assert!(
        peak.is_some_and(|peak| peak > 0 && peak < path.len() - 1),
        "then comes down"
    );
    assert_eq!(end.y, ground_at(&flat, end.x));
    assert!(
        (end.x - 600.0).abs() <= 255.0,
        "the lift does not carry it further: {}",
        end.x - 600.0
    );
}

#[test]
fn a_ball_outside_the_terrain_starts_back_inside_it() {
    let flat = flat();
    let Roll { path, .. } = roll(
        Point { x: -50.0, y: 0.0 },
        Push {
            distance: 150.0,
            direction: -1.0,
            lift: 0.0,
        },
        &flat,
    );
    assert_eq!(path[0][1], flat.left + RADIUS);
    assert!(path.iter().all(|&[_, x, _]| x >= flat.left + RADIUS));
}

#[test]
fn random_rolls_never_leave_the_terrain() {
    let stepped = stepped();
    let mut draw = random(11);
    for attempt in 0..500 {
        let x = RADIUS + draw() * (2000.0 - 2.0 * RADIUS);
        let from = Point {
            x,
            y: ground_at(&stepped, x),
        };
        let push = Push {
            distance: yarn::ROLL_MIN + draw() * (yarn::ROLL_MAX - yarn::ROLL_MIN),
            direction: if draw() < 0.5 { -1.0 } else { 1.0 },
            lift: if draw() < 0.3 { draw() * 600.0 } else { 0.0 },
        };
        let Roll { path, end } = roll(from, push, &stepped);
        for &[ms, px, py] in &path {
            let whereabouts = format!("attempt {attempt} at {ms} ms: ({px}, {py})");
            assert!((RADIUS..=2000.0 - RADIUS).contains(&px), "{whereabouts}");
            assert!(py >= ground_at(&stepped, px), "{whereabouts}");
        }
        assert_eq!(
            end.y,
            ground_at(&stepped, end.x),
            "attempt {attempt} rests on its floor"
        );
        assert!(path[path.len() - 1][0] < 20000.0, "attempt {attempt} stops");
    }
}
