use std::sync::Arc;

use crate::skin::{Ease, Key, Model, Values};

pub const FADE_IN: f64 = 0.08;
pub const FADE_OUT: f64 = 0.12;
pub const DEFAULT_FPS: f32 = 30.0;

#[derive(Debug, Clone)]
struct Active {
    animation: usize,
    start: f64,
    stop: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Player {
    model: Arc<Model>,
    pose: String,
    from: Vec<Values>,
    to: Vec<Values>,
    tween_start: f64,
    tween_len: f64,
    tween_ease: Ease,
    active: Vec<Active>,
}

impl Player {
    pub fn new(model: Arc<Model>) -> Player {
        let pose = model.rest_pose.clone();
        let values = model.pose(&pose).map_or_else(
            || model.parts.iter().map(|part| part.rest).collect(),
            <[Values]>::to_vec,
        );
        Player {
            model,
            pose,
            from: values.clone(),
            to: values,
            tween_start: 0.0,
            tween_len: 0.0,
            tween_ease: Ease::InOut,
            active: Vec::new(),
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }

    pub fn pose(&self) -> &str {
        &self.pose
    }

    pub fn set_pose(&mut self, name: &str, now: f64, seconds: f64, ease: Ease) -> bool {
        let Some(target) = self.model.pose(name) else {
            return false;
        };
        let target = target.to_vec();
        self.from = self.base(now);
        self.to = target;
        self.tween_start = now;
        self.tween_len = seconds.max(0.0);
        self.tween_ease = ease;
        self.pose = name.to_string();
        true
    }

    pub fn play(&mut self, name: &str, now: f64) -> bool {
        let Some(animation) = self.model.animation(name) else {
            return false;
        };
        let Some(looping) = self
            .model
            .animations()
            .get(animation)
            .map(|found| found.looping)
        else {
            return false;
        };
        if looping {
            if self
                .active
                .iter()
                .any(|active| active.animation == animation && active.stop.is_none())
            {
                return true;
            }
        } else {
            self.active.retain(|active| active.animation != animation);
        }
        self.active.push(Active {
            animation,
            start: now,
            stop: None,
        });
        true
    }

    pub fn stop(&mut self, name: &str, now: f64) {
        if let Some(animation) = self.model.animation(name) {
            for active in &mut self.active {
                if active.animation == animation && active.stop.is_none() {
                    active.stop = Some(now);
                }
            }
        }
    }

    pub fn stop_all(&mut self, now: f64) {
        for active in &mut self.active {
            if active.stop.is_none() {
                active.stop = Some(now);
            }
        }
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.model.animation(name).is_some_and(|animation| {
            self.active
                .iter()
                .any(|active| active.animation == animation && active.stop.is_none())
        })
    }

    pub fn prune(&mut self, now: f64) {
        let animations = self.model.animations();
        self.active.retain(|active| {
            if let Some(stop) = active.stop
                && now - stop >= FADE_OUT
            {
                return false;
            }
            animations
                .get(active.animation)
                .is_some_and(|found| found.looping || now - active.start < found.duration)
        });
    }

    pub fn moving(&self, now: f64) -> bool {
        now < self.tween_start + self.tween_len || !self.active.is_empty()
    }

    pub fn wanted_fps(&self, now: f64) -> Option<f32> {
        if now < self.tween_start + self.tween_len {
            return Some(DEFAULT_FPS);
        }
        let animations = self.model.animations();
        self.active
            .iter()
            .filter_map(|active| animations.get(active.animation))
            .map(|animation| animation.fps.unwrap_or(DEFAULT_FPS))
            .reduce(f32::max)
    }

    pub fn base(&self, now: f64) -> Vec<Values> {
        if self.tween_len <= 0.0 || now >= self.tween_start + self.tween_len {
            return self.to.clone();
        }
        let progress = (((now - self.tween_start) / self.tween_len) as f32).clamp(0.0, 1.0);
        let amount = self.tween_ease.at(progress);
        self.from
            .iter()
            .zip(&self.to)
            .map(|(from, to)| {
                let mut value = *from;
                for key in Key::ALL {
                    let (a, b) = (from.get(key), to.get(key));
                    value.set(key, a + (b - a) * share(key, a, b, amount));
                }
                value
            })
            .collect()
    }

    pub fn values(&self, now: f64) -> Vec<Values> {
        let mut values = self.base(now);
        let animations = self.model.animations();
        for active in &self.active {
            let Some(animation) = animations.get(active.animation) else {
                continue;
            };
            let elapsed = now - active.start;
            if elapsed < 0.0 {
                continue;
            }
            let mut weight = 1.0f64;
            let at = if animation.looping {
                weight = (elapsed / FADE_IN).min(1.0);
                (elapsed / animation.duration).fract()
            } else if elapsed >= animation.duration {
                continue;
            } else {
                elapsed / animation.duration
            };
            if let Some(stop) = active.stop {
                weight *= (1.0 - (now - stop) / FADE_OUT).clamp(0.0, 1.0);
            }
            if weight <= 0.0 {
                continue;
            }
            let weight = weight as f32;
            for track in &animation.tracks {
                let sample = track.curve.sample(at as f32);
                let Some(value) = values.get_mut(track.part) else {
                    continue;
                };
                match track.key {
                    Key::R | Key::X | Key::Y => {
                        value.set(track.key, value.get(track.key) + sample * weight);
                    }
                    Key::Sx | Key::Sy => {
                        let factor = if track.curve.is_wave() {
                            1.0 + sample
                        } else {
                            sample
                        };
                        value.set(
                            track.key,
                            value.get(track.key) * (1.0 + (factor - 1.0) * weight),
                        );
                    }
                    Key::O => value.o += (sample - value.o) * weight,
                }
            }
        }
        values
    }
}

fn share(key: Key, from: f32, to: f32, amount: f32) -> f32 {
    if key != Key::O {
        return amount;
    }
    let amount = amount.clamp(0.0, 1.0);
    if to < from {
        (amount * 3.0).min(1.0)
    } else {
        (amount * 3.0 - 2.0).max(0.0)
    }
}
