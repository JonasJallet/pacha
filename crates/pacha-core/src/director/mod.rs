mod habits;
mod input;
mod laser;
mod later;
mod life;
mod motion;
mod output;
mod random;
mod tables;
mod yarn_game;

pub use input::{Cue, CueKind, CueMood, DirectorSettings, Field, Gesture, Life, Scene, YarnPoints};
pub use output::{Animation, Attitude, CatCommand, Pose, Side, Sound, Stroll};
pub use tables::sound_for;

use crate::basics;
use habits::{Deed, Habit};
use laser::Laser;
use later::{Later, Then};
use life::SoundAt;
use random::Random;
use tables::{HOVER_GAP_MS, LANDING_MS, PET_MS, bubble_attitude};
use yarn_game::YarnGame;

#[derive(Debug)]
pub struct Director {
    random: Random,
    safe: bool,
    settings: DirectorSettings,
    commands: Vec<CatCommand>,
    queue: Vec<Later>,
    gesture_at: Option<f64>,
    turns: u32,
    recent: Vec<Deed>,
    loops: Vec<Animation>,
    hovered_at: f64,
    attitude: Option<Attitude>,
    pose: Option<Pose>,
    scene: Option<Scene>,
    ground: Option<Attitude>,
    calm_at: Option<f64>,
    bubble: Option<(Cue, Attitude)>,
    pet_until: Option<f64>,
    laser: Option<Laser>,
    yarn: Option<YarnGame>,
    carried: bool,
    landing_until: Option<f64>,
    last_catches: u32,
    sound_at: SoundAt,
}

impl Director {
    pub fn new(settings: DirectorSettings, seed: u32, safe: bool) -> Director {
        Director {
            random: Random::new(seed),
            safe,
            settings,
            commands: Vec::new(),
            queue: Vec::new(),
            gesture_at: None,
            turns: 0,
            recent: Vec::new(),
            loops: Vec::new(),
            hovered_at: f64::NEG_INFINITY,
            attitude: None,
            pose: None,
            scene: None,
            ground: None,
            calm_at: None,
            bubble: None,
            pet_until: None,
            laser: None,
            yarn: None,
            carried: false,
            landing_until: None,
            last_catches: 0,
            sound_at: SoundAt::NEVER,
        }
    }

    pub fn attitude(&self) -> Option<Attitude> {
        self.attitude
    }

    pub fn yarning(&self) -> bool {
        self.yarn.is_some()
    }

    pub fn catches(&self) -> u32 {
        self.laser
            .as_ref()
            .map_or(self.last_catches, |laser| laser.catches)
    }

    pub fn configure(&mut self, settings: &DirectorSettings, at: f64) {
        self.settings = *settings;
        if self.attitude.is_none() {
            return;
        }
        let before = self.attitude;
        self.resolve(at, false);
        if self.attitude == before {
            self.settle_down(0.0, at);
        }
    }

    pub fn view(&mut self, scene: &Scene, at: f64) {
        self.scene = Some(scene.clone());
        if scene.sick {
            self.stop_game(at);
            self.stop_yarn(at);
        }
        self.resolve(at, false);
    }

    pub fn bubble(&mut self, cue: &Cue, at: f64) {
        self.stop_game(at);
        self.stop_yarn(at);
        self.bubble = Some((*cue, bubble_attitude(cue.mood)));
        if let Some(name) = sound_for(cue.kind, cue.mood) {
            self.voice(name, at);
        }
        self.resolve(at, true);
    }

    pub fn bubble_gone(&mut self, id: u64, at: f64) {
        if self.bubble.is_none_or(|(bubble, _)| bubble.id != id) {
            return;
        }
        self.bubble = None;
        self.resolve(at, false);
    }

    pub fn carry(&mut self, on: bool, at: f64) {
        if on {
            if self.carried {
                return;
            }
            self.stop_game(at);
            self.stop_yarn(at);
            self.carried = true;
            self.pet_until = None;
            self.landing_until = None;
            self.resolve(at, false);
            return;
        }
        if !self.carried {
            return;
        }
        self.carried = false;
        if self.ground == Some(Attitude::Sleep) {
            self.ground = Some(Attitude::Watch);
            self.calm_at = Some(at);
        }
        let until = at + LANDING_MS;
        self.landing_until = Some(until);
        self.resolve(at, false);
        self.later(until, Then::Landed, at, false);
    }

    pub fn gesture(&mut self, gesture: Gesture, at: f64) {
        if self.laser.is_some() || self.yarn.is_some() || self.carried {
            return;
        }
        match gesture {
            Gesture::Pet => {
                self.pet_until = Some(at + PET_MS);
                self.resolve(at, false);
            }
            Gesture::Hover => self.hover(at),
        }
    }

    fn hover(&mut self, at: f64) {
        if self.safe || self.bubble.is_some() || self.pet_until.is_some() {
            return;
        }
        if !matches!(self.habit(), Some(Habit::Work | Habit::Wait | Habit::Sorry))
            || at - self.hovered_at < HOVER_GAP_MS
        {
            return;
        }
        self.hovered_at = at;
        let busy = self.gesture_of(Animation::Tilt, false);
        self.put_off(busy, at);
    }

    pub fn tick(&mut self, at: f64) {
        if self.game_end().is_some_and(|end| at >= end) && self.stop_game(at) {
            self.resolve(at, false);
        }
        if let Some(until) = self.pet_until
            && at >= until
        {
            self.pet_until = None;
            if self.calm_at.is_some() {
                self.calm_at = Some(at);
            }
            self.resolve(at, false);
        }
        if let Some(doze) = self.doze_at()
            && at >= doze
        {
            self.resolve(at, false);
        }
        for _ in 0..200 {
            let Some(due) = self.queue.iter().position(|item| item.at <= at) else {
                break;
            };
            let item = self.queue.remove(due);
            self.run(item.then, at);
        }
        self.gesture_due(at);
    }

    pub fn drain(&mut self) -> Vec<CatCommand> {
        std::mem::take(&mut self.commands)
    }

    pub fn next_deadline(&self) -> Option<f64> {
        let mut next = f64::INFINITY;
        for item in &self.queue {
            next = basics::min(next, item.at);
        }
        if let Some(gesture) = self.next_gesture() {
            next = basics::min(next, gesture);
        }
        if let Some(doze) = self.doze_at() {
            next = basics::min(next, doze);
        }
        if let Some(until) = self.pet_until {
            next = basics::min(next, until);
        }
        if let Some(end) = self.game_end() {
            next = basics::min(next, end);
        }
        (next != f64::INFINITY).then_some(next)
    }
}
