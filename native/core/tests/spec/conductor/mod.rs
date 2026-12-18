mod deadlines;
mod start;

use pacha_core::brain::{Brain, Input, Output};
use pacha_core::host::Paths;
use pacha_core::memory::{Memory, T0};
use pacha_core::time::Millis;
use std::sync::LazyLock;

pub(crate) static PATHS: LazyLock<Paths> = LazyLock::new(|| {
    Paths::new(
        "/run/pacha",
        "/config/pacha",
        "/state/pacha",
        "/home/.claude/sessions",
        "/app/data",
    )
});

const SETTINGS: &str = include_str!("../../../../../data/settings.json");
const LANGUAGES: [(&str, &str); 3] = [
    ("fr", include_str!("../../../../../data/languages/fr.json")),
    ("en", include_str!("../../../../../data/languages/en.json")),
    ("ja", include_str!("../../../../../data/languages/ja.json")),
];

pub(crate) fn world_without_registry() -> Memory {
    let mut world = Memory::new(T0);
    world.put(&format!("{}/settings.json", PATHS.data), SETTINGS);
    for (code, text) in LANGUAGES {
        world.put(&format!("{}/languages/{code}.json", PATHS.data), text);
    }
    world
}

pub(crate) fn world() -> Memory {
    let mut world = world_without_registry();
    world.mkdir(&PATHS.registry);
    world
}

pub(crate) fn boot(prepare: impl FnOnce(&mut Memory)) -> Brain<Memory> {
    let mut world = world();
    world.mkdir(&PATHS.runtime);
    prepare(&mut world);
    let now = world.time();
    Brain::start(world, PATHS.clone(), "test", now)
}

pub(crate) fn boot_first(prepare: impl FnOnce(&mut Memory)) -> Brain<Memory> {
    let mut world = world();
    prepare(&mut world);
    let now = world.time();
    Brain::start(world, PATHS.clone(), "test", now)
}

pub(crate) fn advance(brain: &mut Brain<Memory>, ms: i64) {
    let target = brain.host().time() + Millis(ms);
    for _ in 0..2000 {
        let Some(due) = brain.next_deadline().filter(|due| *due <= target) else {
            break;
        };
        let now = due.max(brain.host().time());
        brain.host_mut().set_time(now);
        brain.handle(Input::Timer, now);
    }
    brain.host_mut().set_time(target);
}

pub(crate) fn outputs(brain: &mut Brain<Memory>) -> Vec<Output> {
    std::iter::from_fn(|| brain.poll_output()).collect()
}

pub(crate) fn kinds(outputs: &[Output]) -> Vec<&'static str> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::ShowBubble(bubble) => Some(bubble.kind.name()),
            _ => None,
        })
        .collect()
}
