use super::{A, B, PATHS, act, advance, boot, deliver, hook, outputs, record, running, session_of};
use pacha_core::brain::{Action, Brain, Output};
use pacha_core::memory::{Memory, T0};
use pacha_core::time::Millis;
use serde_json::{Value, json};

pub(super) const DAY: i64 = 24 * 3600 * 1000;
const HOUR: i64 = 3600 * 1000;

pub(super) fn with_a(world: &mut Memory) {
    world.put(
        &format!("{}/101.json", PATHS.registry),
        &record(A, 101, json!({})),
    );
}

pub(super) fn rename(brain: &mut Brain<Memory>, session_id: &str, name: &str) {
    act(
        brain,
        Action::Rename {
            session_id: session_id.to_owned(),
            name: name.to_owned(),
        },
    );
}

fn shown_name(outputs: &[Output]) -> String {
    session_of(outputs, A).map_or_default(|line| line.name.clone())
}

pub(super) fn names_text(entries: &[(&str, &str, i64)]) -> String {
    let names: serde_json::Map<String, Value> = entries
        .iter()
        .map(|&(id, name, seen_at)| (id.to_owned(), json!({"name": name, "seenAt": seen_at})))
        .collect();
    json!({"version": 1, "names": names}).to_string()
}

fn seen_at(brain: &Brain<Memory>) -> Value {
    brain
        .host()
        .json(&PATHS.names)
        .and_then(|file| file.get("names")?.get(A)?.get("seenAt").cloned())
        .unwrap_or(Value::Null)
}

#[test]
fn a_rename_shows_the_nickname_and_keeps_it_in_names_json() {
    let mut brain = boot(with_a);
    rename(&mut brain, A, "  Boutique en ligne  ");
    let seen = outputs(&mut brain);
    assert_eq!(shown_name(&seen), "Boutique en ligne");
    let now = brain.host().time().0;
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_text(&[(A, "Boutique en ligne", now)]).as_str())
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn the_nicknames_come_back_at_the_next_start() {
    let mut brain = boot(|world| {
        with_a(world);
        let saved = json!({"version": 1, "names": {
            A: {"name": "Boutique en ligne", "seenAt": T0.0 - 29 * DAY},
            B: {"name": "Vieille session", "seenAt": T0.0 - 31 * DAY},
        }});
        world.put(&PATHS.names, &saved.to_string());
    });
    let seen = outputs(&mut brain);
    assert_eq!(shown_name(&seen), "Boutique en ligne");
    let now = brain.host().time().0;
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_text(&[(A, "Boutique en ligne", now)]).as_str())
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_rename_to_an_empty_name_removes_the_nickname() {
    let mut brain = boot(with_a);
    rename(&mut brain, A, "Boutique en ligne");
    rename(&mut brain, A, "   ");
    let seen = outputs(&mut brain);
    assert_eq!(shown_name(&seen), "shop");
    assert_eq!(
        brain.host().text(&PATHS.names),
        Some(names_text(&[]).as_str())
    );
    brain.stop(brain.host().time());
}

#[test]
fn an_invalid_rename_changes_nothing() {
    let mut brain = boot(with_a);
    let long = "x".repeat(33);
    for (session_id, name) in [
        (A, long.as_str()),
        (A, "a\u{7}b"),
        (B, "Inconnue"),
        ("../x", "Mal formée"),
    ] {
        rename(&mut brain, session_id, name);
    }
    let seen = outputs(&mut brain);
    assert!(!brain.host().has(&PATHS.names));
    assert_eq!(shown_name(&seen), "shop");
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_nickname_may_use_thirty_two_characters_accents_included() {
    let mut brain = boot(with_a);
    let name = "é".repeat(32);
    rename(&mut brain, A, &name);
    let seen = outputs(&mut brain);
    assert_eq!(shown_name(&seen), name);
    brain.stop(brain.host().time());
}

#[test]
fn a_damaged_names_json_is_ignored() {
    let damaged = [
        "{broken".to_owned(),
        json!({"version": 2}).to_string(),
        json!({"version": 1, "names": {A: {"name": 7, "seenAt": T0.0}}}).to_string(),
    ];
    for text in damaged {
        let mut brain = boot(|world| {
            with_a(world);
            world.put(&PATHS.names, &text);
        });
        assert_eq!(shown_name(&outputs(&mut brain)), "shop", "{text}");
        let (_, errors, last_error) = running(&brain);
        assert_eq!(errors, 0, "{text}: {last_error:?}");
        rename(&mut brain, A, "Boutique");
        let now = brain.host().time().0;
        assert_eq!(
            brain.host().text(&PATHS.names),
            Some(names_text(&[(A, "Boutique", now)]).as_str()),
            "{text}"
        );
        brain.stop(brain.host().time());
    }
}

#[test]
fn a_names_json_from_a_newer_pacha_is_left_alone() {
    let newer =
        json!({"version": 2, "names": {A: {"name": "Boutique", "seenAt": T0.0, "color": "red"}}})
            .to_string();
    let mut brain = boot(|world| {
        with_a(world);
        world.put(&PATHS.names, &newer);
    });
    assert_eq!(brain.host().text(&PATHS.names), Some(newer.as_str()));
    brain.stop(brain.host().time());
}

#[test]
fn a_renamed_session_that_keeps_running_keeps_its_date_fresh() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    rename(&mut brain, A, "Boutique");
    let later = brain.host().time() + Millis(2 * HOUR);
    brain.host_mut().set_time(later);
    brain
        .host_mut()
        .drop_file(&PATHS.events, "2.json", &hook(A, "Stop", json!({})));
    deliver(&mut brain);
    advance(&mut brain, 2500);
    assert_eq!(seen_at(&brain), json!(T0.0 + 2 * HOUR + 100));
    let end = brain.host().time() + Millis(3 * DAY);
    brain.host_mut().set_time(end);
    brain.stop(end);
    assert_eq!(seen_at(&brain), json!(end.0));
}

#[test]
fn the_end_of_a_renamed_session_refreshes_its_date() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    rename(&mut brain, A, "Boutique");
    let later = brain.host().time() + Millis(10 * DAY);
    brain.host_mut().set_time(later);
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook(A, "SessionEnd", json!({"reason": "exit"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 100);
    assert_eq!(seen_at(&brain), json!(T0.0 + 10 * DAY + 100));
    brain.stop(brain.host().time());
}
