use eframe::egui;

use crate::floor::{Area, terrain};
use crate::stage::games::{Yarn, offer_refused, stalled, yarn_look};
use crate::stage::input::ends_the_yarn_game;
use crate::stage::window::BELOW;
use crate::yarn::BALL_RADIUS;

#[test]
fn a_game_refused_by_the_brain_does_not_block_the_next_ones() {
    use serde_json::json;
    let accepted = [
        json!({"type": "pose", "name": "stand"}),
        json!({"type": "playing"}),
    ];
    assert!(!offer_refused(true, &accepted, "playing"));
    assert!(
        offer_refused(true, &[json!({"type": "pose", "name": "stand"})], "playing"),
        "no \"playing\": refused"
    );
    assert!(offer_refused(true, &[], "playing"));
    assert!(!offer_refused(false, &[], "playing"), "nothing was offered");
}

#[test]
fn a_yarn_game_refused_by_the_brain_does_not_block_the_next_ones() {
    use serde_json::json;
    let accepted = [
        json!({"type": "pose", "name": "stand"}),
        json!({"type": "yarnPlaying"}),
    ];
    assert!(!offer_refused(true, &accepted, "yarnPlaying"));
    assert!(
        offer_refused(true, &[json!({"type": "playing"})], "yarnPlaying"),
        "a laser answer is not a yarn answer"
    );
    assert!(offer_refused(true, &[], "yarnPlaying"));
    assert!(
        !offer_refused(false, &[], "yarnPlaying"),
        "nothing was offered"
    );
}

#[test]
fn where_the_whole_window_takes_clicks_a_click_beside_the_cat_ends_the_yarn_game() {
    assert!(
        ends_the_yarn_game(true, false, false),
        "no input shape: the click is the cat's"
    );
    assert!(
        !ends_the_yarn_game(true, false, true),
        "with an input shape, beside the cat is not the cat"
    );
    assert!(ends_the_yarn_game(true, true, true));
    assert!(!ends_the_yarn_game(false, true, false), "no click, no end");
}

#[test]
fn the_eyes_look_at_the_ball_during_a_yarn_game() {
    let look = yarn_look(
        egui::pos2(1500.0, 740.0),
        egui::pos2(1300.0, 600.0),
        egui::pos2(0.0, 0.0),
    );
    assert_eq!(look, egui::pos2(200.0, 140.0));
    let shifted = yarn_look(
        egui::pos2(1500.0, 740.0),
        egui::pos2(1300.0, 600.0),
        egui::pos2(4.0, 2.0),
    );
    assert_eq!(shifted, egui::pos2(204.0, 142.0));
}

#[test]
fn no_ball_is_shown_before_the_brain_throws_it() {
    let areas = vec![Area {
        name: "one".into(),
        left: 0.0,
        top: 0.0,
        width: 1920.0,
        height: 1080.0,
        primary: true,
    }];
    let strip = terrain(&areas).unwrap();
    let (left, floor) = (strip.left, strip.top + strip.base);
    let scale = 0.38;
    let mut yarn = Yarn::offered(strip, areas, 700.0, 0.0);
    assert_eq!(yarn.ball_center(None, 1.0, scale), None, "not thrown yet");
    yarn.roll(1.0, vec![]);
    yarn.roll(1.0, vec![(f64::NAN, 750.0, 0.0)]);
    assert_eq!(
        yarn.ball_center(None, 1.0, scale),
        None,
        "nothing to follow"
    );
    yarn.roll(1.0, vec![(0.0, 750.0, 0.0), (40.0, 760.0, 0.0)]);
    for (at, x) in [(1.0, 750.0), (1.04, 760.0)] {
        let center = yarn.ball_center(None, at, scale).expect("a thrown ball");
        let expected = egui::pos2(left + x, floor - (BELOW + BALL_RADIUS) * scale);
        assert!(center.distance(expected) < 1e-3, "{center:?} {expected:?}");
    }
    yarn.roll(2.0, vec![(0.0, 760.0, 0.0), (40.0, 750.0, 0.0)]);
    assert_eq!(yarn.ball.as_ref().map(|ball| ball.travel(3.0)), Some(0.0));
}

#[test]
fn a_game_whose_window_is_not_the_play_strip_stops() {
    assert!(
        stalled(true, false, false),
        "game, window not the strip, veil lifted"
    );
    assert!(
        !stalled(true, false, true),
        "under the veil, it is changing"
    );
    assert!(!stalled(true, true, false), "the strip: the game goes on");
    assert!(!stalled(false, false, false), "no game");
}
