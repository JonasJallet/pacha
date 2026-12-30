use std::time::Instant;

use serde_json::json;

use crate::cat::Cat;
use crate::clock::{pause, wait};
use crate::desktop::Desktop;
use crate::film::Recorder;
use crate::rect::{Rect, usual_corner};
use crate::scene::Scene;
use crate::screens::Screens;
use crate::two_screens::name_of;

pub(crate) fn play(scene: &Scene) {
    let [first, second] = scene.desk.screens()[..] else {
        panic!("two screens");
    };
    scene.settings(&json!({"life": "frozen"}));
    let cat = scene.launch("cat-names");
    scene.settled();
    let name = name_of(&cat, &second).expect("the second screen");
    cat.stop();
    scene.write_prefs(&json!({
        "home": {"screen": name, "fraction": 0.9},
        "hookupAsked": true,
    }));
    let cat = scene.launch("cat");
    let start = scene.settled();
    let there = start.is_cat_inside(&second);
    scene.check("the cat starts on the second screen", there, start);
    pause(1500);
    let mut screens = Screens::new();
    comes_back(scene, &cat, &mut screens, [first, second], &name);
    leaves_its_yarn(scene, &cat, &mut screens, first);
}

fn comes_back(
    scene: &Scene,
    cat: &Cat,
    screens: &mut Screens,
    [first, second]: [Rect; 2],
    name: &str,
) {
    let mark = cat.mark();
    screens.keep_the_first();
    let alone = wait(5000, || scene.desk.screens().len() == 1);
    assert!(alone, "the second screen is off");
    let moved = wait(10_000, || {
        let place = scene.cat_place();
        place.right() == usual_corner(first.right()) && place.bottom() == first.bottom()
    });
    scene.check(
        "the second screen is off, the cat sits in its corner of the first one",
        moved,
        scene.cat_place(),
    );
    scene.picture("off");
    let trace = cat.since(mark);
    let sees = |screen: &Rect| trace.contains(&format!("{}x{}", screen.width, screen.height));
    let is = "it only sees the screen that is left";
    scene.check(is, sees(&first) && !sees(&second), cat.lines("screen "));
    let kept = scene.prefs()["home"]["screen"] == name;
    let is = "its home on the second screen is not forgotten";
    scene.check(is, kept, scene.prefs());

    screens.give_back();
    wait(5000, || scene.desk.screens().len() == 2);
    let back = wait(10_000, || scene.cat_place().is_cat_inside(&second));
    let is = "the second screen is back, the cat returns to it";
    scene.check(is, back, scene.cat_place());
    pause(500);
}

fn leaves_its_yarn(scene: &Scene, cat: &Cat, screens: &mut Screens, first: Rect) {
    let mark = cat.mark();
    scene.run(&["yarn"]);
    let started = wait(5000, || cat.since(mark).contains("yarn: started"));
    scene.check("a yarn game starts on the two screens", started, ());
    pause(1500);
    let desk = Desktop::open(&scene.display);
    let mut since: Option<Instant> = None;
    let watch = Recorder::start(4, move || {
        if since.is_none() && desk.screens().len() == 1 {
            since = Some(Instant::now());
        }
        let after = since?.elapsed().as_millis();
        let panes = desk.panes();
        let inside = panes.iter().all(|pane| first.holds(pane.place.middle()));
        Some((after, !panes.is_empty() && inside))
    });
    screens.keep_the_first();
    let ended = wait(6000, || {
        let trace = cat.since(mark);
        trace.contains("yarn: over") || trace.contains("yarn: the screens changed")
    });
    let is_alone = || {
        let panes = scene.desk.panes();
        panes.len() == 1 && panes[0].place.is_cat_inside(&first)
    };
    let alone = wait(8000, is_alone);
    pause(500);
    let seen: Vec<(u128, bool)> = watch.stop().into_iter().flatten().collect();
    let back = seen.iter().position(|(_, inside)| *inside);
    let within = back.is_some_and(|back| {
        let stays = seen[back..].iter().all(|(_, inside)| *inside);
        seen[back].0 <= 500 && stays
    });
    scene.check(
        "it is on the screen that is left within half a second, and stays there",
        within,
        back.map(|back| seen[back].0),
    );
    scene.picture("off-during-a-yarn-game");
    scene.check(
        "a screen that goes away ends the yarn game, only the cat is left",
        ended && alone,
        scene.desk.panes(),
    );
    screens.give_back();
    pause(500);
}
