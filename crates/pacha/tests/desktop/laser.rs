use std::time::Instant;

use serde_json::json;

use crate::cat::{Cat, numbers};
use crate::clock::{pause, wait};
use crate::hand::Button;
use crate::measure::{private_memory, processor, spent_since, threads};
use crate::rect::{Rect, UNDER_THE_SCREENS, beside, corner_edge, usual_corner, usual_size, window_size};
use crate::scene::Scene;

const UNIT: f64 = 130.0 / 300.0;
const REACH: f64 = 100.0;
const LEFT: f64 = 300.0;
const RIGHT: f64 = 760.0;
const FAR: f64 = 900.0;

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    let cat = scene.launch("cat");
    wait(5000, || scene.cat_place().size() == usual_size());
    pause(1500);
    let place = scene.cat_place();
    let edge = usual_corner(scene.desk.screens()[0].right());
    scene.check("it starts in its corner", place.right() == edge, place);
    let after = hunts(scene, &cat);
    cat.stop();
    let cat = scene.launch("cat-again");
    pause(1200);
    let again = scene.cat_place();
    let same = (again.x - after.x).abs() <= 2;
    scene.check("started again, it is where the game left it", same, (after, again));
    let corner = goes_home(scene, edge);
    changes_size_in_a_game(scene, &cat);
    stops_when_nobody_plays(scene, corner);
    climbs(scene, &cat);
    let errors = cat.errors();
    scene.check("no error in the cat's trace", errors.is_empty(), errors);
}

fn covers(scene: &Scene) -> bool {
    let area = scene.desk.work_area();
    let height = area.height + UNDER_THE_SCREENS;
    scene.desk.cat().map(|cat| cat.place) == Some(Rect { height, ..area })
}

fn is_put_away(scene: &Scene) -> bool {
    scene.cat_place().size() == usual_size()
}

fn starts(scene: &Scene) -> bool {
    let area = scene.desk.work_area();
    scene.hand.move_to((640.0, f64::from(area.y - 5).max(1.0)), 60);
    let taken = scene.run(&["play"]).code == Some(0);
    taken && wait(5000, || covers(scene))
}

fn moves_to(cat: &Cat, verb: &str, wanted: f64) -> bool {
    let moves = cat.lines(verb);
    moves.iter().any(|line| {
        let found = numbers(line.split_once(verb).unwrap().1);
        found.len() > 3 && (found[2] - wanted).abs() < 0.5 && found[3] == 0.0
    })
}

fn hunts(scene: &Scene, cat: &Cat) -> Rect {
    let (desk, hand) = (&scene.desk, &scene.hand);
    let ground = f64::from(desk.work_area().bottom());
    let y = ground - 30.0;
    let is = "\"pacha play\" gives the cat the whole work area";
    scene.check(is, starts(scene), scene.cat_place());
    let window = desk.cat().unwrap().window;
    scene.check("without the keyboard", !desk.has_keyboard(window), ());
    let dock = desk.has(window, "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DOCK");
    scene.check("still a dock for the desktop, in front of the windows", dock, ());
    pause(400);
    scene.picture("1-standing");

    hand.move_to((FAR, y), 60);
    hand.glide((LEFT, y), 40.0, 30);
    pause(700);
    scene.picture("2-run");
    let pounced = wait(8000, || moves_to(cat, "game: leaps from ", LEFT));
    let near = (LEFT + (REACH * UNIT).round()).round();
    let stopped = moves_to(cat, "game: runs from ", near);
    let is = "it runs to stop within paw reach of the dot";
    scene.check(is, stopped, cat.lines("game: "));
    scene.check("then it pounces on the dot", pounced, cat.lines("game: "));
    pause(900);
    scene.picture("3-catch");
    hand.glide((RIGHT, y), 40.0, 30);
    let again = wait(8000, || moves_to(cat, "game: leaps from ", RIGHT));
    let is = "the dot moves away, it turns, chases it and pounces again";
    scene.check(is, again, cat.lines("game: "));
    pause(900);
    scene.picture("4-turned");

    hand.click((RIGHT, y));
    let mark = cat.mark();
    let away = wait(5000, || is_put_away(scene));
    pause(600);
    let after = scene.cat_place();
    scene.check(
        "once the game is over, the window takes its size back",
        away && f64::from(after.bottom()) == ground,
        after,
    );
    let middle = after.middle().0;
    let stays = (middle - RIGHT).abs() <= 6.0;
    scene.check("the cat stays where the game took it", stays, middle);
    let counted = cat.says("game: over, 2 catch(es)");
    scene.check("the end of the game tells its catches", counted, ());
    pause(2500);
    let silent = !cat.since(mark).contains("showBubble");
    scene.check("once the game is over, it says nothing", silent, ());
    let fraction = || scene.prefs()["home"]["fraction"].as_f64();
    let kept = wait(3000, || fraction().is_some_and(|at| (0.3..0.8).contains(&at)));
    scene.check(
        "its home is remembered, with its screen",
        kept && scene.prefs()["home"]["screen"].is_string(),
        scene.prefs(),
    );
    after
}

