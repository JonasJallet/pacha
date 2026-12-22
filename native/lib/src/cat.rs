use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::brain::Brain;
use pacha_desk::desk::{Desk, Paths};

pub struct Cat {
    brain: Brain,
    desk: Rc<RefCell<Desk>>,
}

impl Cat {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Result<Cat, String> {
        let desk = Rc::new(RefCell::new(Desk::new(waker)));
        let brain = Brain::new(desk.clone())?;
        Ok(Cat { brain, desk })
    }

    pub fn desk(&self) -> &Rc<RefCell<Desk>> {
        &self.desk
    }

    pub fn start(&self, paths: &Paths, version: &str) -> Result<(), String> {
        self.brain
            .send("start", json!([paths.to_json(), version]))
            .map(|_| ())
    }

    pub fn stop(&self) -> Result<(), String> {
        self.brain.send("stop", json!([])).map(|_| ())
    }

    pub fn pump(&self) -> Result<(), String> {
        let changes = {
            let mut desk = self.desk.borrow_mut();
            let clock = desk.clock();
            desk.changes(clock)
        };
        for change in changes {
            self.brain.send(
                "watchEvent",
                json!([change.watch, change.name, change.kind]),
            )?;
        }
        for _ in 0..50 {
            let due = {
                let mut desk = self.desk.borrow_mut();
                let clock = desk.clock();
                desk.due_alarms(clock)
            };
            if due.is_empty() {
                break;
            }
            for id in due {
                self.brain.send("fire", json!([id]))?;
            }
        }
        Ok(())
    }

    pub fn wait(&self) -> Option<f64> {
        let desk = self.desk.borrow();
        desk.next_wake().map(|wake| (wake - desk.clock()).max(0.0))
    }

    pub fn take_views(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut self.desk.borrow_mut().views)
    }

    pub fn take_commands(&self) -> Vec<Value> {
        std::mem::take(&mut self.desk.borrow_mut().cat)
    }

    pub fn has_output(&self) -> bool {
        let desk = self.desk.borrow();
        !desk.views.is_empty() || !desk.cat.is_empty()
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the bridge to the JavaScript core goes when the core moves to Rust"
    )]
    pub fn action(&self, gesture: Value) -> Result<(), String> {
        self.brain.send("action", json!([gesture])).map(|_| ())
    }

    pub fn gesture(&self, kind: &str) -> Result<(), String> {
        self.brain.send("gesture", json!([kind])).map(|_| ())
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the bridge to the JavaScript core goes when the core moves to Rust"
    )]
    pub fn play(&self, field: Option<Value>) -> Result<(), String> {
        let on = field.is_some();
        self.brain.send("play", json!([on, field])).map(|_| ())
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the bridge to the JavaScript core goes when the core moves to Rust"
    )]
    pub fn yarn(&self, field: Option<Value>) -> Result<(), String> {
        let on = field.is_some();
        self.brain.send("yarn", json!([on, field])).map(|_| ())
    }

    pub fn pointer(&self, at: Option<(f32, f32)>) -> Result<(), String> {
        let (x, y) = at.map_or((None, None), |(x, y)| (Some(x), Some(y)));
        self.brain.send("pointer", json!([x, y])).map(|_| ())
    }

    pub fn carry(&self, on: bool) -> Result<(), String> {
        self.brain.send("carry", json!([on])).map(|_| ())
    }

    pub fn probe(&self) -> Result<Value, String> {
        self.brain.send("probe", json!([]))
    }

    pub fn stopped(&self) -> bool {
        self.desk.borrow().stopped
    }
}
