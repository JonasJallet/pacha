use super::{
    Lcg, T0, advance, calm, count, drain, finished, moves, plays, poses, stops, truthy, working,
};
use pacha_core::director::{
    Attitude, Cue, CueKind, CueMood, Director, DirectorSettings, Field, Gesture, Life, Scene,
};
use pacha_core::js;
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

fn base() -> DirectorSettings {
    DirectorSettings {
        life: Life::Frozen,
        doze_ms: 20_000.0,
        play_idle_stop_ms: 30_000.0,
        play_max_ms: 120_000.0,
        ..DirectorSettings::default()
    }
}

fn new_director(settings: DirectorSettings) -> Director {
    Director::new(settings, 3, false)
}

fn field() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: None,
        left: None,
        right: None,
        floors: Vec::new(),
        yarn_points: None,
    }
}

fn of<'a>(commands: &'a [Value], kind: &str) -> Vec<&'a Value> {
    commands
        .iter()
        .filter(|command| command.get("type").and_then(Value::as_str) == Some(kind))
        .collect()
}

fn rights(commands: &[Value]) -> Vec<Value> {
    of(commands, "face")
        .into_iter()
        .map(|command| command.get("right").cloned().unwrap_or_default())
        .collect()
}

fn number(command: &Value, key: &str) -> f64 {
    command.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn started(settings: DirectorSettings) -> Director {
    let mut director = new_director(settings);
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    director
}

#[test]
fn the_game_starts_the_cat_stands_up_and_waits_for_the_dot() {
    let mut director = started(base());
    let commands = drain(&mut director);
    assert_eq!(
        commands[0]["type"], "playing",
        "it first tells the view that the game starts"
    );
    assert_eq!(poses(&commands), ["stand"]);
    assert_eq!(director.attitude(), Some(Attitude::Play));
    assert_eq!(
        of(&commands, "move"),
        Vec::<&Value>::new(),
        "without a red dot, it does not move"
    );
}

#[test]
fn the_dot_is_far_to_the_left_it_runs_toward_it_facing_left() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(400.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(false)]);
    assert!(
        plays(&commands).contains(&"run"),
        "{}",
        plays(&commands).join(",")
    );
    let movement = of(&commands, "move")[0];
    let x = number(movement, "x");
    assert!(x > 400.0 && x < 470.0, "it stops within paw reach: {x}");
    let seconds = number(movement, "seconds");
    assert!(seconds > 1.0 && seconds < 4.0, "duration {seconds}");
}

#[test]
fn the_dot_is_to_the_right_it_turns_around() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(1150.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(true)]);
    let x = number(of(&commands, "move")[0], "x");
    assert!(x < 1150.0 && x > 1080.0, "{x}");
}

#[test]
fn the_dot_is_very_close_it_walks_instead_of_running() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(900.0), Some(0.0), T0 + 2000.0);
    let commands = drain(&mut director);
    assert!(plays(&commands).contains(&"walk") && !plays(&commands).contains(&"run"));
}

#[test]
fn once_within_reach_it_crouches_wiggles_pounces_and_counts_a_catch() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    let posed = poses(&commands);
    assert!(posed.contains(&"crouch"), "{}", posed.join(","));
    assert!(plays(&commands).contains(&"wiggle") && plays(&commands).contains(&"pounce"));
    assert!(
        stops(&commands).contains(&"run") || stops(&commands).contains(&"walk"),
        "it stops running before crouching"
    );
    let leaps = of(&commands, "leap");
    assert!(
        leaps.len() == 1 && (number(leaps[0], "x") - 700.0).abs() < 12.0 && leaps[0]["y"] == 0,
        "the pounce ends on the dot: {}",
        json!(leaps)
    );
    assert_eq!(director.catches(), 1);
}

#[test]
fn the_dot_moves_during_the_run_it_changes_course_without_going_back_to_its_starting_point() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.pointer(Some(1100.0), Some(0.0), T0 + 2500.0);
    let commands = drain(&mut director);
    assert_eq!(rights(&commands), [json!(true)]);
    let movement = of(&commands, "move")[0];
    assert!(
        number(movement, "x") > 1000.0 && number(movement, "seconds") < 1.0,
        "{movement}"
    );
}

