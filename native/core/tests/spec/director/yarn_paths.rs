use super::yarn_game::{base, flat, path, permission, started, stepped};
use super::yarn_rules::{laser_sites, left, left_steps};
use super::{T0, advance, calm, drain, of, poses, working};
use pacha_core::director::{
    Attitude, Director, DirectorSettings, Field, Gesture, Scene, YarnPoints,
};
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

type End = fn(&mut Director, f64);

fn sleepy() -> DirectorSettings {
    DirectorSettings {
        yarn_awake_ms: 2500.0,
        ..base()
    }
}

fn after(settings: DirectorSettings, field: &Field, seed: u32, until: f64) -> Director {
    let mut director = started(settings, field, seed);
    advance(&mut director, T0 + until);
    director
}

fn wake(director: &mut Director) -> (f64, Vec<Value>) {
    let at = director.next_deadline().unwrap_or(f64::NAN);
    director.tick(at);
    (at - T0, drain(director))
}

fn stopped(director: &mut Director, at: f64) -> Vec<Value> {
    director.yarn(false, None, T0 + at);
    drain(director)
}

fn told(x: i32) -> [Value; 2] {
    [
        json!({"type": "yarnPlayed", "x": x}),
        json!({"type": "face", "right": false}),
    ]
}

fn seated() -> Value {
    json!({"type": "pose", "name": "sit", "seconds": 0.25, "ease": "back"})
}

fn stop(name: &str) -> Value {
    json!({"type": "stop", "name": name})
}

fn play(name: &str) -> Value {
    json!({"type": "play", "name": name})
}

fn start_of_ball(commands: &[Value], points: usize) -> Vec<[f64; 3]> {
    let mut rolled = of(commands, "ball")
        .first()
        .map_or_default(|ball| path(ball));
    rolled.truncate(points);
    rolled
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
    assert_eq!(
        drain(&mut director),
        [
            play("run"),
            json!({"type": "move", "x": 702, "y": 0, "seconds": 1.16}),
        ]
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
    assert_eq!(
        wake(&mut director),
        (1300.0, vec![json!({"type": "face", "right": false})])
    );
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1337.0);
    assert_eq!(poses(&commands), ["belly"]);
}

#[test]
fn it_waits_for_the_ball_to_stop_then_walks_to_its_nap() {
    let mut director = after(sleepy(), &flat(), 21, 3300.0);
    assert_eq!(wake(&mut director), (3_593.333_251_953_125, Vec::new()));
    assert_eq!(
        wake(&mut director),
        (
            4_066.333_251_953_125,
            vec![
                play("walk"),
                json!({"type": "move", "x": 179, "y": 0, "seconds": 2.082}),
            ]
        )
    );
    assert_eq!(
        wake(&mut director),
        (
            6_148.151_367_187_5,
            vec![
                stop("walk"),
                json!({"type": "pose", "name": "loaf", "seconds": 0.45, "ease": "inout"}),
                play("plop"),
            ]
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
                json!({"type": "pose", "name": "wave", "seconds": 0.25, "ease": "back"}),
                play("waving"),
            ],
        ),
        (
            |director, at| director.carry(true, at),
            vec![
                json!({"type": "pose", "name": "held", "seconds": 0.15, "ease": "out"}),
                play("dangle"),
            ],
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
            vec![json!({"type": "pose", "name": "sad", "seconds": 0.25, "ease": "back"})],
        ),
    ];
    for (end, then) in stops {
        let mut director = after(base(), &flat(), 29, 2900.0);
        end(&mut director, at);
        let mut expected =
            vec![json!({"type": "leap", "x": 496, "y": 0, "seconds": 0.3, "peak": 0})];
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
            json!({"type": "leap", "x": 985, "y": 0, "seconds": 0.35, "peak": 10}),
            1600.0,
            993,
            0,
        ),
        (
            up,
            1310.0,
            1_333.333_251_953_125,
            json!({"type": "leap", "x": -815, "y": 40, "seconds": 0.45, "peak": 15}),
            1500.0,
            -806,
            40,
        ),
    ] {
        let mut director = after(base(), &field, 7, before);
        assert_eq!(wake(&mut director), (at, vec![stop("run"), leap]));
        let [played, face] = told(x);
        assert_eq!(
            stopped(&mut director, end),
            [
                json!({"type": "leap", "x": x, "y": y, "seconds": 0.3, "peak": 0}),
                played,
                face,
                seated(),
            ]
        );
    }
}

