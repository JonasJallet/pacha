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
pub use output::{Animation, Attitude, CatCommand, Ease, Pose, Side, Sound};
pub use tables::sound_for;

use crate::js;
use laser::Laser;
use later::{Later, Then};
use random::Random;
use tables::{HOVER_GAP_MS, Idle, LATE_MS, PET_MS, Rhythm, bubble_attitude};
use yarn_game::YarnGame;

const LANDING_MS: f64 = 250.0;

#[derive(Debug)]
pub struct Director {
    random: Random,
    safe: bool,
    settings: DirectorSettings,
    commands: Vec<CatCommand>,
    queue: Vec<Later>,
    timers: Vec<(Idle, f64)>,
    loops: Vec<Animation>,
    played: [Option<f64>; 8],
    spoke: bool,
    attitude: Option<Attitude>,
    pose: Option<Pose>,
    scene: Option<Scene>,
    ground: Option<Attitude>,
    calm_at: Option<f64>,
    bubble: Option<Cue>,
    bubble_attitude: Option<Attitude>,
    pet_until: Option<f64>,
    laser: Option<Laser>,
    yarn: Option<YarnGame>,
    carried: bool,
    landing_until: Option<f64>,
    last_catches: u32,
    sound_at: [Option<f64>; 2],
}

impl Director {
    pub fn new(settings: DirectorSettings, seed: u32, safe: bool) -> Director {
        Director {
            random: Random::new(seed),
            safe,
            settings,
            commands: Vec::new(),
            queue: Vec::new(),
            timers: Vec::new(),
            loops: Vec::new(),
            played: [None; 8],
            spoke: false,
            attitude: None,
            pose: None,
            scene: None,
            ground: None,
            calm_at: None,
            bubble: None,
            bubble_attitude: None,
            pet_until: None,
            laser: None,
            yarn: None,
            carried: false,
            landing_until: None,
            last_catches: 0,
            sound_at: [None; 2],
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
        self.resolve(at, false);
        self.schedule(at);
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
        self.bubble = Some(*cue);
        self.bubble_attitude = Some(bubble_attitude(cue.mood));
        if let Some(name) = sound_for(cue.kind, cue.mood) {
            self.voice(name, at);
        }
        self.resolve(at, true);
    }

    pub fn bubble_gone(&mut self, id: u64, at: f64) {
        if self.bubble.is_none_or(|bubble| bubble.id != id) {
            return;
        }
        self.bubble = None;
        self.bubble_attitude = None;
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
        let idle = match self.current_rhythm() {
            Some(Rhythm::Awake) => Idle::HeadTilt,
            Some(Rhythm::Sleep) => Idle::Ear,
            _ => return,
        };
        if self
            .played_at(idle)
            .is_some_and(|played| at - played < HOVER_GAP_MS)
        {
            return;
        }
        self.idle(idle, at);
        if self.timers.iter().any(|(name, _)| *name == idle)
            && let Some(interval) = self.interval(idle)
        {
            self.set_timer(idle, at + interval);
        }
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
        for (idle, time) in self.timers.clone() {
            if time > at {
                continue;
            }
            if at - time <= LATE_MS {
                self.idle(idle, at);
            }
            if let Some(interval) = self.interval(idle) {
                self.set_timer(idle, at + interval);
            }
        }
    }

    pub fn drain(&mut self) -> Vec<CatCommand> {
        std::mem::take(&mut self.commands)
    }

    pub fn next_deadline(&self) -> Option<f64> {
        let mut next = f64::INFINITY;
        for item in &self.queue {
            next = js::min(next, item.at);
        }
        for (_, time) in &self.timers {
            next = js::min(next, *time);
        }
        if let Some(doze) = self.doze_at() {
            next = js::min(next, doze);
        }
        if let Some(until) = self.pet_until {
            next = js::min(next, until);
        }
        if let Some(end) = self.game_end() {
            next = js::min(next, end);
        }
        (next != f64::INFINITY).then_some(next)
    }
}
