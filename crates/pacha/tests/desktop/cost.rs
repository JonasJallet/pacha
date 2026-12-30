use std::fmt::Write;
use std::time::Instant;

use serde_json::json;

use crate::cat::Cat;
use crate::clock::{pause, wait};
use crate::hand::Button;
use crate::measure::{children, name_of, private_memory, processor, spent_since, threads};
use crate::rect::beside;
use crate::scene::{FIRST, Scene};

const MOVE: u64 = 30;
const LONG: u64 = 120;
const AWAY: (f64, f64) = (5.0, 5.0);

struct Meter<'a> {
    scene: &'a Scene,
    cat: &'a Cat,
    others: Vec<(&'static str, u32)>,
}

impl Meter<'_> {
    fn measure(&self, label: &str, situation: impl FnOnce()) {
        let pid = self.cat.pid();
        let (before, by_thread) = (processor(pid), threads(pid));
        let others: Vec<u64> = self.others.iter().map(|(_, pid)| processor(*pid)).collect();
        let start = Instant::now();
        situation();
        let seconds = start.elapsed().as_secs_f64();
        let share = |spent: u64| (spent as f64 / seconds * 10.0).round() / 10.0;
        let mut line = format!("{:.1} %", share(processor(pid) - before));
        for ((name, pid), before) in self.others.iter().zip(others) {
            write!(line, ", {name} {:.1} %", share(processor(*pid) - before)).unwrap();
        }
        let by_thread = spent_since(&by_thread, pid);
        let by_thread: Vec<_> = by_thread.into_iter().map(|(name, spent)| (name, share(spent))).collect();
        let memory = private_memory(pid) / 1024;
        self.scene.note(label, format!("{line}, {memory} MB, {by_thread:?}"));
    }

    fn seconds(&self, label: &str, seconds: u64) {
        self.measure(label, || pause(seconds * 1000));
    }
}

pub(crate) fn play(scene: &Scene) {
    let settings = json!({"dozeMs": 600_000, "yarnAwakeMs": 20_000});
    scene.settings(&settings);
    scene.write_prefs(&json!({"hookupAsked": true}));
    let cat = scene.launch_greeted("cat");
    scene.hand.move_to(AWAY, 200);
    pause(5000);
    let mut others = vec![("the Shell", scene.shell)];
    let mut windows = children(scene.shell);
    windows.retain(|pid| name_of(*pid) == "Xwayland");
    others.extend(windows.pop().map(|pid| ("Xwayland", pid)));
    let meter = Meter { scene, cat: &cat, others };

    meter.seconds("awake, 2 min", LONG);
    scene.tell("UserPromptSubmit", FIRST, json!({"prompt": "x"}));
    pause(2000);
    meter.seconds("a session at work, 2 min", LONG);
    scene.tell("Stop", FIRST, json!({}));
    pause(15_000);
    meter.seconds("a session between two turns, 2 min", LONG);
    scene.tell("SessionEnd", FIRST, json!({}));
    meter.measure("a bubble, 6 s", || {
        scene.run(&["test"]);
        pause(6000);
    });
    pause(6000);
    meter.measure("6 s of petting", || {
        for _ in 0..4 {
            scene.run(&["pet"]);
            pause(1500);
        }
    });
    pause(4000);
    hunts(scene, &meter);
    is_carried(scene, &meter);
    plays_with_yarn(scene, &meter);
    scene.settings(&json!({"dozeMs": 1000}));
    pause(15_000);
    meter.seconds("asleep, 2 min", LONG);
    let errors = cat.errors();
    scene.check("no error in the cat's trace", errors.is_empty(), errors);
}

fn hunts(scene: &Scene, meter: &Meter) {
    let screens = scene.desk.screens();
    let left = 200.0;
    let right = f64::from(screens.last().unwrap().right()) - 200.0;
    let floor = f64::from(scene.cat_place().bottom()) - 20.0;
    scene.hand.move_to((left, floor), 100);
    scene.run(&["play"]);
    pause(1500);
    meter.measure("a laser game, 12 s of running", || {
        let start = Instant::now();
        let (mut x, mut step) = (left, 40.0);
        while start.elapsed().as_secs() < 12 {
            if x + step > right || x + step < left {
                step = -step;
            }
            x += step;
            scene.hand.move_to((x, floor), MOVE);
        }
    });
    scene.hand.tap(Button::Primary, 80);
    pause(3000);
}

fn is_carried(scene: &Scene, meter: &Meter) {
    let hand = &scene.hand;
    let grip = scene.settled().body();
    hand.move_to(grip, 200);
    meter.measure("a carry, 6 s", || {
        hand.hold(Button::Primary, true);
        pause(450);
        let start = Instant::now();
        while start.elapsed().as_secs() < 6 {
            let at = start.elapsed().as_secs_f64() * 2.0;
            let away = (250.0 * at.sin() - 300.0, 60.0 * at.cos() - 250.0);
            hand.move_to(beside(grip, away), MOVE);
        }
        hand.hold(Button::Primary, false);
        pause(1200);
    });
    pause(3000);
}

fn plays_with_yarn(scene: &Scene, meter: &Meter) {
    let mark = meter.cat.mark();
    scene.run(&["yarn"]);
    wait(5000, || meter.cat.since(mark).contains("yarn: started"));
    pause(1000);
    meter.seconds("a yarn game, 12 s", 12);
    wait(40_000, || meter.cat.since(mark).contains("cat: pose loaf"));
    pause(2000);
    meter.seconds("the nap against the ball, 20 s", 20);
    scene.hand.click(scene.cat_place().body());
    pause(3000);
}