#[test]
fn the_dot_never_takes_the_cat_out_of_its_field() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(-500.0), Some(0.0), T0 + 2000.0);
    assert!(number(of(&drain(&mut director), "move")[0], "x") >= field().min);
    director.pointer(Some(99999.0), Some(0.0), T0 + 2100.0);
    assert!(number(of(&drain(&mut director), "move")[0], "x") <= field().max);
}

#[test]
fn end_of_game_requested_it_sits_where_it_is_and_reports_its_score() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.play(false, None, T0 + 9500.0);
    let commands = drain(&mut director);
    let played = of(&commands, "played")[0];
    assert_eq!(played["catches"], 1);
    assert!(
        (number(played, "x") - 700.0).abs() < 12.0,
        "{}",
        played["x"]
    );
    assert!(poses(&commands).contains(&"sit"));
    assert_eq!(
        rights(&commands),
        [json!(false)],
        "it faces the screen again"
    );
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn when_the_dot_does_not_move_the_game_stops_on_its_own() {
    let mut director = started(DirectorSettings {
        play_idle_stop_ms: 5000.0,
        ..base()
    });
    director.drain();
    director.pointer(Some(900.0), Some(0.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 20000.0);
    assert_eq!(of(&commands, "played").len(), 1);
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn the_game_never_lasts_longer_than_its_maximum_duration() {
    let mut director = started(DirectorSettings {
        play_max_ms: 8000.0,
        play_idle_stop_ms: 60000.0,
        ..base()
    });
    director.drain();
    let mut commands = Vec::new();
    for step in 0..40_u32 {
        let at = T0 + 1500.0 + f64::from(step) * 500.0;
        let x = if step % 2 == 1 { 300.0 } else { 1100.0 };
        director.pointer(Some(x), Some(0.0), at);
        commands.extend(advance(&mut director, at + 400.0));
    }
    assert_eq!(of(&commands, "played").len(), 1);
}

#[test]
fn a_bubble_stops_the_game_what_it_has_to_say_comes_first() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.bubble(
        &Cue {
            id: 1,
            kind: CueKind::Permission,
            mood: CueMood::Waiting,
        },
        T0 + 2500.0,
    );
    let commands = drain(&mut director);
    assert_eq!(of(&commands, "played").len(), 1);
    assert!(poses(&commands).contains(&"wave"));
    assert_eq!(director.attitude(), Some(Attitude::Call));
}

#[test]
fn the_dot_leaves_the_strip_it_stops_where_it_is_and_waits() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.pointer(None, Some(0.0), T0 + 2500.0);
    let commands = drain(&mut director);
    assert!(stops(&commands).contains(&"run"), "{}", json!(commands));
    let movement = of(&commands, "move")[0];
    assert!(
        number(movement, "seconds") == 0.0
            && number(movement, "x") < 1000.0
            && number(movement, "x") > 700.0,
        "it stops where it is: {movement}"
    );
    assert_eq!(
        of(&advance(&mut director, T0 + 6000.0), "move"),
        Vec::<&Value>::new(),
        "and does not start again on its own"
    );
    assert_eq!(director.attitude(), Some(Attitude::Play));
}

#[test]
fn once_the_dot_is_caught_it_does_not_pounce_twice_on_the_same_catch() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.pointer(Some(702.0), Some(0.0), T0 + 9100.0);
    let commands = advance(&mut director, T0 + 15000.0);
    assert_eq!(director.catches(), 1, "the dot barely moved");
    assert_eq!(count(&plays(&commands), "pounce"), 0);
    director.pointer(Some(900.0), Some(0.0), T0 + 15100.0);
    advance(&mut director, T0 + 22000.0);
    assert_eq!(
        director.catches(),
        2,
        "the dot moved away: new chase, new catch"
    );
}

