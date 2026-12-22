use std::time::Duration;

use pacha_core::brain::{Action, Brain, Call, Input, Point, Probe};
use pacha_core::director::{Field, Gesture};
use pacha_core::host::{Change, Host};
use pacha_core::time::Millis;
use serde_json::Value;

use crate::clock;
use crate::desk::Desk;
use crate::paths::Paths;

pub const ROUNDS: usize = 50;

pub trait Driven {
    fn handle(&mut self, input: Input, now: Millis);
    fn next_deadline(&self) -> Option<Millis>;
}

impl<H: Host> Driven for Brain<H> {
    fn handle(&mut self, input: Input, now: Millis) {
        Brain::handle(self, input, now);
    }

    fn next_deadline(&self) -> Option<Millis> {
        Brain::next_deadline(self)
    }
}

pub fn pump<D: Driven>(driven: &mut D, changes: Vec<Change>, mut clock: impl FnMut() -> Millis) {
    for change in changes {
        driven.handle(Input::Changed(change), clock());
    }
    for _ in 0..ROUNDS {
        let now = clock();
        if driven.next_deadline().is_none_or(|at| at > now) {
            return;
        }
        driven.handle(Input::Timer, now);
    }
}

pub fn wait(deadline: Option<Millis>, now: Millis, settle: Option<Duration>) -> Option<Duration> {
    let due = deadline.map(|at| Duration::from_millis(u64::try_from((at - now).0).unwrap_or(0)));
    due.into_iter().chain(settle).min()
}

pub struct Cat {
    brain: Brain<Desk>,
    views: Vec<(&'static str, Value)>,
    commands: Vec<Value>,
    stopped: bool,
}

impl Cat {
    pub fn start(waker: impl Fn() + Send + Sync + 'static, paths: &Paths, version: &str) -> Cat {
        Cat::start_with(Desk::new(waker), paths, version)
    }

    pub fn start_with(desk: Desk, paths: &Paths, version: &str) -> Cat {
        let brain = Brain::start(desk, paths.for_brain(), version, clock::now());
        let mut cat = Cat {
            brain,
            views: Vec::new(),
            commands: Vec::new(),
            stopped: false,
        };
        cat.collect();
        cat
    }

    pub fn pump(&mut self) {
        let changes = self.brain.host_mut().changes();
        pump(&mut self.brain, changes, clock::now);
        self.collect();
    }

    pub fn wait(&self) -> Option<Duration> {
        wait(
            self.brain.next_deadline(),
            clock::now(),
            self.brain.host().settle_wait(),
        )
    }

    pub fn take_views(&mut self) -> Vec<(&'static str, Value)> {
        std::mem::take(&mut self.views)
    }

    pub fn take_commands(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.commands)
    }

    pub fn has_output(&self) -> bool {
        !self.views.is_empty() || !self.commands.is_empty()
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    pub fn action(&mut self, action: Action) {
        self.handle(Input::Action(action));
    }

    pub fn gesture(&mut self, gesture: Gesture) {
        self.handle(Input::Gesture(gesture));
    }

    pub fn play(&mut self, field: Option<Field>) {
        self.handle(Input::Play(field));
    }

    pub fn yarn(&mut self, field: Option<Field>) {
        self.handle(Input::Yarn(field));
    }

    pub fn pointer(&mut self, point: Option<Point>) {
        self.handle(Input::Pointer(point));
    }

    pub fn carry(&mut self, on: bool) {
        self.handle(Input::Carry(on));
    }

    pub fn stop(&mut self) {
        self.brain.stop(clock::now());
        self.collect();
    }

    pub fn probe(&self) -> Probe {
        self.brain.probe()
    }

    pub fn desk(&self) -> &Desk {
        self.brain.host()
    }

    fn handle(&mut self, input: Input) {
        self.brain.handle(input, clock::now());
        self.collect();
    }

    fn collect(&mut self) {
        while let Some(output) = self.brain.poll_output() {
            match output.into_call() {
                Call::View { method, data } => {
                    self.views.push((method, data.unwrap_or(Value::Null)));
                }
                Call::Cat(command) => self.commands.push(command),
                Call::Stopped => self.stopped = true,
            }
        }
    }
}
