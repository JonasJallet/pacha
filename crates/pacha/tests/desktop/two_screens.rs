use std::time::Instant;

use serde_json::json;

use crate::cat::{Cat, numbers};
use crate::clock::{pause, wait};
use crate::hand::Button;
use crate::measure::processor;
use crate::rect::{Rect, UNDER_THE_SCREENS, usual_corner};
use crate::scene::Scene;

const NEAR_THE_FLOOR: f64 = 30.0;

struct Pair {
    first: Rect,
    second: Rect,
    name: String,
}

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    let pair = sees_both(scene);
    lives_on_the_other(scene, &pair);
    loses_an_unknown_home(scene, &pair);
    scene.write_prefs(&json!({}));
    hunts_across(scene, &pair);
    scene.write_prefs(&json!({}));
    is_carried(scene, &pair);
}

pub(crate) fn name_of(cat: &Cat, screen: &Rect) -> Option<String> {
    let place = format!(
        " {}x{}+{}+{}",
        screen.width, screen.height, screen.x, screen.y
    );
    let line = cat.lines(&place).pop()?;
    let line = line.split_once("screen ")?.1;
    Some(line.split(' ').next()?.to_owned())
}

fn sees_both(scene: &Scene) -> Pair {
    let screens = scene.desk.screens();
    let [first, second] = screens[..] else {
        panic!("two screens, not {screens:?}");
    };
    let cat = scene.launch("cat-1");
    scene.settled();
    let names = [first, second].map(|screen| name_of(&cat, &screen));
    let both = names.iter().all(Option::is_some);
    scene.check("both screens are seen", both, &names);
    let [_, name] = names;
    let name = name.expect("the name of the second screen");
    Pair {
        first,
        second,
        name,
    }
}

fn lives_on_the_other(scene: &Scene, pair: &Pair) {
    scene.write_prefs(&json!({"home": {"screen": pair.name, "fraction": 0.5}}));
    let _cat = scene.launch("cat-2");
    let place = scene.settled();
    scene.check(
        "a home on the second screen puts the cat there, on its floor",
        place.is_cat_inside(&pair.second) && place.bottom() == pair.second.bottom(),
        place,
    );
    scene.picture("home");
}

fn loses_an_unknown_home(scene: &Scene, pair: &Pair) {
    let unknown = json!({"home": {"screen": "UNPLUGGED", "fraction": 0.2}});
    scene.write_prefs(&unknown);
    let _cat = scene.launch("cat-3");
    let place = scene.settled();
    let first = &pair.first;
    let corner = place.right() == usual_corner(first.right());
    scene.check(
        "a home on an unknown screen puts it in its corner of the primary one",
        corner && place.bottom() == first.bottom(),
        place,
    );
    let kept = scene.prefs()["home"]["screen"] == "UNPLUGGED";
    scene.check("and this home is not forgotten", kept, scene.prefs());
}