#[test]
fn the_dot_runs_off_while_it_gets_ready_it_gives_up_the_pounce_and_chases_it_again() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 3100.0);
    director.pointer(Some(200.0), Some(0.0), T0 + 3150.0);
    let commands = advance(&mut director, T0 + 3700.0);
    assert_eq!(
        count(&plays(&commands), "pounce"),
        0,
        "no pounce into thin air"
    );
    assert!(
        plays(&commands).contains(&"run"),
        "{}",
        plays(&commands).join(",")
    );
    assert_eq!(director.catches(), 0);
}

#[test]
fn during_the_game_the_session_state_changes_without_interrupting_it() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    director.view(&finished(), T0 + 2200.0);
    assert_eq!(director.attitude(), Some(Attitude::Play));
    director.play(false, None, T0 + 2600.0);
    assert_eq!(
        director.attitude(),
        Some(Attitude::Pleased),
        "once the game is over, it takes the attitude that fits the current state"
    );
}

#[test]
fn during_the_game_petting_and_hovering_do_not_count_the_mouse_is_the_red_dot() {
    let mut director = started(base());
    director.drain();
    director.gesture(Gesture::Pet, T0 + 1500.0);
    director.gesture(Gesture::Hover, T0 + 1600.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Play));
}

#[test]
fn when_sick_the_cat_stops_playing() {
    let mut director = started(base());
    director.drain();
    director.view(
        &Scene {
            sick: true,
            ..working()
        },
        T0 + 2000.0,
    );
    let commands = drain(&mut director);
    assert_eq!(of(&commands, "played").len(), 1);
    assert_eq!(director.attitude(), Some(Attitude::Sick));
    director.play(true, Some(&field()), T0 + 3000.0);
    assert_eq!(
        drain(&mut director),
        Vec::<Value>::new(),
        "and does not start a game"
    );
}

#[test]
fn in_safe_mode_no_game() {
    let mut director = Director::new(
        DirectorSettings {
            life: Life::Lively,
            ..DirectorSettings::default()
        },
        3,
        true,
    );
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    director.pointer(Some(300.0), Some(0.0), T0 + 2000.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.attitude(), Some(Attitude::Watch));
}

#[test]
fn an_unusable_field_does_not_start_a_game() {
    for field in [
        None,
        None,
        Some(Field {
            x: f64::NAN,
            min: f64::NAN,
            max: f64::NAN,
            scale: f64::NAN,
            ..field()
        }),
        Some(Field {
            x: f64::NAN,
            min: 0.0,
            max: 10.0,
            scale: 1.0,
            ..field()
        }),
        Some(Field {
            x: 5.0,
            min: 10.0,
            max: 0.0,
            scale: 1.0,
            ..field()
        }),
        Some(Field {
            x: 5.0,
            min: 0.0,
            max: 10.0,
            scale: 0.0,
            ..field()
        }),
    ] {
        let mut director = new_director(base());
        director.view(&working(), T0);
        director.drain();
        director.play(true, field.as_ref(), T0 + 1000.0);
        assert_eq!(drain(&mut director), Vec::<Value>::new(), "{field:?}");
        assert_eq!(director.attitude(), Some(Attitude::Watch));
    }
}

