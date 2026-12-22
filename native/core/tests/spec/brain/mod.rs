mod inputs;
mod scenes;
mod window;

use crate::conductor::{LANGUAGE_FILES, SETTINGS, advance, deliver, outputs};
use pacha_core::brain::{Brain, Input, Output, Point};
use pacha_core::director::Field;
use pacha_core::host::{Hookup, Paths, Wiring};
use pacha_core::memory::Memory;
use pacha_core::time::Millis;
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

pub(crate) const START: Millis = Millis(1_700_000_000_000);

pub(crate) static RUN_CAT: LazyLock<Paths> =
    LazyLock::new(|| Paths::new("/run/cat", "/cfg", "/state", "/claude/sessions", "/data"));

pub(crate) fn fresh() -> Memory {
    fresh_at(START)
}

pub(crate) fn fresh_at(now: Millis) -> Memory {
    let [(_, french), _, _] = LANGUAGE_FILES;
    let mut world = Memory::new(now);
    world.put_at(
        &format!("{}/settings.json", RUN_CAT.data),
        SETTINGS,
        Millis(0),
    );
    world.put_at(
        &format!("{}/languages/fr.json", RUN_CAT.data),
        french,
        Millis(0),
    );
    world.set_default_language(None);
    world.set_wiring(Ok(Wiring::Hooked));
    world.set_hookup(Ok(Hookup {
        ok: true,
        message: "hooked up to Claude Code".to_owned(),
    }));
    world
}

pub(crate) fn game_field() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: None,
        left: None,
        right: None,
        floors: Vec::new(),
        yarn_points: None,
    }
}

pub(crate) fn pointer(x: f64, y: f64) -> Input {
    Input::Pointer(Some(Point { x, y }))
}

pub(crate) fn json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or_default()
}

pub(crate) struct Scene {
    pub(crate) brain: Brain<Memory>,
    pub(crate) views: Vec<(&'static str, Value)>,
    pub(crate) cat: Vec<Value>,
    pub(crate) stopped: usize,
}

impl Scene {
    pub(crate) fn start(world: Memory) -> Scene {
        let now = world.time();
        let brain = Brain::start(world, RUN_CAT.clone(), "test", now);
        let mut scene = Scene {
            brain,
            views: Vec::new(),
            cat: Vec::new(),
            stopped: 0,
        };
        scene.collect();
        scene
    }

    pub(crate) fn booted() -> Scene {
        let mut world = fresh();
        world.mkdir(&RUN_CAT.runtime);
        Scene::start(world)
    }

    pub(crate) fn started() -> Scene {
        let mut scene = Scene::booted();
        scene.advance(500);
        scene
    }

    pub(crate) fn world(&self) -> &Memory {
        self.brain.host()
    }

    pub(crate) fn now(&self) -> Millis {
        self.brain.host().time()
    }

    pub(crate) fn advance(&mut self, ms: i64) {
        advance(&mut self.brain, ms);
        self.collect();
    }

    pub(crate) fn send(&mut self, input: Input) {
        let now = self.now();
        self.brain.handle(input, now);
        self.collect();
    }

    pub(crate) fn drop_event(&mut self, name: &str, text: &str) {
        self.brain.host_mut().drop_file(&RUN_CAT.events, name, text);
        deliver(&mut self.brain);
        self.collect();
    }

    pub(crate) fn stop(&mut self) {
        let now = self.now();
        self.brain.stop(now);
        self.collect();
    }

    pub(crate) fn probe(&self) -> Value {
        json(&self.brain.probe())
    }

    pub(crate) fn methods(&self) -> Vec<&'static str> {
        self.views.iter().map(|(method, _)| *method).collect()
    }

    pub(crate) fn calls(&self, wanted: &str) -> Vec<&Value> {
        self.views
            .iter()
            .filter(|(method, _)| *method == wanted)
            .map(|(_, payload)| payload)
            .collect()
    }

    pub(crate) fn bubbles(&self) -> Vec<&Value> {
        self.calls("showBubble")
    }

    pub(crate) fn last(&self, wanted: &str) -> Option<&Value> {
        self.calls(wanted).last().copied()
    }

    pub(crate) fn commands(&self, kind: &str) -> Vec<&Value> {
        self.cat
            .iter()
            .filter(|command| command.get("type").and_then(Value::as_str) == Some(kind))
            .collect()
    }

    pub(crate) fn names(&self, kind: &str) -> Vec<String> {
        self.commands(kind)
            .into_iter()
            .filter_map(|command| command.get("name").and_then(Value::as_str))
            .map(str::to_owned)
            .collect()
    }

    fn collect(&mut self) {
        for output in outputs(&mut self.brain) {
            self.record(&output);
        }
    }

    fn record(&mut self, output: &Output) {
        let method = match output {
            Output::Cat(command) => {
                self.cat.push(json(command));
                return;
            }
            Output::Stopped => {
                self.stopped += 1;
                return;
            }
            Output::Create(_) => "create",
            Output::View(_) => "update",
            Output::ShowBubble(_) => "showBubble",
            Output::HideBubble(_) => "hideBubble",
            Output::StartPlay => "startPlay",
            Output::StartYarn => "startYarn",
            Output::ResetHome => "resetHome",
            Output::Settings(_) => "applySettings",
            Output::Prefs(_) => "applyPrefs",
            Output::Destroy => "destroy",
        };
        let payload = json(output).get("value").cloned().unwrap_or_default();
        self.views.push((method, payload));
    }
}
