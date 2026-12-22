use super::{Board, Creation, Output, Point, WindowSettings};
use crate::conductor::{Serial, ViewPrefs};
use crate::director::{CatCommand, Cue, Director, DirectorSettings, Field, Gesture, Scene};
use crate::engine::Bubble;
use crate::time::Millis;
use serde_json::{Map, Value};
use std::collections::VecDeque;

const SEED_SPAN: i64 = 1 << 32;

pub(crate) fn due_time(next: f64, at: f64) -> Option<f64> {
    next.is_finite().then(|| at.max(next))
}

fn read_like_json(point: Option<Point>) -> (Option<f64>, f64) {
    let Some(Point { x, y }) = point else {
        return (None, 0.0);
    };
    let x = x.is_finite().then_some(x);
    let y = if y.is_finite() { y } else { 0.0 };
    (x, y)
}

#[expect(
    clippy::float_cmp,
    reason = "the director's deadline is compared as host.js compares it, with ==="
)]
fn same_due(next: Option<f64>, due: Option<f64>) -> bool {
    match (next, due) {
        (None, None) => true,
        (Some(next), Some(due)) => next == due,
        _ => false,
    }
}

#[derive(Debug, Default)]
pub(crate) struct Stage {
    director: Option<Director>,
    alarm: Option<(f64, u64)>,
    due: Option<f64>,
    outputs: VecDeque<Output>,
    pub(crate) serial: Serial,
}

impl Stage {
    pub(crate) fn alarm(&self) -> Option<(f64, u64)> {
        self.alarm
    }

    pub(crate) fn deadline(&self) -> Option<Millis> {
        self.alarm.map(|(at, _)| Millis::from_f64(at.ceil()))
    }

    pub(crate) fn pop(&mut self) -> Option<Output> {
        self.outputs.pop_front()
    }

    pub(crate) fn create(
        &mut self,
        creation: Creation,
        settings: &Map<String, Value>,
        now: Millis,
    ) {
        let settings = DirectorSettings::read(settings);
        let safe = creation.safe;
        self.outputs.push_back(Output::Create(creation));
        let seed = u32::try_from(now.0.rem_euclid(SEED_SPAN)).unwrap_or_default();
        self.director = Some(Director::new(settings, seed, safe));
    }

    pub(crate) fn update(&mut self, board: Board, now: Millis) {
        let scene = Scene::from(&board.view);
        self.outputs.push_back(Output::View(board));
        self.direct(now, |director, at| director.view(&scene, at));
    }

    pub(crate) fn show_bubble(&mut self, bubble: Bubble, now: Millis) {
        let cue = Cue::from(&bubble);
        self.outputs.push_back(Output::ShowBubble(bubble));
        self.direct(now, |director, at| director.bubble(&cue, at));
    }

    pub(crate) fn hide_bubble(&mut self, id: u64, now: Millis) {
        self.outputs.push_back(Output::HideBubble(id));
        self.bubble_gone(id, now);
    }

    pub(crate) fn bubble_gone(&mut self, id: u64, now: Millis) {
        self.direct(now, |director, at| director.bubble_gone(id, at));
    }

    pub(crate) fn pet(&mut self, now: Millis) {
        self.gesture(Gesture::Pet, now);
    }

    pub(crate) fn gesture(&mut self, gesture: Gesture, now: Millis) {
        self.direct(now, |director, at| director.gesture(gesture, at));
    }

    pub(crate) fn pointer(&mut self, point: Option<Point>, now: Millis) {
        let (x, y) = read_like_json(point);
        self.direct(now, |director, at| director.pointer(x, Some(y), at));
    }

    pub(crate) fn play(&mut self, field: &Field, now: Millis) {
        self.direct(now, |director, at| director.play(true, Some(field), at));
    }

    pub(crate) fn stop_play(&mut self, now: Millis) {
        self.direct(now, |director, at| director.play(false, None, at));
    }

    pub(crate) fn yarn(&mut self, field: &Field, now: Millis) {
        self.direct(now, |director, at| director.yarn(true, Some(field), at));
    }

    pub(crate) fn stop_yarn(&mut self, now: Millis) {
        self.direct(now, |director, at| director.yarn(false, None, at));
    }

    pub(crate) fn carry(&mut self, on: bool, now: Millis) {
        self.direct(now, |director, at| director.carry(on, at));
    }

    pub(crate) fn apply_settings(&mut self, settings: &Map<String, Value>, now: Millis) {
        let read = DirectorSettings::read(settings);
        self.outputs
            .push_back(Output::Settings(WindowSettings::read(settings)));
        self.direct(now, |director, at| director.configure(&read, at));
    }

    pub(crate) fn apply_prefs(&mut self, prefs: ViewPrefs) {
        self.outputs.push_back(Output::Prefs(prefs));
    }

    pub(crate) fn start_play(&mut self) {
        self.outputs.push_back(Output::StartPlay);
    }

    pub(crate) fn start_yarn(&mut self) {
        self.outputs.push_back(Output::StartYarn);
    }

    pub(crate) fn reset_home(&mut self) {
        self.outputs.push_back(Output::ResetHome);
    }

    pub(crate) fn destroy(&mut self) {
        self.alarm = None;
        self.due = None;
        self.director = None;
        self.outputs.push_back(Output::Destroy);
    }

    pub(crate) fn stopped(&mut self) {
        self.outputs.push_back(Output::Stopped);
    }

    pub(crate) fn ring(&mut self, now: Millis) {
        self.alarm = None;
        self.due = None;
        let at = now.to_f64();
        if let Some(director) = self.director.as_mut() {
            director.tick(at);
        }
        self.stage(at);
    }

    fn direct(&mut self, now: Millis, act: impl FnOnce(&mut Director, f64)) {
        let Some(director) = self.director.as_mut() else {
            return;
        };
        let at = now.to_f64();
        act(director, at);
        self.stage(at);
    }

    fn stage(&mut self, at: f64) {
        let Some(director) = self.director.as_mut() else {
            return;
        };
        let commands: Vec<CatCommand> = director.drain();
        let next = director.next_deadline();
        self.outputs.extend(commands.into_iter().map(Output::Cat));
        if same_due(next, self.due) {
            return;
        }
        self.due = next;
        self.alarm = next
            .and_then(|next| due_time(next, at))
            .map(|time| (time, self.serial.fresh()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_director_deadline_becomes_a_wake_up_time() {
        assert_eq!(due_time(1099.4, 1000.0), Some(1099.4));
        assert_eq!(due_time(900.5, 1000.0), Some(1000.0));
        assert_eq!(due_time(f64::NAN, 1000.0), None);
        assert_eq!(due_time(f64::INFINITY, 1000.0), None);
        assert_eq!(due_time(f64::NEG_INFINITY, 1000.0), None);
        let at = 1_800_000_000_000.0;
        let mut stage = Stage::default();
        assert_eq!(stage.deadline(), None);
        stage.alarm = due_time(1_800_000_000_099.4, at).map(|time| (time, 1));
        assert_eq!(stage.alarm, Some((1_800_000_000_099.4, 1)));
        assert_eq!(stage.deadline(), Some(Millis(1_800_000_000_100)));
        stage.alarm = due_time(1_800_000_000_000.25, at).map(|time| (time, 2));
        assert_eq!(stage.deadline(), Some(Millis(1_800_000_000_001)));
    }
}