#[test]
fn asking_for_the_game_twice_does_not_restart_it() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(700.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.play(true, Some(&field()), T0 + 9100.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
    assert_eq!(director.catches(), 1);
}

#[test]
fn woken_up_to_play_it_lies_down_again_once_the_game_is_over_and_calm_is_back() {
    let mut director = new_director(base());
    director.view(&calm(), T0);
    director.drain();
    director.play(true, Some(&field()), T0 + 1000.0);
    assert_eq!(poses(&drain(&mut director)), ["stand"]);
    director.play(false, None, T0 + 5000.0);
    let commands = advance(&mut director, T0 + 40000.0);
    assert_eq!(poses(&commands).pop(), Some("loaf"));
    assert_eq!(director.attitude(), Some(Attitude::Sleep));
}

#[test]
fn the_end_of_the_game_stops_the_current_run() {
    let mut director = started(base());
    director.drain();
    director.pointer(Some(200.0), Some(0.0), T0 + 2000.0);
    director.drain();
    director.play(false, None, T0 + 2400.0);
    let commands = advance(&mut director, T0 + 10000.0);
    assert!(stops(&commands).contains(&"run"));
    assert_eq!(
        of(&commands, "move"),
        Vec::<&Value>::new(),
        "no more movement once the game is over"
    );
    assert_eq!(of(&commands, "played").len(), 1);
    let played = of(&commands, "played")[0];
    assert!(
        number(played, "x") < 1000.0 && number(played, "x") > 800.0,
        "it stops where the run had taken it: {}",
        played["x"]
    );
}

#[test]
fn outside_the_game_the_red_dot_is_ignored() {
    let mut director = new_director(base());
    director.view(&working(), T0);
    director.drain();
    director.pointer(Some(300.0), Some(0.0), T0 + 1000.0);
    assert_eq!(drain(&mut director), Vec::<Value>::new());
}

#[test]
fn during_the_game_every_command_names_a_pose_or_an_animation_of_the_cat() {
    let mut director = started(base());
    let mut commands = drain(&mut director);
    let mut random = Lcg(12345);
    let mut at = T0 + 1500.0;
    for _ in 0..300 {
        at += (random.next() * 900.0).floor() + 1.0;
        commands.extend(advance(&mut director, at));
        let x = if random.next() < 0.1 {
            None
        } else {
            Some((random.next() * 1400.0).floor())
        };
        director.pointer(x, Some(0.0), at);
        commands.extend(drain(&mut director));
        let next = director.next_deadline();
        assert!(next.is_none_or(|next| next > at), "deadline in the past");
    }
    let moves = moves();
    let field = field();
    for command in &commands {
        let kind = command["type"].as_str().unwrap_or("undefined");
        let name = command["name"].as_str().unwrap_or("undefined");
        match kind {
            "pose" => assert!(truthy(&moves["poses"][name]), "unknown pose: {name}"),
            "play" | "stop" => assert!(
                truthy(&moves["animations"][name]),
                "unknown animation: {name}"
            ),
            "move" => assert!(
                number(command, "x") >= field.min
                    && number(command, "x") <= field.max
                    && number(command, "seconds") >= 0.0
                    && number(command, "seconds") < 10.0,
                "{command}"
            ),
            "leap" => assert!(
                number(command, "x") >= field.min
                    && number(command, "x") <= field.max
                    && command["y"] == 0
                    && number(command, "seconds") > 0.0
                    && number(command, "seconds") < 3.0,
                "{command}"
            ),
            _ => assert!(
                ["face", "played", "playing"].contains(&kind),
                "unknown command: {command}"
            ),
        }
    }
}

fn field2() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: Some(600.0),
        left: Some(0.0),
        right: Some(1300.0),
        floors: Vec::new(),
        yarn_points: None,
    }
}

fn started_high(field: &Field, settings: DirectorSettings) -> Director {
    let mut director = new_director(settings);
    director.view(&working(), T0);
    director.drain();
    director.play(true, Some(field), T0 + 1000.0);
    director.drain();
    director
}

fn sides(commands: &[Value]) -> Vec<Value> {
    of(commands, "wall")
        .into_iter()
        .map(|command| command.get("side").cloned().unwrap_or_default())
        .collect()
}

#[test]
fn sometimes_the_pounce_is_higher() {
    let mut director = started_high(
        &field2(),
        DirectorSettings {
            play_max_ms: 3_600_000.0,
            ..base()
        },
    );
    let mut peaks: Vec<f64> = Vec::new();
    let mut at = T0 + 2000.0;
    for round in 0_u32..80 {
        if peaks.len() >= 30 {
            break;
        }
        director.pointer(Some(250.0 + f64::from((round * 173) % 850)), Some(0.0), at);
        let commands = advance(&mut director, at + 6000.0);
        peaks.extend(
            of(&commands, "leap")
                .into_iter()
                .filter(|leap| leap["y"] == 0)
                .map(|leap| number(leap, "peak")),
        );
        at += 6000.0;
    }
    assert!(peaks.len() >= 30, "{} pounces", peaks.len());
    peaks.truncate(30);
    let ordinary = peaks.iter().copied().fold(f64::INFINITY, js::min);
    let high = peaks.iter().filter(|peak| **peak >= ordinary * 1.7).count();
    let mut distinct: Vec<f64> = Vec::new();
    for peak in &peaks {
        if !distinct.contains(peak) {
            distinct.push(*peak);
        }
    }
    assert!(
        (5..=15).contains(&high),
        "{high} higher pounces out of {} ({distinct:?})",
        peaks.len()
    );
}

