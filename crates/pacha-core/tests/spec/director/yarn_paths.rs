use super::attitude_paths::{play, pose, stop};
use super::shapes::floor;
use super::yarn_game::{base, flat, path, permission, started, stepped};
use super::yarn_rules::{laser_sites, left, left_steps};
use super::{T0, advance, calm, drain, of, poses, timing, working};
use pacha_core::director::{
    Attitude, Director, DirectorSettings, Field, Gesture, Scene, YarnPoints,
};
use serde_json::{Value, json};

#[derive(Debug, PartialEq)]
pub(super) struct Bout {
    pub(super) taken: Vec<Value>,
    pub(super) ready: f64,
    pub(super) begins: Vec<Value>,
    pub(super) ball: Vec<[f64; 3]>,
}

type End = fn(&mut Director, f64);

pub(super) fn sleepy() -> DirectorSettings {
    DirectorSettings {
        yarn_awake_ms: 2500.0,
        ..base()
    }
}

pub(super) fn after(settings: DirectorSettings, field: &Field, seed: u32, until: f64) -> Director {
    let mut director = started(settings, field, seed);
    advance(&mut director, T0 + until);
    director
}

pub(super) fn wake(director: &mut Director) -> (f64, Vec<Value>) {
    let at = director.next_deadline().unwrap_or(f64::NAN);
    director.tick(at);
    (at - T0, drain(director))
}

pub(super) fn at_wakeup(
    settings: DirectorSettings,
    field: &Field,
    seed: u32,
    at: f64,
) -> Vec<Value> {
    let mut director = after(settings, field, seed, at - 0.5);
    let (woken, commands) = wake(&mut director);
    assert_eq!(woken, at, "seed {seed}");
    commands
}

pub(super) fn stopped(director: &mut Director, at: f64) -> Vec<Value> {
    director.yarn(false, None, T0 + at);
    drain(director)
}

pub(super) fn told(x: i32) -> [Value; 2] {
    [json!({"type": "yarnPlayed", "x": x}), face(false)]
}

pub(super) fn seated() -> Value {
    pose("sit", false)
}

pub(super) fn face(right: bool) -> Value {
    json!({"type": "face", "right": right})
}

pub(super) fn moved(x: i32, y: i32, seconds: f64) -> Value {
    json!({"type": "move", "x": x, "y": y, "seconds": seconds})
}

pub(super) fn leapt(x: i32, y: i32, seconds: f64, peak: i32) -> Value {
    json!({"type": "leap", "x": x, "y": y, "seconds": seconds, "peak": peak})
}

pub(super) fn landed(x: i32, y: i32) -> [Value; 4] {
    let [played, face] = told(x);
    [leapt(x, y, 0.3, 0), played, face, seated()]
}

pub(super) fn ball_of(commands: &[Value]) -> Vec<[f64; 3]> {
    of(commands, "ball")
        .first()
        .map_or_default(|ball| path(ball))
}

pub(super) fn start_of_ball(commands: &[Value], points: usize) -> Vec<[f64; 3]> {
    let mut rolled = ball_of(commands);
    rolled.truncate(points);
    rolled
}

pub(super) fn around_the_ball(commands: &[Value]) -> Vec<&Value> {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) != Some("ball"))
        .collect()
}

pub(super) fn bout(settings: DirectorSettings, field: &Field, seed: u32, at: f64) -> Bout {
    let mut director = after(settings, field, seed, at - 0.5);
    let (arrived, taken) = wake(&mut director);
    assert_eq!(arrived, at, "seed {seed}");
    let (begun, commands) = wake(&mut director);
    let begins = around_the_ball(&commands)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    Bout {
        taken,
        ready: begun - arrived,
        begins,
        ball: ball_of(&commands),
    }
}

