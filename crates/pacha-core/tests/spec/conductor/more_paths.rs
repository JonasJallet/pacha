use super::commands::send;
use super::hookup::unhooked;
use super::names::{DAY, names_text, rename, with_a};
use super::window::drop_event;
use super::{
    A, B, PATHS, act, advance, boot, boot_first, health, hook, kinds, logged, outputs, running,
    session_of, world_without_registry,
};
use pacha_core::brain::{Action, Brain, Input, Output};
use pacha_core::director::{Animation, CatCommand, Gesture};
use pacha_core::host::Level;
use pacha_core::memory::{Memory, T0};
use pacha_core::time::Millis;
use serde_json::json;

fn finished_turn() -> Brain<Memory> {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &hook(A, "Stop", json!({})));
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["done"]);
    assert_eq!(session_of(&seen, A).map(|line| line.seen), Some(false));
    brain
}

fn assert_seen(brain: &mut Brain<Memory>) {
    let after = outputs(brain);
    assert_eq!(session_of(&after, A).map(|line| line.seen), Some(true));
    assert!(after.contains(&Output::HideBubble(1)), "{after:?}");
}

#[test]
fn the_mark_of_lost_events_is_cleared_once_read() {
    let mut brain = boot(|world| world.put(&PATHS.overflow, ""));
    assert!(health(&brain).overflow);
    assert!(!brain.host().has(&PATHS.overflow));
    brain.stop(brain.host().time());
}

#[test]
fn without_a_registry_folder_the_sessions_it_remembers_are_kept() {
    let saved = json!({"version": 1, "sessions": [{
        "id": B, "state": "done", "since": T0.0 - 60_000, "pid": 101, "cwd": "/home/x/Dev/garden",
        "derivedName": "garden", "lastEventAt": T0.0 - 60_000
    }]});
    let mut world = world_without_registry();
    world.mkdir(&PATHS.runtime);
    world.put(&PATHS.snapshot, &saved.to_string());
    let mut brain = Brain::start(world, PATHS.clone(), "test", T0);
    let seen = outputs(&mut brain);
    assert_eq!(
        session_of(&seen, B).map(|line| line.name.as_str()),
        Some("garden")
    );
    assert_eq!(health(&brain).last_registry_at, None);
    brain.stop(T0);
}

#[test]
fn a_nickname_too_old_is_also_dropped_from_names_json() {
    let old = names_text(&[(B, "Boutique", T0.0 - 31 * DAY)]);
    let mut brain = boot(|world| world.put(&PATHS.names, &old));
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_text(&[]).as_str())
    );
    brain.stop(brain.host().time());
}

#[test]
fn the_nicknames_of_a_newer_pacha_are_not_used() {
    let newer = json!({"version": 2, "names": {A: {"name": "Boutique", "seenAt": T0.0 - 1000}}})
        .to_string();
    let mut brain = boot(|world| {
        with_a(world);
        world.put(&PATHS.names, &newer);
    });
    let seen = outputs(&mut brain);
    assert_eq!(
        session_of(&seen, A).map(|line| line.name.as_str()),
        Some("shop")
    );
    assert_eq!(brain.host().text(&PATHS.names), Some(newer.as_str()));
    brain.stop(brain.host().time());
}

#[test]
fn a_file_that_is_not_json_is_left_in_the_events_folder() {
    let mut brain = boot(|_| {});
    let text = hook(A, "Stop", json!({}));
    drop_event(&mut brain, "1.json.tmp", &text);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    assert!(session_of(&seen, A).is_none());
    assert_eq!(health(&brain).events, 0);
    assert_eq!(
        brain.host().text(&format!("{}/1.json.tmp", PATHS.events)),
        Some(text.as_str())
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_session_without_a_proper_identifier_cannot_be_renamed() {
    let mut brain = boot(|_| {});
    drop_event(&mut brain, "1.json", &hook("short", "Stop", json!({})));
    advance(&mut brain, 2000);
    rename(&mut brain, "short", "Boutique");
    let seen = outputs(&mut brain);
    assert_eq!(
        session_of(&seen, "short").map(|line| line.name.as_str()),
        Some("shop")
    );
    assert!(!brain.host().has(&PATHS.names));
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_bubble_closed_by_the_user_no_longer_holds_back_the_yarn() {
    let mut brain = finished_turn();
    act(&mut brain, Action::BubbleClosed { id: 1 });
    act(&mut brain, Action::Yarn);
    let after = outputs(&mut brain);
    assert!(after.contains(&Output::StartYarn), "{after:?}");
    brain.stop(brain.host().time());
}

#[test]
fn petted_from_the_window_it_counts_the_announced_session_as_seen() {
    let mut brain = finished_turn();
    act(&mut brain, Action::Pet);
    assert_seen(&mut brain);
    brain.stop(brain.host().time());
}

#[test]
fn petted_from_the_command_line_it_counts_the_announced_session_as_seen() {
    let mut brain = finished_turn();
    send(&mut brain, 2, "pet", None);
    advance(&mut brain, 0);
    assert_seen(&mut brain);
    brain.stop(brain.host().time());
}

#[test]
fn petted_on_the_screen_it_counts_the_announced_session_as_seen() {
    let mut brain = finished_turn();
    let now = brain.host().time();
    brain.handle(Input::Gesture(Gesture::Pet), now);
    assert_seen(&mut brain);
    brain.stop(brain.host().time());
}

#[test]
fn answered_later_the_hookup_question_goes_away() {
    let mut brain = boot(unhooked);
    advance(&mut brain, 2000);
    assert_eq!(kinds(&outputs(&mut brain)), ["hookup"]);
    act(&mut brain, Action::HookupLater);
    let after = outputs(&mut brain);
    assert!(after.contains(&Output::HideBubble(1)), "{after:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_command_it_does_not_know_does_nothing() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 20_000);
    outputs(&mut brain);
    send(&mut brain, 1, "frobnicate", None);
    let seen = outputs(&mut brain);
    assert!(matches!(seen.as_slice(), [Output::View(_)]), "{seen:?}");
    assert_eq!(
        brain.next_deadline(),
        Some(brain.host().time() + Millis(2000))
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    assert!(
        !brain
            .host()
            .has(&format!("{}/command-1.json", PATHS.events))
    );
    brain.stop(brain.host().time());
}

#[test]
fn under_the_pointer_the_awake_cat_tilts_its_head() {
    let mut brain = boot(|_| {});
    drop_event(
        &mut brain,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    advance(&mut brain, 5000);
    outputs(&mut brain);
    let now = brain.host().time();
    brain.handle(Input::Gesture(Gesture::Hover), now);
    assert_eq!(
        outputs(&mut brain),
        [Output::Cat(CatCommand::Play {
            name: Animation::Tilt,
            now: false,
        })]
    );
    brain.stop(brain.host().time());
}

#[test]
fn with_incomplete_shipped_settings_it_does_not_start() {
    let mut brain = boot_first(|world| {
        unhooked(world);
        world.put(&format!("{}/settings.json", PATHS.data), "{}");
    });
    advance(&mut brain, 20_000);
    assert_eq!(
        running(&brain),
        (false, 0, Some("unreadable cat data files".to_owned()))
    );
    assert!(logged(
        &brain,
        Level::Error,
        "[pacha] cannot start: unreadable cat data files"
    ));
    assert_eq!(outputs(&mut brain), [Output::Stopped]);
    assert_eq!(brain.next_deadline(), None);
}