#[test]
fn a_high_dot_within_reach_a_big_leap_toward_it_and_a_catch() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(600.0), Some(250.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    let leaps = of(&commands, "leap");
    assert!(!leaps.is_empty(), "it leaps");
    let leap = leaps[leaps.len() - 1];
    assert!(
        (number(leap, "peak") - 250.0).abs() <= 10.0
            && (number(leap, "x") - 600.0).abs() < 12.0
            && leap["y"] == 0,
        "{leap}"
    );
    assert_eq!(director.catches(), 1);
}

#[test]
fn a_dot_too_high_in_the_middle_it_watches_it_and_tries_its_luck() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(650.0), Some(590.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 8000.0);
    assert!(
        poses(&commands).contains(&"curious"),
        "{}",
        poses(&commands).join(",")
    );
    let leaps = of(&commands, "leap");
    assert!(
        !leaps.is_empty() && leaps.iter().all(|leap| leap["y"] == 0),
        "{}",
        json!(leaps)
    );
    assert_eq!(director.catches(), 0, "it does not reach the dot");
    assert_eq!(
        of(&commands, "climb"),
        Vec::<&Value>::new(),
        "far from the edges, it does not climb"
    );
}

const CLIMB_LIMIT: f64 = 130.0;

#[test]
fn a_very_high_dot_near_an_edge_it_climbs_a_little_then_slides_down_to_the_ground() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 6000.0);
    let moves = of(&commands, "move");
    assert_eq!(moves[0]["x"], field2().max, "it runs to the edge");
    assert_eq!(
        sides(&commands).into_iter().take(2).collect::<Vec<_>>(),
        [json!("right"), Value::Null],
        "hanging on, then it lets go"
    );
    let climbs = of(&commands, "climb");
    assert!(climbs.len() >= 2, "{}", json!(climbs));
    assert!(
        number(climbs[0], "y") > 0.0 && number(climbs[0], "y") <= CLIMB_LIMIT,
        "it climbs a little: {}",
        climbs[0]["y"]
    );
    let slide = climbs[1];
    assert!(
        slide["y"] == 0 && number(slide, "seconds") >= 0.3,
        "then it slides down to the ground: {slide}"
    );
    assert_eq!(director.catches(), 0, "it does not catch it");
}

#[test]
fn it_slides_without_taking_steps_then_tries_again_a_little_later() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 14000.0);
    let slide_at = commands
        .iter()
        .position(|command| command["type"] == "climb" && command["y"] == 0);
    assert!(slide_at.is_some_and(|at| at > 0), "a slide");
    let before: Vec<&Value> = commands[..slide_at.unwrap()]
        .iter()
        .filter(|command| {
            (command["type"] == "play" || command["type"] == "stop") && command["name"] == "walk"
        })
        .collect();
    assert_eq!(
        before.last().and_then(|command| command["type"].as_str()),
        Some("stop"),
        "its legs stop before sliding"
    );
    let walls = sides(&commands);
    assert!(
        walls.iter().filter(|side| **side == "right").count() >= 2,
        "it tries its luck again: {}",
        json!(walls)
    );
    assert!(
        of(&commands, "climb")
            .iter()
            .all(|climb| number(climb, "y") <= CLIMB_LIMIT),
        "never higher than its limit"
    );
}

fn take(director: &mut Director, at: Option<f64>, out: &mut Vec<(Option<f64>, Value)>) {
    out.extend(drain(director).into_iter().map(|command| (at, command)));
}