fn goes_home(scene: &Scene, edge: i32) -> Rect {
    let taken = scene.run(&["home"]).code == Some(0);
    let back = wait(4000, || scene.cat_place().right() == edge);
    let place = scene.cat_place();
    let is = "\"pacha home\" takes it back to its corner";
    scene.check(is, taken && back, place);
    let forgotten = wait(2000, || scene.prefs()["home"].is_null());
    scene.check("and its home is forgotten", forgotten, scene.prefs());
    place
}

fn changes_size_in_a_game(scene: &Scene, cat: &Cat) {
    let screen = scene.desk.screens()[0];
    let ground = scene.desk.work_area().bottom();
    starts(scene);
    scene.settings(&json!({"life": "frozen", "height": 200}));
    let sized = wait(5000, || scene.cat_place().size() == window_size(200));
    pause(500);
    let place = scene.cat_place();
    let edge = corner_edge(screen.right(), 48, 200);
    scene.check(
        "a new height during a game puts it away, the cat sits in its corner",
        sized && place.bottom() == ground && place.right() == edge,
        place,
    );
    let ends = cat.count("game: over");
    scene.check("the game is really over", ends == 1, ends);

    let mark = cat.mark();
    scene.settings(&json!({"life": "frozen"}));
    wait(5000, || is_put_away(scene));
    pause(500);
    let trace = cat.since(mark);
    let placed: Vec<Vec<f64>> = trace
        .lines()
        .filter(|line| line.contains(" placed at "))
        .map(|line| numbers(line.split_once("window ").unwrap().1))
        .collect();
    let corner = f64::from(usual_corner(screen.right()));
    let stays = placed.iter().all(|place| place[0] + place[2] == corner);
    scene.check(
        "while it shrinks, the window never leaves its corner",
        !placed.is_empty() && stays,
        placed,
    );
}

fn stops_when_nobody_plays(scene: &Scene, corner: Rect) {
    scene.settings(&json!({"life": "frozen", "playIdleStopMs": 1500}));
    pause(1200);
    scene.check("a second game starts", starts(scene), scene.cat_place());
    let over = wait(6000, || is_put_away(scene));
    let back = wait(3000, || scene.cat_place().is_near(&corner, 2));
    scene.check(
        "nobody plays: the game stops by itself, the cat did not move",
        over && back,
        scene.cat_place(),
    );
    scene.settings(&json!({"life": "frozen"}));
    pause(1200);
}

fn climbs(scene: &Scene, cat: &Cat) {
    let hand = &scene.hand;
    let area = scene.desk.work_area();
    let ground = f64::from(area.bottom());
    let pid = cat.pid();
    let memory = private_memory(pid);
    starts(scene);
    let (before, by_thread) = (processor(pid), threads(pid));
    let start = Instant::now();
    hand.move_to((FAR, ground - 30.0), 30);
    for _ in 0..3 {
        hand.glide((LEFT, ground - 30.0), 40.0, 30);
        hand.glide((FAR, ground - 30.0), 40.0, 30);
    }
    let spent = processor(pid) - before;
    let share = spent as f64 / start.elapsed().as_secs_f64();
    let by_thread = spent_since(&by_thread, pid);
    scene.note("hundredths of a second spent, by thread", by_thread);
    scene.note("share of a core during a run (%)", share);
    scene.check("a run uses at most 35 % of a core", share <= 35.0, share);

    let high = (
        f64::from(area.right()) - 20.0,
        ground - f64::from(area.height) * 0.75,
    );
    hand.glide(high, 40.0, 30);
    let climbed = wait(10_000, || {
        cat.says("game: wall \"right\"") && cat.says("game: climbs")
    });
    scene.check(
        "a high dot near the right edge makes the cat climb",
        climbed,
        cat.lines("game: "),
    );
    pause(1500);
    scene.picture("5-climb");
    hand.move_to(high, 120);
    hand.hold(Button::Primary, true);
    for step in 1..=4 {
        let step = f64::from(step);
        hand.move_to(beside(high, (step * -10.0, step * 3.0)), 25);
    }
    hand.hold(Button::Primary, false);
    let away = wait(5000, || is_put_away(scene));
    pause(800);
    let landed = scene.cat_place();
    scene.check(
        "a click on the move during the climb puts it back on the ground",
        away && landed.bottom() == area.bottom() && cat.says("game: wall null"),
        landed,
    );
    scene.picture("6-on-the-ground");
    let more = private_memory(pid).saturating_sub(memory);
    scene.check("the memory comes back within 5 MB", more < 5 * 1024, more);
}