#[test]
fn a_hover_during_the_yarn_nap_is_ignored() {
    let mut director = after(sleepy(), &flat(), 55, 5300.0);
    assert_eq!(director.attitude(), Some(Attitude::YarnNap));
    director.gesture(Gesture::Hover, T0 + 5300.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn a_dot_during_a_yarn_run_does_not_stop_it() {
    let mut director = after(base(), &flat(), 1, 1500.0);
    director.pointer(None, None, T0 + 1500.0);
    director.pointer(Some(900.0), Some(0.0), T0 + 1600.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(
        wake(&mut director),
        (
            2_672.727_294_921_875,
            vec![stop("walk"), pose("crouch", true)]
        )
    );
}

#[test]
fn a_late_wakeup_goes_on_with_the_yarn_from_that_moment() {
    let mut director = laser_sites();
    advance(&mut director, T0 + 14_200.0);
    director.tick(T0 + 30_000.0);
    assert_eq!(
        drain(&mut director),
        [pose("stand", true), play("run", true), moved(702, 0, 1.16)]
    );
    assert_eq!(director.next_deadline(), Some(T0 + 31_160.0));
    let [played, face] = told(504);
    assert_eq!(
        stopped(&mut director, 30_500.0),
        [played, face, stop("run"), seated()]
    );
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn at_a_ball_still_rolling_it_turns_to_it_and_waits_for_its_stop() {
    let mut director = started(base(), &left_steps(), 7);
    director.drain();
    assert_eq!(wake(&mut director), (1300.0, vec![face(false)]));
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1337.0);
    assert_eq!(around_the_ball(&commands), [&pose("crouch", true)]);
}

#[test]
fn it_waits_for_the_ball_to_stop_then_walks_to_its_nap() {
    let mut director = after(sleepy(), &flat(), 21, 4000.0);
    assert_eq!(wake(&mut director), (4_223.333_251_953_125, Vec::new()));
    assert_eq!(
        wake(&mut director),
        (
            4_696.333_251_953_125,
            vec![
                pose("stand", true),
                play("walk", true),
                moved(179, 0, 2.082)
            ]
        )
    );
}

#[test]
fn stopped_in_mid_air_it_first_comes_down_where_it_is() {
    let at = T0 + 3400.0;
    let stops: [(End, Vec<Value>); 4] = [
        (
            |director, at| director.yarn(false, None, at),
            vec![seated()],
        ),
        (
            |director, at| director.bubble(&permission(), at),
            vec![
                json!({"type": "sound", "name": "meow"}),
                pose("wave", true),
                play("knock", true),
            ],
        ),
        (
            |director, at| director.carry(true, at),
            vec![pose("held", true)],
        ),
        (
            |director, at| {
                director.view(
                    &Scene {
                        sick: true,
                        ..working()
                    },
                    at,
                );
            },
            vec![pose("sad", true), play("sick", true)],
        ),
    ];
    for (end, then) in stops {
        let mut director = after(base(), &flat(), 29, 3400.0);
        end(&mut director, at);
        let mut expected = vec![leapt(499, 0, 0.3, 0)];
        expected.extend(told(499));
        expected.extend(then);
        assert_eq!(drain(&mut director), expected);
        assert!(!director.yarning());
    }
}

#[test]
fn stopped_in_mid_leap_over_a_step_it_comes_down_on_the_floor_under_it() {
    let down = Field {
        x: 1040.0,
        ..stepped()
    };
    let up = Field {
        x: -790.0,
        ..left_steps()
    };
    for (field, before, at, leap, end, x, y) in [
        (
            down,
            1400.0,
            1_433.333_251_953_125,
            leapt(985, 0, 0.35, 10),
            1600.0,
            993,
            0,
        ),
        (
            up,
            1310.0,
            1_333.333_251_953_125,
            leapt(-815, 40, 0.45, 15),
            1500.0,
            -806,
            40,
        ),
    ] {
        let mut director = after(base(), &field, 7, before);
        assert_eq!(wake(&mut director), (at, vec![stop("run"), leap]));
        assert_eq!(stopped(&mut director, end), landed(x, y));
    }
}

#[test]
fn a_leap_over_a_step_left_of_zero_rounds_its_halves_up() {
    let field = Field {
        x: -790.0,
        floors: vec![
            floor(-1600.0, -800.5, 40.0, 640.0),
            floor(-800.5, 0.0, 0.0, 600.0),
        ],
        ..left()
    };
    let mut director = after(base(), &field, 7, 1310.0);
    assert_eq!(
        wake(&mut director),
        (1335.0, vec![stop("run"), leapt(-815, 40, 0.45, 15)])
    );
}

#[test]
fn the_juggled_ball_hops_then_falls_faster_and_faster_and_a_swat_follows() {
    let mut director = after(base(), &flat(), 49, 2600.0);
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 3_103.333_251_953_125);
    assert_eq!(around_the_ball(&commands), [&play("juggle", true)]);
    assert_eq!(
        start_of_ball(&commands, 17)[10..],
        [
            [625.0, 339.0, 40.0],
            [688.0, 337.8, 64.5],
            [750.0, 336.6, 77.1],
            [813.0, 335.4, 77.9],
            [875.0, 334.2, 66.9],
            [938.0, 333.0, 44.0],
            [1000.0, 334.2, 66.9],
        ]
    );
    assert_eq!(
        wake(&mut director),
        (
            6_853.333_251_953_125,
            vec![
                stop("juggle"),
                json!({"type": "ball", "path": [[0, 339, 40], [63, 339, 38.4], [125, 339, 33.6], [188, 339, 25.6], [250, 339, 14.4], [313, 339, 0]]}),
            ]
        )
    );
    assert_eq!(
        wake(&mut director),
        (7_465.833_251_953_125, vec![pose("crouch", true)])
    );
    assert_eq!(
        wake(&mut director),
        (7_865.833_251_953_125, vec![play("swat", true)])
    );
}

#[test]
fn stopped_while_juggling_it_lowers_its_paws_but_not_once_the_juggle_is_over() {
    let [played, face] = told(399);
    let mut juggling = after(base(), &flat(), 49, 4000.0);
    assert_eq!(
        stopped(&mut juggling, 4000.0),
        [played.clone(), face.clone(), stop("juggle")]
    );
    let mut over = after(base(), &flat(), 49, 7500.0);
    assert_eq!(stopped(&mut over, 7500.0), [played, face, seated()]);
}

#[test]
fn the_nibbled_ball_sways_between_its_paws_then_a_swat_follows() {
    let mut director = after(base(), &left_steps(), 7, 1400.0);
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1737.0);
    assert_eq!(around_the_ball(&commands), [&play("nibble", true)]);
    let swayed: Vec<[f64; 3]> = start_of_ball(&commands, 24)
        .into_iter()
        .filter(|point| point[0] >= 625.0)
        .collect();
    assert_eq!(swayed[0], [625.0, -770.5, 0.0]);
    let sides: Vec<f64> = swayed.iter().map(|point| point[1]).collect();
    assert_eq!(sides.iter().copied().fold(f64::MIN, f64::max), -769.1);
    assert_eq!(sides.iter().copied().fold(f64::MAX, f64::min), -771.9);
    assert!(swayed.iter().all(|point| point[2] == 0.0), "{swayed:?}");
    assert_eq!(wake(&mut director), (7487.0, vec![stop("nibble")]));
    assert_eq!(wake(&mut director), (8112.0, vec![play("swat", true)]));
}

#[test]
fn stopped_while_nibbling_it_closes_its_mouth_but_not_once_the_nibble_is_over() {
    let [played, face] = told(-700);
    let mut nibbling = after(base(), &left_steps(), 7, 3000.0);
    assert_eq!(
        stopped(&mut nibbling, 3000.0),
        [played.clone(), face.clone(), stop("nibble"), seated()]
    );
    let mut over = after(base(), &left_steps(), 7, 8000.0);
    assert_eq!(stopped(&mut over, 8000.0), [played, face, seated()]);
}

#[test]
fn a_nap_target_left_of_zero_rounds_its_halves_up() {
    let mut director = after(sleepy(), &left(), 50, 4150.0);
    assert_eq!(
        wake(&mut director),
        (
            4_188.333_496_093_75,
            vec![stop("run"), play("walk", true), moved(-439, 0, 0.091)]
        )
    );
}

#[test]
fn a_pounce_left_of_zero_rounds_its_halves_up() {
    let mut director = after(base(), &left_steps(), 140, 2500.0);
    assert_eq!(
        wake(&mut director),
        (2_609.090_820_312_5, vec![leapt(-724, 0, 0.5, 30)])
    );
}

#[test]
fn a_ball_held_left_of_zero_rounds_its_halves_up() {
    let Bout {
        taken,
        ready,
        begins,
        ball,
    } = bout(base(), &left_steps(), 75, 1333.0);
    assert_eq!(taken, [pose("crouch", true)]);
    assert_eq!(ready, 400.0);
    assert_eq!(begins, [play("nibble", true)]);
    assert_eq!(
        ball[..11],
        [
            [0.0, -753.3, 0.0],
            [63.0, -755.3, 0.0],
            [125.0, -757.2, 0.0],
            [188.0, -759.2, 0.0],
            [250.0, -761.2, 0.0],
            [313.0, -763.1, 0.0],
            [375.0, -765.1, 0.0],
            [438.0, -767.1, 0.0],
            [500.0, -769.1, 0.0],
            [563.0, -771.0, 0.0],
            [625.0, -773.0, 0.0],
        ]
    );
}

#[test]
fn a_cat_twice_as_big_plays_at_its_own_scale() {
    let field = Field {
        x: 900.0,
        max: 1800.0,
        scale: 1.0,
        top: Some(900.0),
        floors: vec![
            floor(0.0, 900.0, 0.0, 900.0),
            floor(900.0, 2000.0, 120.0, 1020.0),
        ],
        yarn_points: Some(YarnPoints {
            near: [-120.0, 80.0],
            far: [-132.0, 88.0],
            belly: [-140.0, 0.0],
        }),
        ..flat()
    };
    let mut director = started(base(), &field, 7);
    assert_eq!(
        start_of_ball(&drain(&mut director), 3),
        [
            [0.0, 800.0, 120.0],
            [40.0, 778.9, 118.0],
            [80.0, 759.2, 112.0]
        ]
    );
    assert_eq!(
        wake(&mut director),
        (1300.0, vec![face(false), leapt(870, 0, 0.35, 20)])
    );
    assert_eq!(
        wake(&mut director),
        (
            1650.0,
            vec![
                pose("stand", true),
                play("walk", true),
                moved(735, 0, 0.614)
            ]
        )
    );
    assert_eq!(
        wake(&mut director),
        (
            2_263.636_474_609_375,
            vec![stop("walk"), pose("crouch", true)]
        )
    );
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 2_663.636_474_609_375);
    assert_eq!(around_the_ball(&commands), [&play("nibble", true)]);
    let widest = ball_of(&commands)
        .into_iter()
        .filter(|point| point[0] >= 625.0)
        .map(|point| (point[1] - 595.0).abs())
        .fold(0.0, f64::max);
    assert!((2.7..=2.9).contains(&widest), "{widest}");
}

