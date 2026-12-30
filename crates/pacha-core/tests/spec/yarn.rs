use pacha_core::basics;
use pacha_core::yarn::{self, Floor, Ground, Point, Push, Roll, roll};

const SCALE: f64 = 0.5;
const RADIUS: f64 = yarn::RADIUS * SCALE;

pub(super) fn flat() -> Ground {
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

pub(super) fn stepped() -> Ground {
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

fn high_step() -> Ground {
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
                ground: 300.0,
                top: 1000.0,
            },
        ],
        ..flat()
    }
}

fn narrow(right: f64, scale: f64) -> Ground {
    Ground {
        floors: vec![Floor {
            left: 0.0,
            right,
            ground: 0.0,
            top: 700.0,
        }],
        left: 0.0,
        right,
        scale,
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
#[expect(clippy::float_cmp, reason = "the expected values are exact")]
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
#[expect(clippy::float_cmp, reason = "the expected values are exact")]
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
        .fold(f64::NEG_INFINITY, basics::max);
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

#[test]
fn rolls_on_the_paths_no_other_test_draws() {
    let at = |x: f64, y: f64| Point { x, y };
    let push = |distance: f64, direction: f64, lift: f64| Push {
        distance,
        direction,
        lift,
    };
    let entries = [
        (
            at(500.0, 0.0),
            push(0.0, 1.0, 0.0),
            flat(),
            r#"{"path":[[0,500,0]],"end":{"x":500,"y":0}}"#,
        ),
        (
            at(500.0, 0.0),
            push(0.0, -1.0, 0.0),
            flat(),
            r#"{"path":[[0,500,0]],"end":{"x":500,"y":0}}"#,
        ),
        (
            at(500.0, 0.0),
            push(-10.0, 1.0, 300.0),
            flat(),
            r#"{"path":[[0,500,0],[40,500,10],[80,500,16],[120,500,18],[160,500,16],[200,500,10],[240,500,0]],"end":{"x":500,"y":0}}"#,
        ),
        (
            at(500.0, 200.0),
            push(0.0, 1.0, 0.0),
            flat(),
            r#"{"path":[[0,500,200],[40,500,198],[80,500,192],[120,500,182],[160,500,168],[200,500,150],[240,500,128],[280,500,102],[320,500,72],[360,500,38],[400,500,0],[440,500,10],[480,500,16],[520,500,18],[560,500,16],[600,500,10],[640,500,0]],"end":{"x":500,"y":0}}"#,
        ),
        (
            at(900.0, 100.0),
            push(200.0, 1.0, 0.0),
            stepped(),
            r#"{"path":[[0,900,100],[40,923.3,98],[80,945.1,92],[120,965.5,82],[160,984.5,68],[200,1002,50],[240,1018.1,51.9],[280,1032.7,52.4],[320,1045.9,48.9],[360,1057.7,48],[400,1068,48],[440,1076.9,48],[480,1084.3,48],[520,1090.3,48],[560,1094.9,48],[600,1098,48],[640,1099.7,48],[667,1100,48]],"end":{"x":1100,"y":48}}"#,
        ),
        (
            at(1500.0, 300.0),
            push(200.0, -1.0, 0.0),
            stepped(),
            r#"{"path":[[0,1500,300],[40,1476.7,298],[80,1454.9,292],[120,1434.5,282],[160,1415.5,268],[200,1398,250],[240,1381.9,228],[280,1367.3,202],[320,1354.1,172],[360,1342.3,138],[400,1332,100],[440,1323.1,58],[480,1315.7,56.5],[520,1309.7,65.3],[560,1305.1,70],[600,1302,70.8],[640,1300.3,67.6],[680,1300,60.3],[720,1300,49.1],[724,1300,48]],"end":{"x":1300,"y":48}}"#,
        ),
        (
            at(950.0, 30.0),
            push(300.0, 1.0, 0.0),
            stepped(),
            r#"{"path":[[0,950,30],[40,978.7,28],[80,973.7,22],[120,961.7,12],[160,951.1,0.4],[200,941.9,2.7],[240,934.2,1],[280,928,0],[320,923.1,0],[360,919.7,0],[400,917.8,0],[434,917.3,0]],"end":{"x":917.3,"y":0}}"#,
        ),
        (
            at(900.0, 0.0),
            push(300.0, 1.0, 200.0),
            stepped(),
            r#"{"path":[[0,900,0],[40,928.7,6],[80,955.9,8],[120,981.7,6],[160,973.9,0],[200,963.3,0.4],[240,954.3,0],[280,946.6,0],[320,940.4,0],[360,935.7,0],[400,932.3,0],[440,930.5,0],[472,930,0]],"end":{"x":930,"y":0}}"#,
        ),
        (
            at(800.0, 0.0),
            push(400.0, 1.0, 600.0),
            high_step(),
            r#"{"path":[[0,800,0],[40,833.2,22],[80,865,40],[120,895.3,54],[160,924.2,64],[200,951.7,70],[240,977.7,72],[280,976.4,70],[320,965.7,64],[360,956.4,54],[400,948.6,40],[440,942.2,22],[480,937.3,0],[520,933.8,5.2],[560,931.7,6.4],[600,931.1,3.6],[624,931.1,0]],"end":{"x":931.1,"y":0}}"#,
        ),
        (
            at(10.0, 0.0),
            push(300.0, 1.0, 0.0),
            narrow(20.0, 0.5),
            r#"{"path":[[0,15,0],[30,15,0]],"end":{"x":15,"y":0}}"#,
        ),
        (
            at(20.0, 0.0),
            push(200.0, -1.0, 300.0),
            narrow(45.0, 1.0),
            r#"{"path":[[0,30,0],[40,30,10],[80,30,16],[120,30,18],[160,30,16],[200,30,10],[240,30,0]],"end":{"x":30,"y":0}}"#,
        ),
        (
            at(500.0, 100.0),
            push(150.0, 1.0, 0.0),
            narrow(8.0, 0.5),
            r#"{"path":[[0,15,100],[40,15,98],[80,15,92],[120,15,82],[160,15,68],[200,15,50],[240,15,28],[280,15,2],[320,15,6],[360,15,9],[400,15,7.9],[440,15,2.8],[456,15,0]],"end":{"x":15,"y":0}}"#,
        ),
    ];
    for (entry, (from, push, ground, expected)) in entries.into_iter().enumerate() {
        assert_eq!(
            serde_json::to_string(&roll(from, push, &ground)).unwrap(),
            expected,
            "entry {}",
            entry + 1
        );
    }
}
