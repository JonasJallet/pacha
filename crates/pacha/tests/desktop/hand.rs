use std::cell::{Cell, RefCell};

use serde_json::{Value, json};

use crate::bus::{Bus, Place};
use crate::clock::pause;
use crate::rect::{Point, beside};

const REMOTE: &str = "org.gnome.Mutter.RemoteDesktop";
const REMOTE_PATH: &str = "/org/gnome/Mutter/RemoteDesktop";
const SESSION: &str = "org.gnome.Mutter.RemoteDesktop.Session";
pub(crate) const SHIFT: u32 = 0xffe1;
pub(crate) const ENTER: u32 = 0xff0d;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Button {
    Primary = 272,
    Middle = 274,
}

pub(crate) struct Hand {
    bus: RefCell<Bus>,
    session: String,
    at: Cell<Point>,
}

impl Hand {
    pub(crate) fn new() -> Hand {
        let mut bus = Bus::open();
        let place = Place {
            name: REMOTE,
            path: REMOTE_PATH,
            interface: REMOTE,
        };
        let made = bus.call(place, "CreateSession", "", &json!([])).unwrap();
        let hand = Hand {
            bus: RefCell::new(bus),
            session: made[0].as_str().unwrap().to_owned(),
            at: Cell::new((0.0, 0.0)),
        };
        hand.send("Start", "", &json!([]));
        hand.find_the_corner();
        hand
    }

    fn send(&self, member: &str, kinds: &str, values: &Value) {
        let place = Place {
            name: REMOTE,
            path: &self.session,
            interface: SESSION,
        };
        let sent = self.bus.borrow_mut().call(place, member, kinds, values);
        sent.expect("the hand");
    }

    fn slide(&self, across: f64, down: f64) {
        let by = json!([across, down]);
        self.send("NotifyPointerMotionRelative", "dd", &by);
    }

    pub(crate) fn find_the_corner(&self) {
        for _ in 0..80 {
            self.slide(-40.0, -40.0);
        }
        self.at.set((0.0, 0.0));
    }

    pub(crate) fn move_to(&self, to: Point, rest: u64) {
        let (x, y) = self.at.replace(to);
        self.slide(to.0 - x, to.1 - y);
        pause(rest);
    }

    pub(crate) fn glide(&self, to: Point, step: f64, rest: u64) {
        let from = self.at.get();
        let steps = ((to.0 - from.0).abs() / step).round().max(2.0);
        for done in 1..=steps as i32 {
            let share = f64::from(done) / steps;
            let across = (to.0 - from.0) * share;
            self.move_to((from.0 + across, to.1), rest);
        }
    }

    pub(crate) fn hold(&self, button: Button, down: bool) {
        self.send("NotifyPointerButton", "ib", &json!([button as i32, down]));
    }

    pub(crate) fn tap(&self, button: Button, held: u64) {
        self.hold(button, true);
        pause(held);
        self.hold(button, false);
    }

    pub(crate) fn click_with(&self, button: Button, at: Point) {
        self.move_to(beside(at, (-4.0, -3.0)), 180);
        self.move_to(at, 180);
        self.tap(button, 70);
        pause(250);
    }

    pub(crate) fn click(&self, at: Point) {
        self.click_with(Button::Primary, at);
    }

    pub(crate) fn quick_click(&self, at: Point) {
        self.move_to(at, 20);
        self.tap(Button::Primary, 30);
        pause(20);
    }

    pub(crate) fn wheel(&self, turns: u32) {
        for _ in 0..turns {
            self.send("NotifyPointerAxisDiscrete", "ui", &json!([0, 1]));
            pause(25);
        }
    }

    pub(crate) fn press_key(&self, key: u32) {
        for down in [true, false] {
            self.send("NotifyKeyboardKeysym", "ub", &json!([key, down]));
            pause(50);
        }
    }

    pub(crate) fn type_text(&self, text: &str) {
        for letter in text.chars() {
            self.press_key(letter.into());
        }
    }
}
