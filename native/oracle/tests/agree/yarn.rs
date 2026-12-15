use crate::place::Counts;
use pacha_core::js;
use pacha_core::yarn::{self, Floor, Ground, Point, Push, roll};
use pacha_oracle::{Draw, Js, agree_strictly, revivable};
use serde_json::{Value, json};

const NAME: &str = "yarn_roll_agrees";

const SEED: u32 = 4201;

const CASES: usize = 3000;

const ROLL: &str = "globalThis.__roll = (from, push, ground) => yarn.roll(__revive(from), __revive(push), __revive(ground))";

const ORIGINS: &[f64] = &[0.0, 0.0, -1920.0, -1280.0, -2560.0, 37.5, -0.0, -100.25];

const WIDTHS: &[u32] = &[1280, 1920, 2560, 800, 1366];

const NARROW_WIDTHS: &[u32] = &[8, 20, 45];

const GROUNDS: &[f64] = &[0.0, 0.0, 48.0, 24.0, 300.0, 120.0, -40.0];

const HEIGHTS: &[f64] = &[600.0, 700.0, 160.0, 0.0];

const SCALES: &[f64] = &[0.5, 0.5, 1.0, 0.75, 1.25, 0.3, 2.0];

const DIRECTIONS: &[f64] = &[1.0, -1.0, 1.0, -1.0, 0.0, -0.0];

const ODD_DISTANCES: &[f64] = &[0.0, -10.0, 1e6];

const MARKS: &[f64] = &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

const MINIMUMS: &[(&str, u64)] = &[
    ("outer bounce", 375),
    ("step bounce", 53),
    ("fell", 301),
    ("lifted", 508),
    ("default floor", 161),
    ("non-finite", 160),
    ("left of zero", 768),
    ("time limit", 26),
    ("long path", 31),
    ("zero distance", 121),
    ("starts in the air", 433),
    ("step wall in the air", 23),
    ("narrow terrain", 50),
];

struct Case {
    from: Point,
    push: Push,
    ground: Ground,
}

fn ground_at(floors: &[Floor], x: f64) -> f64 {
    floors
        .iter()
        .find(|floor| x < floor.right)
        .or(floors.last())
        .map_or(0.0, |floor| floor.ground)
}

fn draw_ground(draw: &mut Draw) -> (Ground, u32) {
    let origin = *draw.pick(ORIGINS);
    let narrow = draw.chance(4);
    let count = if narrow { 1 } else { draw.below(3) + 1 };
    let mut floors = Vec::new();
    let mut span = 0;
    let mut left = origin;
    for _ in 0..count {
        let width = *draw.pick(if narrow { NARROW_WIDTHS } else { WIDTHS });
        let ground = *draw.pick(GROUNDS);
        let top = ground + *draw.pick(HEIGHTS);
        let right = left + f64::from(width);
        floors.push(Floor {
            left,
            right,
            ground,
            top,
        });
        left = right;
        span += width;
    }
    if draw.chance(10) {
        floors.clear();
    }
    let ground = Ground {
        floors,
        left: origin,
        right: left,
        scale: *draw.pick(SCALES),
    };
    (ground, span)
}

fn draw_from(draw: &mut Draw, ground: &Ground, span: u32) -> Point {
    let x = ground.left - 300.0 + f64::from(draw.below(span + 601)) + *draw.pick(&[0.0, 0.5, 0.25]);
    let base = ground_at(&ground.floors, x);
    let y = match draw.below(10) {
        0..=5 => base,
        6..=8 => base + f64::from(draw.below(401)),
        _ => base - 50.0,
    };
    Point { x, y }
}

fn draw_push(draw: &mut Draw) -> Push {
    let distance = match draw.below(10) {
        0..=6 => 150.0 + f64::from(draw.below(25_001)) / 100.0,
        7 | 8 => f64::from(draw.below(120_001)) / 100.0,
        _ => *draw.pick(ODD_DISTANCES),
    };
    let direction = *draw.pick(DIRECTIONS);
    let lift = if draw.chance(65) {
        0.0
    } else {
        100.0 + f64::from(draw.below(70_001)) / 100.0
    };
    Push {
        distance,
        direction,
        lift,
    }
}

fn odd(draw: &mut Draw, value: f64) -> f64 {
    if draw.chance(3) {
        *draw.pick(MARKS)
    } else {
        value
    }
}

