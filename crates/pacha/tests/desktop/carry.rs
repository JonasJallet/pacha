use serde_json::json;

use crate::clock::pause;
use crate::film::{film, never_doubled};
use crate::hand::Button;
use crate::rect::{Rect, beside};
use crate::scene::Scene;

const DOT: i32 = 40;
const REST: u64 = 0;
const AWAY: (f64, f64) = (5.0, 5.0);

fn is_cat(shape: &Rect) -> bool {
    shape.width > DOT || shape.height > DOT
}

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    scene.write_prefs(&json!({"hookupAsked": true}));
    scene.hand.move_to(AWAY, 200);
    scene.picture("background");
    let cat = scene.launch_greeted("cat");
    scene.hand.move_to(AWAY, 200);
    scene.settled();
    pause(1500);
    for round in 0..4 {
        is_taken_and_dropped(scene, round);
    }
    for round in 0..2 {
        hunts(scene, round);
    }
    let drops = cat.count("carry: dropped");
    scene.check("the cat is dropped four times", drops == 4, drops);
    let games = [cat.count("game: started"), cat.count("game: over")];
    scene.check("the two games start and end", games == [2, 2], games);
    let stopped = cat.count("is not the play strip");
    scene.check("no game stops for want of its strip", stopped == 0, stopped);
}

fn is_taken_and_dropped(scene: &Scene, round: i32) {
    let hand = &scene.hand;
    let grip = scene.settled().at(0.42, 0.7);
    hand.move_to(grip, 300);
    let taking = film(scene, &format!("take-{round}"), None, REST);
    hand.hold(Button::Primary, true);
    pause(700);
    let way = if round % 2 == 0 { -12.0 } else { 12.0 };
    for step in 1..=10 {
        let step = f64::from(step);
        hand.move_to(beside(grip, (way * step, -8.0 * step)), 30);
    }
    pause(400);
    let label = format!("taking the cat, round {}", round + 1);
    never_doubled(scene, &label, &taking.stop(), is_cat);
    let dropping = film(scene, &format!("drop-{round}"), None, REST);
    hand.hold(Button::Primary, false);
    pause(1800);
    let label = format!("dropping it, round {}", round + 1);
    never_doubled(scene, &label, &dropping.stop(), is_cat);
    pause(800);
}

fn hunts(scene: &Scene, round: i32) {
    let hand = &scene.hand;
    let body = scene.settled().body();
    hand.move_to(body, 300);
    let hunting = film(scene, &format!("laser-{round}"), None, REST);
    hand.tap(Button::Middle, 60);
    pause(400);
    for step in 1..=12 {
        let across = -400.0 + 25.0 * f64::from(step);
        hand.move_to(beside(body, (across, -250.0)), 50);
    }
    pause(400);
    let label = format!("starting a laser game, round {}", round + 1);
    never_doubled(scene, &label, &hunting.stop(), is_cat);
    let ending = film(scene, &format!("end-{round}"), None, REST);
    hand.tap(Button::Primary, 60);
    pause(1500);
    let label = format!("ending it, round {}", round + 1);
    never_doubled(scene, &label, &ending.stop(), is_cat);
    pause(800);
}