#[test]
fn a_second_stop_does_not_even_put_it_to_sleep() {
    let mut director = started(base(), &flat(), 3);
    director.yarn(false, None, T0 + 2000.0);
    director.view(&calm(), T0 + 3000.0);
    director.drain();
    assert_eq!(stopped(&mut director, 24_000.0), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.next_deadline(), Some(T0 + 23_000.0));
    director.tick(T0 + 24_000.0);
    assert_eq!(poses(&drain(&mut director)), ["loaf"]);
}

#[test]
fn a_yarn_game_ends_the_petting() {
    let mut director = timing::frozen();
    director.gesture(Gesture::Pet, T0 + 500.0);
    director.yarn(true, Some(&flat()), T0 + 1000.0);
    director.drain();
    let [played, face] = told(700);
    assert_eq!(stopped(&mut director, 1200.0), [played, face, seated()]);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn half_the_time_it_is_served_on_its_left() {
    for (seed, x) in [(84_100, 650.0), (32_430, 750.0)] {
        let mut director = started(base(), &flat(), seed);
        assert_eq!(start_of_ball(&drain(&mut director), 1), [[0.0, x, 0.0]]);
    }
}

#[test]
fn three_swats_in_ten_lift_the_ball() {
    for (seed, at, ball) in [
        (
            141_154,
            3_398.181_884_765_625,
            [[0.0, 493.7, 0.0], [40.0, 466.4, 9.7]],
        ),
        (281_181, 2650.0, [[0.0, 449.1, 0.0], [40.0, 419.8, 0.0]]),
    ] {
        let commands = at_wakeup(base(), &flat(), seed, at);
        assert_eq!(start_of_ball(&commands, 2), ball, "seed {seed}");
    }
}

#[test]
fn one_bout_in_three_is_a_pounce_then_come_the_swats_the_juggle_and_the_nibble() {
    for (seed, at, place, ready, game, ball) in [
        (
            38_470,
            2_176.666_748_046_875,
            "crouch",
            400.0,
            "wiggle",
            None,
        ),
        (
            234_059,
            2_533.333_251_953_125,
            "crouch",
            400.0,
            "swat",
            None,
        ),
        (
            147_764,
            2_563.333_251_953_125,
            "crouch",
            400.0,
            "swat",
            None,
        ),
        (
            248_559,
            2300.0,
            "sit",
            800.0,
            "juggle",
            Some([1060.0, 40.0]),
        ),
        (
            230_544,
            2_573.333_251_953_125,
            "sit",
            800.0,
            "juggle",
            Some([1142.0, 40.0]),
        ),
        (
            242_739,
            1_946.666_748_046_875,
            "crouch",
            400.0,
            "nibble",
            Some([962.7, 0.0]),
        ),
    ] {
        let bout = bout(base(), &flat(), seed, at);
        assert_eq!(bout.taken, [stop("run"), pose(place, true)], "seed {seed}");
        assert_eq!(bout.ready, ready, "seed {seed}");
        assert_eq!(bout.begins, [play(game, true)], "seed {seed}");
        let last = bout.ball.last().map(|&[_, x, y]| [x, y]);
        let near = match (last, ball) {
            (Some([x, y]), Some([wx, wy])) => (x - wx).abs() <= 1.5 && (y - wy).abs() <= 1.5,
            (last, ball) => last == ball,
        };
        assert!(near, "seed {seed}: {last:?}");
    }
}

#[test]
fn one_pounce_in_three_goes_higher() {
    for (seed, at, x, peak) in [
        (136_878, 3510.0, 382, 54),
        (381_351, 3_959.090_820_312_5, 885, 30),
    ] {
        assert_eq!(
            at_wakeup(base(), &flat(), seed, at).last(),
            Some(&leapt(x, 0, 0.5, peak)),
            "seed {seed}"
        );
    }
}

#[test]
fn less_than_once_in_four_it_sits_to_watch_the_ball_after_a_bout() {
    for (seed, at, place, then) in [
        (60_610, 4160.0, "sit", None),
        (956_934_202, 4_653.333_251_953_125, "crouch", Some("swat")),
        (365_194, 4_086.666_748_046_875, "crouch", Some("wiggle")),
    ] {
        let bout = bout(base(), &flat(), seed, at);
        assert_eq!(bout.taken, [stop("run"), pose(place, true)], "seed {seed}");
        if let Some(game) = then {
            assert_eq!(bout.begins, [play(game, true)], "seed {seed}");
        } else {
            assert!((2500.0..=4500.0).contains(&bout.ready), "{bout:?}");
        }
    }
}