fn draw_case(draw: &mut Draw) -> Case {
    let (ground, span) = draw_ground(draw);
    let from = draw_from(draw, &ground, span);
    let push = draw_push(draw);
    Case {
        from: Point {
            x: odd(draw, from.x),
            y: odd(draw, from.y),
        },
        push: Push {
            distance: odd(draw, push.distance),
            lift: odd(draw, push.lift),
            ..push
        },
        ground,
    }
}

fn arguments(case: &Case) -> [Value; 3] {
    let Case { from, push, ground } = case;
    let floors: Vec<Value> = ground
        .floors
        .iter()
        .map(|floor| {
            json!({
                "left": revivable(floor.left),
                "right": revivable(floor.right),
                "ground": revivable(floor.ground),
                "top": revivable(floor.top),
            })
        })
        .collect();
    [
        json!({"x": revivable(from.x), "y": revivable(from.y)}),
        json!({
            "distance": revivable(push.distance),
            "direction": revivable(push.direction),
            "lift": revivable(push.lift),
        }),
        json!({
            "floors": floors,
            "left": revivable(ground.left),
            "right": revivable(ground.right),
            "scale": revivable(ground.scale),
        }),
    ]
}

fn points(answer: &Value) -> Vec<[f64; 3]> {
    answer
        .get("path")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |path| {
            path.iter()
                .map(|point| {
                    let number =
                        |index: usize| point.get(index).and_then(Value::as_f64).unwrap_or(f64::NAN);
                    [number(0), number(1), number(2)]
                })
                .collect()
        })
}

#[expect(
    clippy::float_cmp,
    reason = "a point touches an edge only when it is exactly on it"
)]
fn tally(counts: &mut Counts, case: &Case, answer: &Value) {
    let Case { from, push, ground } = case;
    let points = points(answer);
    let radius = yarn::RADIUS * ground.scale;
    let low = ground.left + radius;
    let high = js::max(low, ground.right - radius);
    if points.iter().any(|&[_, x, _]| x == low || x == high) {
        counts.add("outer bounce");
    }
    let mut step = false;
    let mut step_in_air = false;
    for window in points.windows(3) {
        let &[[_, before, _], [_, x, y], [_, after, _]] = window else {
            continue;
        };
        let arriving = x - before;
        let leaving = after - x;
        let room = js::min(x - low, high - x);
        if arriving * leaving < 0.0 && room > arriving.abs() + leaving.abs() {
            step = true;
            step_in_air |= y > ground_at(&ground.floors, x);
        }
    }
    if step {
        counts.add("step bounce");
    }
    if step_in_air {
        counts.add("step wall in the air");
    }
    let fell = points
        .windows(2)
        .any(|pair| matches!(pair, [[_, _, earlier], [_, _, later]] if later < earlier));
    if fell && push.lift == 0.0 {
        counts.add("fell");
    }
    if push.lift > 0.0 {
        counts.add("lifted");
    }
    if ground.floors.is_empty() {
        counts.add("default floor");
    }
    if [from.x, from.y, push.distance, push.lift]
        .iter()
        .any(|value| !value.is_finite())
    {
        counts.add("non-finite");
    }
    if ground.left < 0.0 {
        counts.add("left of zero");
    }
    if points.last().is_some_and(|&[ms, _, _]| ms >= 20_000.0) {
        counts.add("time limit");
    }
    if points.len() >= 100 {
        counts.add("long path");
    }
    if push.distance <= 0.0 {
        counts.add("zero distance");
    }
    if points
        .first()
        .is_some_and(|&[_, x, y]| y > ground_at(&ground.floors, x))
    {
        counts.add("starts in the air");
    }
    if ground.right - radius < low {
        counts.add("narrow terrain");
    }
}

#[test]
fn yarn_roll_agrees() {
    let js = Js::new();
    js.eval(ROLL).unwrap();
    let mut counts = Counts::default();
    if agree_strictly(NAME, SEED, CASES, |draw| {
        let case = draw_case(draw);
        let arguments = arguments(&case);
        let javascript = js.call("__roll", &arguments).unwrap();
        let rust = serde_json::to_value(roll(case.from, case.push, &case.ground)).unwrap();
        tally(&mut counts, &case, &javascript);
        let [from, push, ground] = arguments;
        (
            json!({"from": from, "push": push, "ground": ground}),
            javascript,
            rust,
        )
    }) {
        counts.report(NAME);
        counts.check(MINIMUMS);
    }
}
