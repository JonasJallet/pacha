use super::{PATHS, advance, boot, boot_first, kinds, outputs, world_without_registry};
use pacha_core::brain::{Board, Brain, Creation, Output, Probe};
use pacha_core::conductor::Home;
use pacha_core::engine::Pose;
use pacha_core::memory::{Memory, T0};
use serde_json::json;

fn created(outputs: &[Output]) -> Option<&Creation> {
    outputs.iter().find_map(|output| match output {
        Output::Create(creation) => Some(creation),
        _ => None,
    })
}

fn last_board(outputs: &[Output]) -> Option<&Board> {
    outputs.iter().rev().find_map(|output| match output {
        Output::View(board) => Some(board),
        _ => None,
    })
}

fn watched(brain: &Brain<Memory>) -> Vec<String> {
    let mut folders: Vec<String> = brain
        .host()
        .watched()
        .into_iter()
        .map(str::to_owned)
        .collect();
    folders.sort();
    folders
}

fn sorted(folders: &[&str]) -> Vec<String> {
    let mut folders: Vec<String> = folders.iter().map(|&folder| folder.to_owned()).collect();
    folders.sort();
    folders
}

#[expect(
    clippy::panic,
    reason = "a cat gone before the test reads it is a broken test"
)]
fn running(brain: &Brain<Memory>) -> (bool, u64, Option<String>) {
    match brain.probe() {
        Probe::Running {
            alive,
            errors,
            last_error,
            ..
        } => (alive, errors, last_error),
        Probe::Gone => panic!("the cat is gone"),
    }
}

#[test]
fn on_the_first_start_it_creates_its_folders_and_the_view_and_says_hello() {
    let mut brain = boot_first(|_| {});
    for folder in [&PATHS.events, &PATHS.status, &PATHS.config, &PATHS.state] {
        assert!(brain.host().has(folder), "folder {folder}");
    }
    let mut seen = outputs(&mut brain);
    let view = created(&seen).expect("view built");
    assert_eq!(view.settings["size"], json!(128));
    assert!(!view.safe);
    assert_eq!(view.home, None);
    assert_eq!(
        watched(&brain),
        sorted(&[&PATHS.config, &PATHS.events, &PATHS.registry])
    );
    assert_eq!(
        kinds(&seen),
        Vec::<&str>::new(),
        "no bubble before the settle delay"
    );
    advance(&mut brain, 1000);
    seen.extend(outputs(&mut brain));
    assert_eq!(kinds(&seen), ["hello"]);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn no_hello_when_the_cat_has_already_run() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 5000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), Vec::<&str>::new());
    assert_eq!(last_board(&seen).expect("a view").view.pose, Pose::Hidden);
    brain.stop(brain.host().time());
}

#[test]
fn without_a_registry_folder_it_does_not_watch_it_and_says_so() {
    let mut world = world_without_registry();
    world.mkdir(&PATHS.runtime);
    let mut brain = Brain::start(world, PATHS.clone(), "test", T0);
    assert_eq!(watched(&brain), sorted(&[&PATHS.config, &PATHS.events]));
    let probe = serde_json::to_value(brain.probe()).unwrap();
    assert_eq!(probe["health"]["registryFound"], json!(false));
    let seen = outputs(&mut brain);
    let health = &last_board(&seen).expect("a view").health;
    assert!(
        health.contains("registre des sessions introuvable"),
        "{health}"
    );
    brain.stop(T0);
}

#[test]
fn unreadable_data_prevents_the_start_without_an_exception() {
    let mut brain = boot(|world| {
        world.put(&format!("{}/languages/fr.json", PATHS.data), "{broken");
    });
    let seen = outputs(&mut brain);
    assert!(created(&seen).is_none());
    let (alive, _, _) = running(&brain);
    assert!(!alive);
    let failures = brain.host().failures();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("cannot start"), "{}", failures[0]);
    assert_eq!(
        seen.iter()
            .filter(|output| matches!(output, Output::Stopped))
            .count(),
        1
    );
}

#[test]
fn the_user_settings_and_preferences_are_read_at_start() {
    let mut brain = boot(|world| {
        world.put(&PATHS.user_settings, r#"{"size":144}"#);
        world.put(
            &PATHS.prefs,
            r#"{"discreet":true,"quiet":true,"home":0.25}"#,
        );
    });
    let seen = outputs(&mut brain);
    let view = created(&seen).expect("view built");
    assert_eq!(view.settings["size"], json!(144));
    assert_eq!(
        view.home,
        Some(Home {
            screen: None,
            fraction: 0.25
        }),
        "the old number: a fraction on the primary screen"
    );
    let state = &last_board(&seen).expect("a view").view;
    assert!(state.discreet);
    assert!(state.quiet);
    brain.stop(T0);
}
