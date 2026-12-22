use super::{CLIMB_LIMIT, base, sides, started_high, steps};
use crate::director::{Lcg, T0, advance, drain, number, of};
use pacha_core::director::Field;
use serde_json::{Value, json};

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