fn timed(director: &mut Director, until: f64) -> Vec<(Option<f64>, Value)> {
    let mut out = Vec::new();
    take(director, None, &mut out);
    for _ in 0..20_000 {
        let Some(next) = director.next_deadline() else {
            break;
        };
        if next > until {
            break;
        }
        director.tick(next);
        take(director, Some(next), &mut out);
    }
    director.tick(until);
    take(director, Some(until), &mut out);
    out
}

#[test]
fn at_the_bottom_of_the_slide_it_gets_back_on_its_feet_before_moving_on() {
    let mut scout = started_high(&field2(), base());
    scout.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let end = timed(&mut scout, T0 + 6000.0)
        .into_iter()
        .find(|(_, command)| command["type"] == "wall" && command["side"].is_null())
        .and_then(|(at, _)| at);
    assert!(truthy(&json!(end)), "a slide all the way down");
    let end = end.unwrap();
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    advance(&mut director, end - 1.0);
    director.pointer(Some(500.0), Some(0.0), end - 1.0);
    let after = timed(&mut director, end + 1500.0);
    let walls: Vec<(Option<f64>, Value)> = after
        .iter()
        .filter(|(_, command)| command["type"] == "wall")
        .map(|(at, command)| (*at, command["side"].clone()))
        .collect();
    assert_eq!(
        walls,
        [(Some(end), Value::Null)],
        "it lets go of the wall at the same moment"
    );
    let run = after.iter().find(|(_, command)| {
        ["move", "leap", "climb"].contains(&command["type"].as_str().unwrap_or_default())
    });
    assert!(run.is_some(), "then it moves on");
    let (at, _) = run.unwrap();
    assert!(
        at.is_some_and(|at| at >= end + 250.0),
        "not before landing on its feet: {:?} ms",
        at.map(|at| at - end)
    );
}

#[test]
fn the_dot_moves_away_from_the_edge_it_comes_back_down() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let climbing = advance(&mut director, T0 + 3300.0);
    assert_eq!(sides(&climbing), [json!("right")], "it is on the wall");
    director.pointer(Some(700.0), Some(0.0), T0 + 3300.0);
    let commands = advance(&mut director, T0 + 3900.0);
    let leaps = of(&commands, "leap");
    assert!(!leaps.is_empty() && leaps[0]["y"] == 0, "{}", json!(leaps));
    assert_eq!(sides(&commands), [Value::Null]);
}

#[test]
fn end_of_game_while_climbing_it_is_on_the_ground_afterwards() {
    let mut director = started_high(&field2(), base());
    director.pointer(Some(1270.0), Some(500.0), T0 + 2000.0);
    let climbing = advance(&mut director, T0 + 3300.0);
    assert_eq!(sides(&climbing), [json!("right")], "it is on the wall");
    director.play(false, None, T0 + 3300.0);
    let commands = drain(&mut director);
    let leaps = of(&commands, "leap");
    assert!(leaps.len() == 1 && leaps[0]["y"] == 0, "{}", json!(leaps));
    assert_eq!(sides(&commands), [Value::Null]);
    let played = of(&commands, "played").first().copied();
    assert!(
        played.is_some_and(
            |played| number(played, "x") >= field2().min && number(played, "x") <= field2().max
        ),
        "{}",
        json!(played)
    );
    assert_eq!(
        of(&advance(&mut director, T0 + 20000.0), "climb"),
        Vec::<&Value>::new()
    );
}

