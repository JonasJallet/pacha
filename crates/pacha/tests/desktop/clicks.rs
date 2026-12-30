use std::time::Instant;

use pacha_puppet::tiny_skia::Pixmap;
use serde_json::json;

use crate::cat::Cat;
use crate::clock::{pause, wait};
use crate::film::{Frame, dots_apart, film};
use crate::hand::Button;
use crate::rect::Point;
use crate::scene::Scene;

const PROMPT: u128 = 600;
const OVER_THE_CAT: i32 = 60;
const EVERYWHERE: [Point; 3] = [(900.0, 1150.0), (100.0, 600.0), (1800.0, 100.0)];

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    scene.write_prefs(&json!({"hookupAsked": true}));
    let cat = scene.launch_greeted("cat");
    pause(500);
    shows_its_board_whole(scene, &cat);
    for round in ["first", "second"] {
        scene.open_board(&cat);
        let laser = scene.need_spot(&cat, "Laser");
        let label = format!("{round} game from the board");
        plays(scene, &cat, &label, Button::Primary, laser);
    }
    let body = scene.cat_place().body();
    plays(scene, &cat, "game from a middle click", Button::Middle, body);
    let errors = cat.errors();
    scene.check("no error in the cat's trace", errors.is_empty(), errors);
}

fn shows_its_board_whole(scene: &Scene, cat: &Cat) {
    scene.open_board(cat);
    let mut area = scene.desk.panel().unwrap().place;
    area.height -= OVER_THE_CAT;
    let mut seen = Vec::new();
    let mut wrong = Vec::new();
    for round in 0..3 {
        scene.close_panel(cat);
        pause(600);
        let film = film(scene, &format!("board-{round}"), Some(area), 0);
        pause(100);
        scene.hand.click(scene.cat_place().body());
        wait(3000, || scene.board_is_open(cat));
        pause(700);
        let frames = film.stop();
        let load = |frame: &Frame| Pixmap::load_png(&frame.file).unwrap();
        let (without, with) = (load(&frames[0]), load(frames.last().unwrap()));
        let whole = dots_apart(&without, &with);
        let shown = frames.iter().map(|frame| dots_apart(&without, &load(frame)));
        for (frame, shown) in frames.iter().zip(shown) {
            let missing = dots_apart(&with, &load(frame));
            if shown * 50 > whole && missing * 50 > whole {
                wrong.push((frame.file.clone(), shown, missing, whole));
            }
        }
        seen.push((frames.len(), whole));
    }
    scene.note("frames of each board, and its dots", &seen);
    let high = |(frames, whole): &(usize, usize)| *frames > 20 && *whole > 10_000;
    let is = "the board was seen each time";
    scene.check(is, seen.iter().all(high), &seen);
    let is = "the board only shows whole, at its size and in its place";
    scene.check(is, wrong.is_empty(), wrong);
    let mut cleared = cat.lines("transparent background: window ");
    cleared.sort();
    cleared.dedup();
    scene.check(
        "the cat and each board have a transparent background",
        cleared.len() >= 5,
        cleared,
    );
}

fn plays(scene: &Scene, cat: &Cat, label: &str, button: Button, at: Point) {
    let hand = &scene.hand;
    let mark = cat.mark();
    hand.move_to(at, 180);
    hand.tap(button, 70);
    let clicked = Instant::now();
    let started = wait(3000, || cat.since(mark).contains("game: started"));
    let after = clicked.elapsed().as_millis();
    let is = format!("{label}: it starts at once");
    scene.check(&is, started && after <= PROMPT, after);
    pause(800);
    let window = scene.desk.cat().unwrap().window;
    let taken = EVERYWHERE.map(|at| scene.desk.receiver(at) == Some(window));
    let is = format!("{label}: the whole strip receives the mouse");
    scene.check(&is, taken == [true; 3], taken);
    hand.click(EVERYWHERE[0]);
    let over = wait(5000, || scene.cat_place().width < 600);
    scene.check(&format!("{label}: a click ends it"), over, ());
    pause(1200);
}
