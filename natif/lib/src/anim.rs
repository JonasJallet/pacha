//! Le lecteur de mouvements : à chaque instant, où se trouve chaque pièce.
//!
//! Deux couches :
//!   - la pose, qui glisse vers la pose suivante quand on en change ;
//!   - les animations, qui s'ajoutent par-dessus dans l'ordre de leur départ : les
//!     rotations et les déplacements s'additionnent à la pose, les étirements la
//!     multiplient, l'opacité la remplace.
//!
//! Le lecteur ne connaît pas l'horloge : on lui donne l'heure (en secondes) à chaque
//! appel. Il se rejoue donc à l'identique dans les essais.
use std::sync::Arc;

use crate::skin::{Ease, Key, Model, Values};

/// Une animation en boucle entre et sort en douceur, pour ne jamais faire de saut.
pub const FADE_IN: f64 = 0.08;
pub const FADE_OUT: f64 = 0.12;
/// La cadence pleine, en images par seconde : celle d'un changement de pose ou d'une
/// animation qui ne dit pas la sienne.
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
    /// Un lecteur au repos, dans la pose de repos du pantin.
    pub fn new(model: Arc<Model>) -> Player {
        let pose = model.rest_pose.clone();
        let values = model.pose(&pose).expect("la pose de repos existe").to_vec();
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

    /// La pose vers laquelle le chat va (ou dans laquelle il est).
    pub fn pose(&self) -> &str {
        &self.pose
    }

    /// Change de pose en `seconds` secondes, en partant de là où les pièces se trouvent.
    /// Rend faux si la pose n'existe pas.
    pub fn set_pose(&mut self, name: &str, now: f64, seconds: f64, ease: Ease) -> bool {
        let Some(target) = self.model.pose(name) else { return false };
        let target = target.to_vec();
        self.from = self.base(now);
        self.to = target;
        self.tween_start = now;
        self.tween_len = seconds.max(0.0);
        self.tween_ease = ease;
        self.pose = name.to_string();
        true
    }

    /// Lance une animation. Une boucle déjà en cours continue ; une animation simple
    /// repart du début. Rend faux si l'animation n'existe pas.
    pub fn play(&mut self, name: &str, now: f64) -> bool {
        let Some(animation) = self.model.animation(name) else { return false };
        if self.model.animations()[animation].looping {
            if self.active.iter().any(|active| active.animation == animation && active.stop.is_none()) {
                return true;
            }
        } else {
            self.active.retain(|active| active.animation != animation);
        }
        self.active.push(Active { animation, start: now, stop: None });
        true
    }

    /// Arrête une animation, en douceur.
    pub fn stop(&mut self, name: &str, now: f64) {
        if let Some(animation) = self.model.animation(name) {
            for active in &mut self.active {
                if active.animation == animation && active.stop.is_none() {
                    active.stop = Some(now);
                }
            }
        }
    }

    /// Arrête toutes les animations, en douceur.
    pub fn stop_all(&mut self, now: f64) {
        for active in &mut self.active {
            if active.stop.is_none() {
                active.stop = Some(now);
            }
        }
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.model
            .animation(name)
            .is_some_and(|animation| self.active.iter().any(|active| active.animation == animation && active.stop.is_none()))
    }

    /// Oublie les animations terminées. À appeler avant `moving`.
    pub fn prune(&mut self, now: f64) {
        let animations = self.model.animations();
        self.active.retain(|active| {
            if let Some(stop) = active.stop {
                if now - stop >= FADE_OUT {
                    return false;
                }
            }
            let animation = &animations[active.animation];
            animation.looping || now - active.start < animation.duration
        });
    }

    /// Vrai tant que quelque chose bouge : il faut alors redessiner à chaque image.
    pub fn moving(&self, now: f64) -> bool {
        now < self.tween_start + self.tween_len || !self.active.is_empty()
    }

    /// Combien d'images par seconde il faut pour ce qui bouge : la plus haute des cadences
    /// des animations en cours, la pleine pendant un changement de pose ; rien au repos.
    pub fn wanted_fps(&self, now: f64) -> Option<f32> {
        if now < self.tween_start + self.tween_len {
            return Some(DEFAULT_FPS);
        }
        let animations = self.model.animations();
        self.active
            .iter()
            .map(|active| animations[active.animation].fps.unwrap_or(DEFAULT_FPS))
            .reduce(f32::max)
    }

    /// La pose seule, à l'instant `now`.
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

    /// Les valeurs de toutes les pièces à l'instant `now` : la pose, plus les animations.
    pub fn values(&self, now: f64) -> Vec<Values> {
        let mut values = self.base(now);
        let animations = self.model.animations();
        for active in &self.active {
            let animation = &animations[active.animation];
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
                let value = &mut values[track.part];
                match track.key {
                    Key::R | Key::X | Key::Y => value.set(track.key, value.get(track.key) + sample * weight),
                    Key::Sx | Key::Sy => {
                        // Une onde sur un étirement tourne autour de 1.
                        let factor = if track.curve.is_wave() { 1.0 + sample } else { sample };
                        value.set(track.key, value.get(track.key) * (1.0 + (factor - 1.0) * weight));
                    }
                    Key::O => value.o += (sample - value.o) * weight,
                }
            }
        }
        values
    }
}

/// Part du chemin faite par une valeur pendant un changement de pose. Une pièce qui
/// s'efface le fait dès le premier tiers, une pièce qui apparaît attend le dernier :
/// on ne voit pas de pattes fantômes pendant que le corps bouge.
fn share(key: Key, from: f32, to: f32, amount: f32) -> f32 {
    if key != Key::O {
        return amount;
    }
    let amount = amount.clamp(0.0, 1.0);
    if to < from { (amount * 3.0).min(1.0) } else { (amount * 3.0 - 2.0).max(0.0) }
}