fn hunts_across(scene: &Scene, pair: &Pair) {
    let (first, second) = (&pair.first, &pair.second);
    let hand = &scene.hand;
    let cat = scene.launch("cat-laser");
    let before = scene.settled();
    pause(1500);
    let here = (300.0, f64::from(first.bottom()) - NEAR_THE_FLOOR);
    let there = (
        f64::from(second.x) + 600.0,
        f64::from(second.bottom()) - NEAR_THE_FLOOR,
    );
    hand.move_to(here, 60);
    scene.run(&["play"]);
    let covers = || {
        let place = scene.cat_place();
        place.x <= first.x && place.right() >= second.right()
    };
    let covered = wait(6000, covers);
    let is = "during a game, the window covers both screens";
    scene.check(is, covered, scene.cat_place());
    let place = scene.cat_place();
    let lowest = first.bottom().max(second.bottom());
    let is = "it goes past them, so that the desktop keeps its bar";
    scene.check(is, place.bottom() == lowest + UNDER_THE_SCREENS, place);

    let (spent, start) = (processor(cat.pid()), Instant::now());
    hand.glide(there, 40.0, 30);
    let ends = |verb: &str, lands: &dyn Fn(&[f64]) -> bool| {
        cat.lines(verb).iter().any(|line| {
            let found = numbers(line.split_once(verb).unwrap().1);
            found.len() > 3 && lands(&found)
        })
    };
    let edge = f64::from(second.x);
    let leaps = |path: &[f64]| path[1] > 0.0 && path[3] == 0.0;
    let runs = |path: &[f64]| path[1] == 0.0 && path[2] > edge && path[3] == 0.0;
    let crossed = wait(10_000, || {
        ends("game: leaps from ", &leaps) && ends("game: runs from ", &runs)
    });
    pause(3000);
    scene.check(
        "a dot on the other screen makes the cat cross, leaping at the step",
        crossed,
        cat.lines("game: "),
    );
    scene.picture("laser");
    for _ in 0..2 {
        hand.glide((900.0, here.1), 40.0, 30);
        hand.glide(there, 40.0, 30);
    }
    let spent = processor(cat.pid()) - spent;
    let share = spent as f64 / start.elapsed().as_secs_f64();
    scene.note("share of a core during a game on two screens (%)", share);
    let is = "a game on two screens uses at most 60 % of a core";
    scene.check(is, share <= 60.0, share);

    hand.tap(Button::Primary, 60);
    wait(5000, || !covers());
    let kept = wait(4000, || {
        scene.prefs()["home"]["screen"] == pair.name.as_str()
    });
    scene.check(
        "once the game is over, its home is on the second screen",
        kept,
        scene.prefs(),
    );
    let after = scene.settled();
    scene.check(
        "and its window has its size back there",
        after.size() == before.size() && after.is_cat_inside(second),
        after,
    );
}

fn is_carried(scene: &Scene, pair: &Pair) {
    let second = &pair.second;
    let hand = &scene.hand;
    let cat = scene.launch("cat-carry");
    let start = scene.settled();
    pause(1500);
    let grip = start.at(0.42, 0.7);
    hand.move_to(grip, 200);
    hand.tap(Button::Primary, 60);
    let opened = wait(4000, || scene.board_is_open(&cat));
    scene.check("a short click still opens the board", opened, ());
    hand.tap(Button::Primary, 60);
    pause(800);

    hand.move_to(grip, 200);
    hand.tap(Button::Primary, 700);
    wait(4000, || cat.count("carry: landed") >= 1);
    let still = scene.settled();
    scene.check(
        "taken then put back without a move, it finds its place again",
        still.is_near(&start, 2),
        (start, still),
    );
    let home = scene.prefs()["home"].clone();
    scene.check("and its home does not change", home.is_null(), home);

    pause(800);
    scene.run(&["test"]);
    let shown = wait(4000, || scene.has_panel());
    hand.move_to(grip, 200);
    hand.hold(Button::Primary, true);
    let taken = wait(3000, || cat.count("carry: picked up") >= 2);
    scene.check("a press that lasts takes the cat", taken, cat.lines("carry"));
    let closed = wait(1000, || cat.says("cursor: grabbing"));
    scene.check("the pointer is a closed hand", closed, ());
    let hidden = wait(1000, || !scene.has_panel());
    let is = "the bubble hides while the cat is carried";
    scene.check(is, shown && hidden, (shown, hidden));
    let aloft = (second.middle().0, f64::from(second.y) + 200.0);
    for step in 1..=20 {
        let share = f64::from(step) / 20.0;
        let x = grip.0 + (aloft.0 - grip.0) * share;
        hand.move_to((x, grip.1 + (aloft.1 - grip.1) * share), 40);
    }
    scene.picture("carried");
    hand.hold(Button::Primary, false);
    wait(4000, || cat.count("carry: landed") >= 2);
    let landed = scene.settled();
    scene.check(
        "let go in the air over the second screen, it falls on its floor",
        landed.is_cat_inside(second) && landed.bottom() == second.bottom(),
        landed,
    );
    let kept = wait(2000, || {
        scene.prefs()["home"]["screen"] == pair.name.as_str()
    });
    scene.check("its home is on the second screen", kept, scene.prefs());
    let back = wait(3000, || scene.has_panel());
    scene.check("the bubble comes back afterwards", back, ());
    scene.picture("put-down");
    pause(1500);
    cat.stop();

    let _cat = scene.launch("cat-again");
    let again = scene.settled();
    scene.check(
        "started again, it is where it was put down",
        again.is_near(&landed, 2),
        (landed, again),
    );
}
