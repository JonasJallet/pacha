mod action;
mod stage;
mod window;

pub use action::Action;
pub(crate) use stage::Stage;
pub use window::{Call, WindowSettings};

use crate::conductor::{Conductor, Health, Home, ViewPrefs};
use crate::director::{CatCommand, Field, Gesture};
use crate::engine::{Bubble, Effect, View};
use crate::host::{Change, Host, Paths};
use crate::time::Millis;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Changed(Change),
    Timer,
    Action(Action),
    Gesture(Gesture),
    Pointer(Option<Point>),
    Play(Option<Field>),
    Yarn(Option<Field>),
    Carry(bool),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Creation {
    pub settings: WindowSettings,
    pub safe: bool,
    pub home: Option<Home>,
    pub prefs: ViewPrefs,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Board {
    #[serde(flatten)]
    pub view: View,
    pub health: String,
}

fn bubble_effect<S: Serializer>(bubble: &Bubble, serializer: S) -> Result<S::Ok, S::Error> {
    Effect::Bubble(bubble.clone()).serialize(serializer)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Output {
    Create(Creation),
    View(Board),
    #[serde(serialize_with = "bubble_effect")]
    ShowBubble(Bubble),
    HideBubble(u64),
    Cat(CatCommand),
    StartPlay,
    StartYarn,
    ResetHome,
    Settings(WindowSettings),
    Prefs(ViewPrefs),
    Destroy,
    Stopped,
}

fn gone<S: Serializer>(serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(1))?;
    map.serialize_entry("alive", &false)?;
    map.end()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum Probe {
    #[serde(serialize_with = "gone")]
    Gone,
    Running {
        alive: bool,
        errors: u64,
        last_error: Option<String>,
        safe: bool,
        health: Health,
        alarms: usize,
        watches: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alarm {
    Table(u64),
    Director(u64),
}

fn ring_order(
    table: Option<(Millis, u64)>,
    director: Option<(f64, u64)>,
    now: Millis,
) -> Vec<Alarm> {
    let now = now.to_f64();
    let mut due: Vec<(f64, u64, Alarm)> = table
        .map(|(at, serial)| (at.to_f64(), serial, Alarm::Table(serial)))
        .into_iter()
        .chain(director.map(|(at, serial)| (at, serial, Alarm::Director(serial))))
        .filter(|(at, _, _)| *at <= now)
        .collect();
    due.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    due.into_iter().map(|(_, _, alarm)| alarm).collect()
}

pub struct Brain<H: Host> {
    conductor: Conductor<H>,
    stage: Stage,
    gone: bool,
}

impl<H: Host> Brain<H> {
    pub fn start(host: H, paths: Paths, version: &str, now: Millis) -> Brain<H> {
        let mut conductor = Conductor::new(host, paths, version);
        let mut stage = Stage::default();
        conductor.start(&mut stage, now);
        conductor.drain(&mut stage, now);
        Brain {
            conductor,
            stage,
            gone: false,
        }
    }

    pub fn handle(&mut self, input: Input, now: Millis) {
        if self.gone {
            return;
        }
        match input {
            Input::Timer => {
                self.ring(now);
                return;
            }
            Input::Changed(change) => self.conductor.changed(&mut self.stage, change, now),
            Input::Action(action) => self.act(action, now),
            Input::Gesture(gesture) => self.gesture(gesture, now),
            Input::Pointer(point) => self.stage.pointer(point, now),
            Input::Play(Some(field)) => self.stage.play(&field, now),
            Input::Play(None) => self.stage.stop_play(now),
            Input::Yarn(Some(field)) => self.stage.yarn(&field, now),
            Input::Yarn(None) => self.stage.stop_yarn(now),
            Input::Carry(on) => self.stage.carry(on, now),
        }
        self.conductor.drain(&mut self.stage, now);
    }

    pub fn poll_output(&mut self) -> Option<Output> {
        self.stage.pop()
    }

    pub fn next_deadline(&self) -> Option<Millis> {
        let table = self.conductor.armed().map(|(at, _)| at);
        match (table, self.stage.deadline()) {
            (Some(table), Some(director)) => Some(table.min(director)),
            (table, director) => table.or(director),
        }
    }

    pub fn stop(&mut self, now: Millis) {
        if self.gone {
            return;
        }
        self.conductor.stop(&mut self.stage, now);
        self.conductor.drain(&mut self.stage, now);
        self.gone = true;
    }

    pub fn probe(&self) -> Probe {
        if self.gone {
            return Probe::Gone;
        }
        self.conductor.probe(self.stage.alarm().is_some())
    }

    pub fn settings(&self) -> Option<&Map<String, Value>> {
        self.conductor.settings()
    }

    pub fn host(&self) -> &H {
        self.conductor.host()
    }

    pub fn host_mut(&mut self) -> &mut H {
        self.conductor.host_mut()
    }

    fn act(&mut self, action: Action, now: Millis) {
        let closed = match action {
            Action::BubbleClosed { id } => id,
            _ => None,
        };
        self.conductor.action(&mut self.stage, action, now);
        if let Some(id) = closed {
            self.stage.bubble_gone(id, now);
        }
    }

    fn gesture(&mut self, gesture: Gesture, now: Millis) {
        self.stage.gesture(gesture, now);
        if gesture == Gesture::Pet {
            self.conductor.action(&mut self.stage, Action::Pet, now);
        }
    }

    fn ring(&mut self, now: Millis) {
        let order = ring_order(self.conductor.armed(), self.stage.alarm(), now);
        for alarm in order {
            match alarm {
                Alarm::Table(serial) => {
                    if self.conductor.armed().map(|(_, armed)| armed) == Some(serial) {
                        self.conductor.ring(&mut self.stage, now);
                    }
                }
                Alarm::Director(serial) => {
                    if self.stage.alarm().map(|(_, armed)| armed) == Some(serial) {
                        self.stage.ring(now);
                    }
                }
            }
            self.conductor.drain(&mut self.stage, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_director_alarm_a_fraction_before_a_table_alarm_rings_first() {
        let now = Millis(1100);
        assert_eq!(
            ring_order(Some((Millis(1100), 1)), Some((1099.4, 2)), now),
            [Alarm::Director(2), Alarm::Table(1)]
        );
        assert_eq!(
            ring_order(Some((Millis(1100), 1)), Some((1100.0, 2)), now),
            [Alarm::Table(1), Alarm::Director(2)]
        );
        assert_eq!(
            ring_order(Some((Millis(1100), 3)), Some((1100.0, 2)), now),
            [Alarm::Director(2), Alarm::Table(3)]
        );
        assert_eq!(
            ring_order(Some((Millis(1100), 1)), Some((1100.4, 2)), now),
            [Alarm::Table(1)]
        );
        assert_eq!(
            ring_order(Some((Millis(1100), 1)), Some((1099.4, 2)), Millis(1099)),
            []
        );
        assert_eq!(ring_order(None, None, now), []);
    }
}
