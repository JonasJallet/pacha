use std::fs;

use serde_json::{Value, json};

use crate::clock::{need, pause};
use crate::film::film;
use crate::rect::beside;
use crate::scene::{FIRST, Scene};

const REST: u64 = 22;
const ASIDE: (f64, f64) = (900.0, 330.0);

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"settleMs": 200, "gapMs": 400, "dozeMs": 3500}));
    scene.write_prefs(&json!({"closeMs": 60_000}));
    let cat = scene.launch("cat");
    let place = scene.cat_place();
    let frames = film(scene, "image", None, REST);
    need(8000, "the welcome bubble", || scene.has_panel());
    pause(2600);
    scene.close_panel(&cat);
    pause(1200);

    let prompt = json!({"prompt": "x", "session_title": "Invoice migration"});
    scene.tell("UserPromptSubmit", FIRST, prompt);
    pause(3200);
    let _question = scene.ask(FIRST, "Bash", &json!({"command": "npm run build"}));
    need(8000, "the permission bubble", || scene.has_panel());
    pause(3400);
    scene.click_on(&cat, "Vu");
    pause(1800);
    let message = "The invoices are migrated.\n\nAll 212 tests pass.";
    scene.tell("Stop", FIRST, json!({"last_assistant_message": message}));
    need(8000, "the end of turn bubble", || scene.has_panel());
    pause(3600);
    scene.close_panel(&cat);
    pause(1500);

    for step in 0..16 {
        let side = if step % 2 == 0 { -22.0 } else { 22.0 };
        scene.hand.move_to(beside(place.at(0.5, 0.55), (side, 0.0)), 70);
    }
    pause(2600);
    hunts(scene);
    scene.run(&["home"]);
    pause(9500);

    let frames: Vec<Value> = frames
        .stop()
        .iter()
        .map(|frame| json!({"name": frame.file.file_stem().unwrap().to_str(), "at": frame.at as u64}))
        .collect();
    let list = Value::from(frames.clone()).to_string();
    fs::write(scene.out.join("frames.json"), list).unwrap();
    scene.check("the program is filmed", frames.len() > 100, frames.len());
}

fn hunts(scene: &Scene) {
    let hand = &scene.hand;
    let area = scene.desk.work_area();
    let ground = f64::from(area.bottom()) - 30.0;
    hand.move_to((640.0, f64::from(area.y - 5).max(1.0)), 100);
    scene.run(&["play"]);
    need(5000, "the game", || scene.cat_place().height > 400);
    pause(500);
    hand.move_to((1000.0, ground), 34);
    let corner = (f64::from(area.right()) - 20.0, f64::from(area.y) + 120.0);
    for (to, rest) in [
        ((640.0, ground), 3300),
        ((1020.0, ground), 3000),
        ((620.0, ground - 280.0), 5500),
        ((760.0, ground - 150.0), 3200),
        (corner, 6000),
    ] {
        hand.glide(to, 22.0, 34);
        pause(rest);
    }
    hand.click(corner);
    pause(1500);
    hand.move_to(ASIDE, 800);
}
