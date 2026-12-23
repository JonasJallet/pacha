use super::commands::send;
use super::names::with_a;
use super::{
    A, B, PATHS, act, advance, boot, bubbles, deliver, kinds, last_board, last_prefs, outputs,
    process, record, running, session_of, views,
};
use pacha_core::brain::{Action, Output};
use pacha_core::host::{ChangeKind, Wiring};
use pacha_core::memory::T0;
use pacha_core::reader::ProcState;
use pacha_core::time::Millis;
use serde_json::json;

#[test]
fn a_config_file_it_does_not_read_wakes_nothing() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 20_000);
    outputs(&mut brain);
    brain
        .host_mut()
        .put(&PATHS.user_settings, r#"{"size":144}"#);
    let due = brain.next_deadline();
    for name in ["notes.txt", "language-fra.json", "settings.json.bak"] {
        brain
            .host_mut()
            .emit(&PATHS.config, name, ChangeKind::Written);
        deliver(&mut brain);
    }
    assert_eq!(brain.next_deadline(), due);
    advance(&mut brain, 1000);
    assert_eq!(outputs(&mut brain), []);
    brain.stop(brain.host().time());
}

#[test]
fn in_safe_mode_it_knows_the_wiring_but_asks_nothing_about_it() {
    for (wiring, hooked, outdated) in [
        (Wiring::Unhooked, false, false),
        (Wiring::Outdated, true, true),
    ] {
        let mut brain = boot(|world| {
            world.set_wiring(Ok(wiring));
            world.put(&PATHS.marker, "1");
        });
        advance(&mut brain, 5000);
        let seen = outputs(&mut brain);
        assert_eq!(kinds(&seen), Vec::<&str>::new(), "{wiring:?}");
        let prefs = last_prefs(&seen);
        assert_eq!(
            (prefs.hooked, prefs.outdated),
            (Some(hooked), outdated),
            "{wiring:?}"
        );
        brain.stop(brain.host().time());
    }
}

#[test]
fn opening_the_menu_it_forgets_a_session_whose_program_is_gone() {
    let mut brain = boot(with_a);
    advance(&mut brain, 20_000);
    let before = outputs(&mut brain);
    assert!(session_of(&before, A).is_some());
    brain
        .host_mut()
        .set_process(101, Some(process(ProcState::Missing)));
    act(&mut brain, Action::MenuOpened);
    let after = outputs(&mut brain);
    assert_eq!(views(&after), 2);
    assert_eq!(
        last_board(&after).map(|board| board.view.sessions.len()),
        Some(0)
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_session_whose_program_cannot_be_looked_up_stays_until_a_look_succeeds() {
    let mut brain = boot(with_a);
    advance(&mut brain, 20_000);
    brain.host_mut().set_process(101, None);
    let mut opened = |days: i64| {
        advance(&mut brain, days * 86_400_000);
        act(&mut brain, Action::MenuOpened);
        let seen = outputs(&mut brain);
        last_board(&seen).map(|board| board.view.sessions.len())
    };
    assert_eq!(opened(0), Some(1));
    assert_eq!(opened(30), Some(1), "a month later");
    brain
        .host_mut()
        .set_process(101, Some(process(ProcState::Missing)));
    act(&mut brain, Action::MenuOpened);
    let seen = outputs(&mut brain);
    assert_eq!(
        last_board(&seen).map(|board| board.view.sessions.len()),
        Some(0)
    );
    brain.stop(brain.host().time());
}

#[test]
fn asked_to_say_hello_it_says_hello() {
    let mut brain = boot(|_| {});
    send(&mut brain, 1, "hello", None);
    advance(&mut brain, 2000);
    let seen = outputs(&mut brain);
    assert_eq!(kinds(&seen), ["hello"]);
    assert_eq!(
        bubbles(&seen)[0].lines,
        ["Bonjour ! Je garde un œil sur tes sessions."]
    );
    brain.stop(brain.host().time());
}

#[test]
fn an_empty_command_only_refreshes_the_diagnostics_line() {
    let mut brain = boot(|_| {});
    advance(&mut brain, 20_000);
    outputs(&mut brain);
    send(&mut brain, 1, "", None);
    let seen = outputs(&mut brain);
    assert!(matches!(seen.as_slice(), [Output::View(_)]), "{seen:?}");
    assert_eq!(
        last_board(&seen).map(|board| board.health.as_str()),
        Some("dernier événement : à l'instant · aucune erreur")
    );
    assert_eq!(
        brain.next_deadline(),
        Some(brain.host().time() + Millis(2000))
    );
    assert_eq!(
        brain
            .host()
            .text(&format!("{}/command-1.json", PATHS.events)),
        None
    );
    brain.stop(brain.host().time());
}

#[test]
fn a_date_with_a_fraction_keeps_the_nickname_and_is_refreshed_like_any_other() {
    let saved = json!({"version": 1, "names": {
        A: {"name": "Boutique", "seenAt": 1_800_000_000_000.5},
        B: {"name": "Atelier", "seenAt": 1_799_999_997_999.75},
    }});
    let mut brain = boot(|world| {
        with_a(world);
        world.put(&PATHS.names, &saved.to_string());
    });
    assert_eq!(T0, Millis(1_800_000_000_000));
    let seen = outputs(&mut brain);
    assert_eq!(
        session_of(&seen, A).map(|line| line.name.as_str()),
        Some("Boutique")
    );
    let written = format!(
        r#"{{"version":1,"names":{{"{A}":{{"name":"Boutique","seenAt":1800000000000}},"{B}":{{"name":"Atelier","seenAt":1799999997999.75}}}}}}"#
    );
    assert_eq!(brain.host().text(&PATHS.names), Some(written.as_str()));
    brain.stop(brain.host().time());
}

#[test]
fn a_title_is_never_read_outside_its_folder() {
    for (id, name) in [("../../x", "shop"), (A, "stolen")] {
        let mut brain = boot(|world| {
            world.put(
                &format!("{}/101.json", PATHS.registry),
                &record(id, 101, json!({})),
            );
            world.put(
                &format!("/home/.claude/projects/-home-x-Dev-shop/{id}.jsonl"),
                r#"{"aiTitle":"stolen"}"#,
            );
        });
        let seen = outputs(&mut brain);
        let line = session_of(&seen, id);
        assert_eq!(line.map(|line| line.name.as_str()), Some(name), "{id}");
        brain.stop(T0);
    }
}
