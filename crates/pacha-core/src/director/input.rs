use crate::engine::{Bubble, BubbleKind, Mood, SessionState, View};
use crate::yarn::Floor;
use serde_json::{Map, Value};
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub sessions: Vec<SessionState>,
    pub badge: bool,
    pub mood: Mood,
    pub sick: bool,
}

impl From<&View> for Scene {
    fn from(view: &View) -> Scene {
        Scene {
            sessions: view.sessions.iter().map(|line| line.state).collect(),
            badge: view.badge.is_some(),
            mood: view.mood,
            sick: view.sick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub id: u64,
    pub kind: CueKind,
    pub mood: CueMood,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CueKind {
    Permission,
    Question,
    Failed,
    Done,
    DoneMany,
    Test,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CueMood {
    Waiting,
    Insisting,
    Shouting,
    Error,
    Happy,
    Party,
    Sick,
    Other,
}

impl From<&Bubble> for Cue {
    fn from(bubble: &Bubble) -> Cue {
        Cue {
            id: bubble.id,
            kind: cue_kind(bubble.kind),
            mood: cue_mood(bubble.mood),
        }
    }
}

fn cue_kind(kind: BubbleKind) -> CueKind {
    match kind {
        BubbleKind::Permission => CueKind::Permission,
        BubbleKind::Question => CueKind::Question,
        BubbleKind::Failed => CueKind::Failed,
        BubbleKind::Done => CueKind::Done,
        BubbleKind::DoneMany => CueKind::DoneMany,
        BubbleKind::Test => CueKind::Test,
        BubbleKind::Forgotten
        | BubbleKind::ForgottenMany
        | BubbleKind::Suspended
        | BubbleKind::Decided
        | BubbleKind::Hookup
        | BubbleKind::HookupUpdate
        | BubbleKind::HookupDone
        | BubbleKind::HookupFailed
        | BubbleKind::Hello
        | BubbleKind::Sick
        | BubbleKind::Quota5h
        | BubbleKind::Quota5hHigh
        | BubbleKind::Quota7d
        | BubbleKind::Quota7dHigh
        | BubbleKind::QuotaBack
        | BubbleKind::Context
        | BubbleKind::ContextHigh => CueKind::Other,
    }
}

fn cue_mood(mood: Mood) -> CueMood {
    match mood {
        Mood::Waiting => CueMood::Waiting,
        Mood::Insisting => CueMood::Insisting,
        Mood::Shouting => CueMood::Shouting,
        Mood::Error => CueMood::Error,
        Mood::Happy => CueMood::Happy,
        Mood::Sick => CueMood::Sick,
        Mood::Calm | Mood::Quota | Mood::Context => CueMood::Other,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Pet,
    Hover,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub x: f64,
    pub min: f64,
    pub max: f64,
    pub scale: f64,
    pub top: Option<f64>,
    pub left: Option<f64>,
    pub right: Option<f64>,
    pub floors: Vec<Floor>,
    pub yarn_points: Option<YarnPoints>,
}

impl Field {
    pub fn usable(&self) -> bool {
        self.x.is_finite()
            && self.min.is_finite()
            && self.max.is_finite()
            && self.scale.is_finite()
            && self.scale > 0.0
            && self.min <= self.max
    }

    pub fn valid_floors(&self) -> Option<Vec<Floor>> {
        if self.floors.is_empty() || !self.floors.iter().all(valid_floor) {
            return None;
        }
        let mut floors = self.floors.clone();
        floors.sort_by(|a, b| a.left.partial_cmp(&b.left).unwrap_or(Ordering::Equal));
        Some(floors)
    }

    pub fn points(&self) -> Option<YarnPoints> {
        self.yarn_points.filter(|points| {
            [points.near, points.far, points.belly]
                .into_iter()
                .flatten()
                .all(f64::is_finite)
        })
    }
}

fn valid_floor(floor: &Floor) -> bool {
    floor.left.is_finite()
        && floor.right.is_finite()
        && floor.left < floor.right
        && floor.ground.is_finite()
        && floor.top.is_finite()
        && floor.top >= floor.ground
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YarnPoints {
    pub near: [f64; 2],
    pub far: [f64; 2],
    pub belly: [f64; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectorSettings {
    pub life: Life,
    pub doze_ms: f64,
    pub play_idle_stop_ms: f64,
    pub play_max_ms: f64,
    pub yarn_awake_ms: f64,
}

impl Default for DirectorSettings {
    fn default() -> DirectorSettings {
        DirectorSettings {
            life: Life::Lively,
            doze_ms: 20_000.0,
            play_idle_stop_ms: 30_000.0,
            play_max_ms: 120_000.0,
            yarn_awake_ms: 180_000.0,
        }
    }
}

impl DirectorSettings {
    pub fn read(settings: &Map<String, Value>) -> DirectorSettings {
        let defaults = DirectorSettings::default();
        let number = |key: &str| settings.get(key).and_then(Value::as_f64);
        let positive = |key: &str, default: f64| {
            number(key)
                .filter(|value| value.is_finite() && *value > 0.0)
                .unwrap_or(default)
        };
        DirectorSettings {
            life: match settings.get("life").and_then(Value::as_str) {
                Some("calm") => Life::Calm,
                Some("frozen") => Life::Frozen,
                _ => Life::Lively,
            },
            doze_ms: number("dozeMs")
                .filter(|doze| *doze >= 0.0)
                .unwrap_or(defaults.doze_ms),
            play_idle_stop_ms: positive("playIdleStopMs", defaults.play_idle_stop_ms),
            play_max_ms: positive("playMaxMs", defaults.play_max_ms),
            yarn_awake_ms: positive("yarnAwakeMs", defaults.yarn_awake_ms),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Life {
    Lively,
    Calm,
    Frozen,
}