#[test]
fn a_short_screen_caps_the_leaps() {
    let mut director = started_high(
        &Field {
            top: Some(300.0),
            ..field2()
        },
        base(),
    );
    director.pointer(Some(600.0), Some(290.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 9000.0);
    for leap in of(&commands, "leap") {
        assert!(
            number(leap, "peak") <= 300.0 && number(leap, "y") <= 300.0,
            "{leap}"
        );
    }
}

#[test]
fn across_the_whole_screen_the_cat_never_leaves_its_field_and_ends_on_the_ground() {
    let field = field2();
    let top = field.top.unwrap();
    let left = field.left.unwrap();
    let right = field.right.unwrap();
    let mut director = started_high(&field, base());
    let mut random = Lcg(777);
    let mut at = T0 + 1500.0;
    let mut commands = Vec::new();
    for _ in 0..300 {
        at += (random.next() * 900.0).floor() + 1.0;
        commands.extend(advance(&mut director, at));
        let x = (random.next() * 1300.0).floor();
        let x = if random.next() < 0.08 { None } else { Some(x) };
        director.pointer(x, Some((random.next() * 650.0).floor()), at);
        commands.extend(drain(&mut director));
        let next = director.next_deadline();
        assert!(next.is_none_or(|next| next > at), "deadline in the past");
    }
    director.play(false, None, at);
    commands.extend(drain(&mut director));
    let mut wall = Value::Null;
    let mut ended = false;
    for command in &commands {
        let kind = command["type"].as_str().unwrap_or("undefined");
        if kind == "played" {
            ended = true;
        } else if ended {
            assert!(
                !["leap", "climb", "move"].contains(&kind) || command["y"] == 0,
                "after the end: {command}"
            );
        }
        match kind {
            "leap" => {
                assert!(
                    number(command, "y") >= 0.0
                        && number(command, "y") <= top
                        && number(command, "peak") >= 0.0
                        && number(command, "peak") <= top,
                    "{command}"
                );
                assert!(
                    number(command, "x") >= left && number(command, "x") <= right,
                    "{command}"
                );
            }
            "climb" => {
                assert!(!wall.is_null(), "a climb happens while hanging on an edge");
                assert!(
                    number(command, "y") >= 0.0 && number(command, "y") <= top,
                    "{command}"
                );
            }
            "wall" => wall = command.get("side").cloned().unwrap_or_default(),
            "move" => {
                assert!(wall.is_null(), "no running on the wall: {command}");
                assert!(
                    number(command, "x") >= field.min && number(command, "x") <= field.max,
                    "{command}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(
        wall,
        Value::Null,
        "once the game is over, it is no longer on the wall"
    );
}

#[test]
fn on_the_wall_a_dot_too_high_can_no_longer_be_caught_even_on_a_short_screen() {
    let mut director = started_high(
        &Field {
            top: Some(470.0),
            ..field2()
        },
        base(),
    );
    director.pointer(Some(1270.0), Some(450.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 12000.0);
    assert_eq!(sides(&commands).first(), Some(&json!("right")));
    assert!(
        of(&commands, "climb")
            .iter()
            .all(|climb| number(climb, "y") <= CLIMB_LIMIT),
        "{}",
        json!(of(&commands, "climb"))
    );
    assert_eq!(
        director.catches(),
        0,
        "it does not climb high enough to catch it"
    );
}

fn steps() -> Field {
    Field {
        x: 300.0,
        min: 50.0,
        max: 1500.0,
        scale: 0.5,
        top: Some(700.0),
        left: Some(0.0),
        right: Some(1600.0),
        floors: vec![
            Floor {
                left: 0.0,
                right: 800.0,
                ground: 120.0,
                top: 700.0,
            },
            Floor {
                left: 800.0,
                right: 1600.0,
                ground: 0.0,
                top: 700.0,
            },
        ],
        yarn_points: None,
    }
}

fn steps_ground(x: f64) -> f64 {
    if x < 800.0 { 120.0 } else { 0.0 }
}

#[test]
fn a_step_down_is_crossed_with_a_leap() {
    let mut director = started_high(&steps(), base());
    director.pointer(Some(1300.0), Some(0.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 8000.0);
    let moves = of(&commands, "move");
    let leaps = of(&commands, "leap");
    assert!(
        moves.len() >= 2 && moves[0]["x"] == 800 && moves[0]["y"] == 120,
        "run to the edge: {}",
        json!(moves)
    );
    assert!(
        !leaps.is_empty() && leaps[0]["y"] == 0 && number(leaps[0], "x") > 800.0,
        "then a leap down: {}",
        json!(leaps)
    );
    assert!(
        moves
            .iter()
            .skip(1)
            .any(|movement| number(movement, "x") > 800.0 && movement["y"] == 0),
        "then the rest, down below: {}",
        json!(moves)
    );
}

#[test]
fn a_step_up_is_crossed_with_a_jump() {
    let mut director = started_high(
        &Field {
            x: 1300.0,
            ..steps()
        },
        base(),
    );
    director.pointer(Some(300.0), Some(120.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 8000.0);
    let moves = of(&commands, "move");
    let leaps = of(&commands, "leap");
    assert!(
        !moves.is_empty() && moves[0]["x"] == 800 && moves[0]["y"] == 0,
        "{}",
        json!(moves)
    );
    assert!(
        !leaps.is_empty()
            && leaps[0]["y"] == 120
            && number(leaps[0], "peak") > 0.0
            && number(leaps[0], "x") < 800.0,
        "{}",
        json!(leaps)
    );
}

#[test]
fn the_dot_on_the_other_screen_is_caught() {
    let mut director = started_high(&steps(), base());
    director.pointer(Some(1300.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 12000.0);
    assert!(director.catches() >= 1, "catches: {}", director.catches());
}

#[test]
fn it_climbs_a_little_at_the_outer_edge_from_its_local_ground() {
    let mut director = started_high(&steps(), base());
    director.pointer(Some(1590.0), Some(690.0), T0 + 2000.0);
    let commands = advance(&mut director, T0 + 15000.0);
    assert_eq!(sides(&commands).first(), Some(&json!("right")));
    let climbs = of(&commands, "climb");
    assert!(
        !climbs.is_empty()
            && climbs
                .iter()
                .all(|climb| number(climb, "y") >= 0.0 && number(climb, "y") <= CLIMB_LIMIT),
        "{}",
        json!(climbs)
    );
}

#[test]
fn end_of_game_played_x_is_on_the_segment_where_it_ended_and_it_does_not_fall_from_a_high_step() {
    let mut resting = started_high(&steps(), base());
    resting.play(false, None, T0 + 2000.0);
    let still = drain(&mut resting);
    assert_eq!(
        of(&still, "leap"),
        Vec::<&Value>::new(),
        "on the high ground, at rest: no fall"
    );
    assert_eq!(of(&still, "played")[0]["x"], 300);
    let mut director = started_high(&steps(), base());
    director.pointer(Some(1300.0), Some(0.0), T0 + 2000.0);
    advance(&mut director, T0 + 9000.0);
    director.play(false, None, T0 + 9000.0);
    let commands = drain(&mut director);
    let played = of(&commands, "played")[0];
    assert!(
        number(played, "x") > 800.0 && number(played, "x") <= 1500.0,
        "{played}"
    );
}

#[test]
fn on_two_screens_the_cat_stays_between_its_ground_and_its_ceiling() {
    let field = steps();
    let mut director = started_high(&field, base());
    let mut random = Lcg(4242);
    let mut at = T0 + 1500.0;
    let mut commands = Vec::new();
    for _ in 0..300 {
        at += (random.next() * 900.0).floor() + 1.0;
        commands.extend(advance(&mut director, at));
        let x = if random.next() < 0.08 {
            None
        } else {
            Some((random.next() * 1600.0).floor())
        };
        director.pointer(x, Some((random.next() * 720.0).floor()), at);
        commands.extend(drain(&mut director));
    }
    director.play(false, None, at);
    commands.extend(drain(&mut director));
    for command in &commands {
        match command["type"].as_str() {
            Some("move") => assert!(
                command["y"] == 120 || command["y"] == 0,
                "a run is on the ground: {command}"
            ),
            Some("leap") => assert_eq!(
                command["y"],
                steps_ground(number(command, "x")),
                "a leap lands on the ground: {command}"
            ),
            Some("climb") => assert!(
                number(command, "y") >= 0.0 && number(command, "y") <= 700.0,
                "{command}"
            ),
            _ => {}
        }
    }
    let played = of(&commands, "played");
    assert_eq!(played.len(), 1);
    assert!(number(played[0], "x") >= field.min && number(played[0], "x") <= field.max);
}
