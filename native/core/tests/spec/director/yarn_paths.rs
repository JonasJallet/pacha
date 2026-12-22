use super::attitude_paths::{play, pose, stop};
use super::shapes::floor;
use super::yarn_game::{base, flat, path, permission, started, stepped};
use super::yarn_rules::{laser_sites, left, left_steps};
use super::{T0, advance, calm, drain, of, poses, timing, working};
use pacha_core::director::{
    Attitude, Director, DirectorSettings, Field, Gesture, Scene, YarnPoints,
};
use serde_json::{Value, json};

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
    pose("sit", 0.25, "back")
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

pub(super) fn before_the_ball(commands: &[Value]) -> Vec<&Value> {
    commands
        .iter()
        .take_while(|command| command.get("type").and_then(Value::as_str) != Some("ball"))
        .collect()
}

#[test]
fn a_hover_during_the_yarn_nap_is_ignored() {
    let mut director = after(sleepy(), &flat(), 55, 4000.0);
    assert_eq!(director.attitude(), Some(Attitude::YarnNap));
    director.gesture(Gesture::Hover, T0 + 4000.0);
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
        (2_672.727_294_921_875, vec![stop("walk"), play("swat")])
    );
}

#[test]
fn a_late_wakeup_goes_on_with_the_yarn_from_that_moment() {
    let mut director = laser_sites();
    advance(&mut director, T0 + 12_100.0);
    director.tick(T0 + 30_000.0);
    assert_eq!(drain(&mut director), [play("run"), moved(702, 0, 1.16)]);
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
    assert_eq!(before_the_ball(&commands), [&pose("belly", 0.3, "out")]);
}

#[test]
fn it_waits_for_the_ball_to_stop_then_walks_to_its_nap() {
    let mut director = after(sleepy(), &flat(), 21, 3300.0);
    assert_eq!(wake(&mut director), (3_593.333_251_953_125, Vec::new()));
    assert_eq!(
        wake(&mut director),
        (
            4_066.333_251_953_125,
            vec![play("walk"), moved(179, 0, 2.082)]
        )
    );
}

#[test]
fn stopped_in_mid_air_it_first_comes_down_where_it_is() {
    let at = T0 + 2900.0;
    let stops: [(End, Vec<Value>); 4] = [
        (
            |director, at| director.yarn(false, None, at),
            vec![seated()],
        ),
        (
            |director, at| director.bubble(&permission(), at),
            vec![
                json!({"type": "sound", "name": "meow"}),
                pose("wave", 0.25, "back"),
                play("waving"),
            ],
        ),
        (
            |director, at| director.carry(true, at),
            vec![pose("held", 0.15, "out"), play("dangle")],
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
            vec![pose("sad", 0.25, "back")],
        ),
    ];
    for (end, then) in stops {
        let mut director = after(base(), &flat(), 29, 2900.0);
        end(&mut director, at);
        let mut expected = vec![leapt(496, 0, 0.3, 0)];
        expected.extend(told(496));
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
    assert_eq!(at, 2_603.333_251_953_125);
    assert_eq!(
        start_of_ball(&commands, 8),
        [
            [0.0, 339.0, 40.0],
            [50.0, 338.0, 54.0],
            [100.0, 337.0, 62.7],
            [150.0, 336.0, 66.0],
            [200.0, 335.0, 64.0],
            [250.0, 334.0, 56.7],
            [300.0, 333.0, 44.0],
            [350.0, 334.0, 56.7],
        ]
    );
    assert_eq!(
        wake(&mut director),
        (
            6_203.333_251_953_125,
            vec![
                stop("swatUp"),
                pose("stand", 0.3, "back"),
                json!({"type": "ball", "path": [[0, 339, 40], [50, 339, 38.9], [100, 339, 35.6], [150, 339, 30], [200, 339, 22.2], [250, 339, 12.2], [300, 339, 0]]}),
            ]
        )
    );
    assert_eq!(
        wake(&mut director),
        (6_653.333_251_953_125, vec![play("swat")])
    );
}

#[test]
fn stopped_while_juggling_it_lowers_its_paws_but_not_once_the_juggle_is_over() {
    let [played, face] = told(399);
    let mut juggling = after(base(), &flat(), 49, 3000.0);
    assert_eq!(
        stopped(&mut juggling, 3000.0),
        [played.clone(), face.clone(), stop("swatUp"), seated()]
    );
    let mut over = after(base(), &flat(), 49, 6750.0);
    assert_eq!(stopped(&mut over, 6750.0), [played, face, seated()]);
}

#[test]
fn the_nibbled_ball_sways_between_its_paws_then_a_swat_follows() {
    let mut director = after(base(), &left_steps(), 7, 1336.0);
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1337.0);
    assert_eq!(
        start_of_ball(&commands, 19)[6..],
        [
            [300.0, -770.5, 0.0],
            [350.0, -770.0, 0.0],
            [400.0, -769.5, 0.0],
            [450.0, -769.2, 0.0],
            [500.0, -769.0, 0.0],
            [550.0, -769.0, 0.0],
            [600.0, -769.2, 0.0],
            [650.0, -769.5, 0.0],
            [700.0, -770.0, 0.0],
            [750.0, -770.5, 0.0],
            [800.0, -771.0, 0.0],
            [850.0, -771.5, 0.0],
            [900.0, -771.8, 0.0],
        ]
    );
    assert_eq!(wake(&mut director), (1637.0, vec![play("nibble")]));
    assert_eq!(
        wake(&mut director),
        (6737.0, vec![stop("nibble"), pose("stand", 0.3, "back")])
    );
    assert_eq!(wake(&mut director), (7037.0, vec![play("swat")]));
}

