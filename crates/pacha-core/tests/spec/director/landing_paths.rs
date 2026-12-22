use super::attitude_paths::sick;
use super::carry_paths::landing;
use super::numbers::ground_field;
use super::yarn_game::{flat, permission};
use super::{T0, advance, drain, of, plays};
use pacha_core::director::Director;

type Interruption = (&'static str, fn(&mut Director));

fn landing_with(yarn: bool) -> Director {
    let mut director = landing();
    if yarn {
        director.yarn(true, Some(&flat()), T0 + 2100.0);
    } else {
        let field = ground_field(700.0, 100.0, 1880.0);
        director.play(true, Some(&field), T0 + 2100.0);
        director.pointer(Some(1200.0), Some(0.0), T0 + 2110.0);
    }
    director.drain();
    director
}

#[test]
fn a_game_waiting_for_the_landing_ends_at_once_for_a_bubble_a_carry_or_a_sickness() {
    let interruptions: [Interruption; 3] = [
        ("bubble", |director| {
            director.bubble(&permission(), T0 + 2120.0);
        }),
        ("carry", |director| director.carry(true, T0 + 2120.0)),
        ("sick", |director| director.view(&sick(), T0 + 2120.0)),
    ];
    for (what, interrupt) in interruptions {
        for (yarn, over) in [(true, "yarnPlayed"), (false, "played")] {
            let mut director = landing_with(yarn);
            interrupt(&mut director);
            assert_eq!(of(&drain(&mut director), over).len(), 1, "{what} {over}");
            let after = advance(&mut director, T0 + 4000.0);
            assert_eq!(of(&after, "ball").len(), 0, "{what} {over}");
            assert_eq!(of(&after, "move").len(), 0, "{what} {over}");
            assert!(!plays(&after).contains(&"run"), "{what} {over}");
        }
    }
}