#[test]
fn a_leap_over_a_step_left_of_zero_rounds_its_halves_up() {
    let floor = |left, right, ground| Floor {
        left,
        right,
        ground,
        top: ground + 600.0,
    };
    let field = Field {
        x: -790.0,
        floors: vec![floor(-1600.0, -800.5, 40.0), floor(-800.5, 0.0, 0.0)],
        ..left()
    };
    let mut director = after(base(), &field, 7, 1310.0);
    assert_eq!(
        wake(&mut director),
        (
            1335.0,
            vec![
                stop("run"),
                json!({"type": "leap", "x": -815, "y": 40, "seconds": 0.45, "peak": 15}),
            ]
        )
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
                json!({"type": "pose", "name": "stand", "seconds": 0.3, "ease": "back"}),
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
        (
            6737.0,
            vec![
                stop("nibble"),
                json!({"type": "pose", "name": "stand", "seconds": 0.3, "ease": "back"}),
            ]
        )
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
fn served_against_a_wall_the_ball_rolls_toward_open_space() {
    for (x, seed, rolled) in [
        (100.0, 7, [[0.0, 150.0, 0.0], [40.0, 171.1, 0.0]]),
        (1880.0, 1, [[0.0, 1830.0, 0.0], [40.0, 1809.9, 0.0]]),
    ] {
        let mut director = started(base(), &Field { x, ..flat() }, seed);
        assert_eq!(start_of_ball(&drain(&mut director), 2), rolled, "from {x}");
    }
}

#[test]
fn a_nap_target_left_of_zero_rounds_its_halves_up() {
    let mut director = after(sleepy(), &left(), 50, 3600.0);
    assert_eq!(
        wake(&mut director),
        (
            3_648.333_496_093_75,
            vec![
                stop("run"),
                play("walk"),
                json!({"type": "move", "x": -439, "y": 0, "seconds": 0.091}),
            ]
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
                json!({"type": "pose", "name": "stand", "seconds": 0.1, "ease": "out"}),
                play("pounce"),
                json!({"type": "leap", "x": -724, "y": 0, "seconds": 0.32, "peak": 30}),
            ]
        )
    );
}

#[test]
fn a_ball_held_left_of_zero_rounds_its_halves_up() {
    let mut director = after(base(), &left_steps(), 75, 1332.0);
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 1333.0);
    assert_eq!(poses(&commands), ["belly"]);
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
    let floor = |left, right, ground| Floor {
        left,
        right,
        ground,
        top: ground + 900.0,
    };
    let field = Field {
        x: 900.0,
        max: 1800.0,
        scale: 1.0,
        top: Some(900.0),
        floors: vec![floor(0.0, 900.0, 0.0), floor(900.0, 2000.0, 120.0)],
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
        (
            1300.0,
            vec![
                json!({"type": "face", "right": false}),
                json!({"type": "leap", "x": 870, "y": 0, "seconds": 0.35, "peak": 20}),
            ]
        )
    );
    assert_eq!(
        wake(&mut director),
        (
            1650.0,
            vec![
                play("walk"),
                json!({"type": "move", "x": 735, "y": 0, "seconds": 0.614}),
            ]
        )
    );
    let (at, commands) = wake(&mut director);
    assert_eq!(at, 2_263.636_474_609_375);
    assert_eq!(poses(&commands), ["belly"]);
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
fn right_beside_an_edge_or_a_step_it_still_plays_on_the_spot() {
    let narrow = Field {
        x: 250.0,
        max: 400.0,
        top: None,
        right: Some(500.0),
        floors: Vec::new(),
        ..flat()
    };
    for (field, seed, before, at, pose, ball) in [
        (narrow, 61, 2600.0, 2_654.545_410_156_25, "belly", 469.0),
        (
            left_steps(),
            128,
            1331.0,
            1_331.818_115_234_375,
            "sitPlay",
            -764.0,
        ),
        (stepped(), 6, 7500.0, 7_518.216_552_734_375, "belly", 983.0),
    ] {
        let mut director = after(base(), &field, seed, before);
        let (woken, commands) = wake(&mut director);
        assert_eq!(woken, at, "seed {seed}");
        assert_eq!(poses(&commands).last(), Some(&pose), "seed {seed}");
        assert_eq!(start_of_ball(&commands, 7)[6][1], ball, "seed {seed}");
    }
}

#[test]
fn with_an_unreadable_contact_point_it_swats_instead_of_juggling() {
    let field = Field {
        yarn_points: flat().yarn_points.map(|points| YarnPoints {
            near: [-60.0, f64::NAN],
            ..points
        }),
        ..flat()
    };
    let mut director = after(base(), &field, 49, 2300.0);
    assert_eq!(
        wake(&mut director),
        (2_303.333_251_953_125, vec![stop("run"), play("swat")])
    );
}

#[test]
fn an_unusable_field_does_not_start_a_yarn_game() {
    let no_scale = Field {
        scale: 0.0,
        ..flat()
    };
    let inverted = Field {
        min: 1880.0,
        max: 100.0,
        ..flat()
    };
    for field in [no_scale, inverted] {
        let mut director = started(base(), &field, 3);
        assert_eq!(drain(&mut director), Vec::<Value>::new());
        assert!(!director.yarning());
        assert_eq!(director.next_deadline(), None);
        assert_eq!(director.attitude(), Some(Attitude::Watch));
    }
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
    let mut director = Director::new(base(), 3, false);
    director.view(&working(), T0);
    director.gesture(Gesture::Pet, T0 + 500.0);
    director.yarn(true, Some(&flat()), T0 + 1000.0);
    director.drain();
    let [played, face] = told(700);
    assert_eq!(stopped(&mut director, 1200.0), [played, face, seated()]);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
    assert_eq!(director.next_deadline(), None);
}

#[test]
fn three_swats_in_ten_lift_the_ball() {
    let mut lifted = after(base(), &flat(), 56, 2320.0);
    let (at, commands) = wake(&mut lifted);
    assert_eq!(at, 2_326.666_748_046_875);
    assert_eq!(
        start_of_ball(&commands, 5),
        [
            [0.0, 384.0, 0.0],
            [40.0, 355.4, 12.4],
            [80.0, 328.3, 20.8],
            [120.0, 302.6, 25.2],
            [160.0, 278.4, 25.6],
        ]
    );
    let mut flat_roll = after(base(), &flat(), 325, 2740.0);
    let (at, commands) = wake(&mut flat_roll);
    assert_eq!(at, 2_746.666_748_046_875);
    assert_eq!(
        start_of_ball(&commands, 5),
        [
            [0.0, 258.3, 0.0],
            [40.0, 230.9, 0.0],
            [80.0, 204.9, 0.0],
            [120.0, 180.4, 0.0],
            [160.0, 157.3, 0.0],
        ]
    );
}

#[test]
fn one_bout_in_three_is_a_pounce() {
    let mut pounce = after(base(), &flat(), 255, 2580.0);
    assert_eq!(
        wake(&mut pounce),
        (
            2_586.666_748_046_875,
            vec![
                stop("run"),
                json!({"type": "pose", "name": "crouch", "seconds": 0.16, "ease": "out"}),
            ]
        )
    );
    let mut swat = after(base(), &flat(), 98, 2660.0);
    assert_eq!(
        wake(&mut swat),
        (2_663.636_474_609_375, vec![stop("walk"), play("swat")])
    );
}

#[test]
fn one_pounce_in_three_goes_higher() {
    for (seed, before, at, x, peak) in [
        (285, 3340.0, 3_343.333_251_953_125, 297, 54),
        (219, 3000.0, 3010.0, 397, 30),
    ] {
        let mut director = after(base(), &flat(), seed, before);
        let (woken, commands) = wake(&mut director);
        assert_eq!(woken, at, "seed {seed}");
        assert_eq!(
            commands.last(),
            Some(&json!({"type": "leap", "x": x, "y": 0, "seconds": 0.32, "peak": peak})),
            "seed {seed}"
        );
    }
}