#[test]
fn stopped_while_nibbling_it_closes_its_mouth_but_not_once_the_nibble_is_over() {
    let [played, face] = told(-700);
    let mut nibbling = after(base(), &left_steps(), 7, 3000.0);
    assert_eq!(
        stopped(&mut nibbling, 3000.0),
        [played.clone(), face.clone(), stop("nibble"), seated()]
    );
    let mut over = after(base(), &left_steps(), 7, 7150.0);
    assert_eq!(stopped(&mut over, 7150.0), [played, face, seated()]);
}

#[test]
fn a_nap_target_left_of_zero_rounds_its_halves_up() {
    let mut director = after(sleepy(), &left(), 50, 3600.0);
    assert_eq!(
        wake(&mut director),
        (
            3_648.333_496_093_75,
            vec![stop("run"), play("walk"), moved(-439, 0, 0.091)]
        )
    );
}

#[test]
fn a_pounce_left_of_zero_rounds_its_halves_up() {
    let mut director = after(base(), &left_steps(), 140, 2100.0);
    assert_eq!(
        wake(&mut director),
        (
            2_159.090_820_312_5,
            vec![
                pose("stand", 0.1, "out"),
                play("pounce"),
                leapt(-724, 0, 0.32, 30),
            ]
        )
    );
}

#[test]
fn a_ball_held_left_of_zero_rounds_its_halves_up() {
    let mut director = after(base(), &left_steps(), 75, 1332.0);
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1333.0);
    assert_eq!(before_the_ball(&commands), [&pose("belly", 0.3, "out")]);
    assert_eq!(
        start_of_ball(&commands, 7),
        [
            [0.0, -753.3, 0.0],
            [50.0, -756.6, 0.0],
            [100.0, -759.9, 0.0],
            [150.0, -763.1, 0.0],
            [200.0, -766.4, 0.0],
            [250.0, -769.7, 0.0],
            [300.0, -773.0, 0.0],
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
        (1650.0, vec![play("walk"), moved(735, 0, 0.614)])
    );
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 2_263.636_474_609_375);
    assert_eq!(
        before_the_ball(&commands),
        [&stop("walk"), &pose("belly", 0.3, "out")]
    );
    assert_eq!(
        start_of_ball(&commands, 11)[6..],
        [
            [300.0, 595.0, 0.0],
            [350.0, 596.0, 0.0],
            [400.0, 596.9, 0.0],
            [450.0, 597.6, 0.0],
            [500.0, 598.0, 0.0],
        ]
    );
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
            2_858.181_884_765_625,
            [[0.0, 493.7, 0.0], [40.0, 466.4, 9.7]],
        ),
        (281_181, 2110.0, [[0.0, 449.1, 0.0], [40.0, 419.8, 0.0]]),
    ] {
        let commands = at_wakeup(base(), &flat(), seed, at);
        assert_eq!(start_of_ball(&commands, 2), ball, "seed {seed}");
    }
}

#[test]
fn one_bout_in_three_is_a_pounce_then_come_the_swats_the_juggle_and_the_nibble() {
    let crouch = pose("crouch", 0.16, "out");
    let juggle = pose("sitPlay", 0.3, "out");
    let nibble = pose("belly", 0.3, "out");
    for (seed, at, bout, ball) in [
        (38_470, 2_176.666_748_046_875, crouch, None),
        (234_059, 2_533.333_251_953_125, play("swat"), None),
        (147_764, 2_563.333_251_953_125, play("swat"), None),
        (248_559, 2300.0, juggle.clone(), Some([300.0, 1060.0, 40.0])),
        (
            230_544,
            2_573.333_251_953_125,
            juggle,
            Some([300.0, 1142.0, 40.0]),
        ),
        (
            242_739,
            1_946.666_748_046_875,
            nibble,
            Some([4300.0, 964.5, 0.0]),
        ),
    ] {
        let commands = at_wakeup(base(), &flat(), seed, at);
        assert_eq!(
            before_the_ball(&commands),
            [&stop("run"), &bout],
            "seed {seed}"
        );
        assert_eq!(ball_of(&commands).last().copied(), ball, "seed {seed}");
    }
}

#[test]
fn one_pounce_in_three_goes_higher() {
    for (seed, at, x, peak) in [
        (136_878, 3060.0, 382, 54),
        (381_351, 3_509.090_820_312_5, 885, 30),
    ] {
        assert_eq!(
            at_wakeup(base(), &flat(), seed, at).last(),
            Some(&leapt(x, 0, 0.32, peak)),
            "seed {seed}"
        );
    }
}

#[test]
fn less_than_once_in_four_it_sits_to_watch_the_ball_after_a_bout() {
    for (seed, at, then) in [
        (60_610, 3620.0, seated()),
        (956_934_202, 4_023.333_251_953_125, play("swat")),
        (365_194, 3_546.666_748_046_875, pose("crouch", 0.16, "out")),
    ] {
        assert_eq!(
            at_wakeup(base(), &flat(), seed, at),
            [stop("run"), then],
            "seed {seed}"
        );
    }
}
