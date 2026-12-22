use super::{A, B, T0, discreet, hook, new_engine, record, session};
use pacha_core::engine::Engine;
use pacha_core::reader::{HookEvent, RegistryEntry};
use serde_json::json;

fn name(engine: &Engine, session_id: &str) -> String {
    session(engine, session_id, T0).map_or_default(|line| line.name)
}

fn derived(session_id: &str, pid: u64, cwd: Option<&str>, name: &str) -> RegistryEntry {
    RegistryEntry {
        cwd: cwd.map(str::to_owned),
        name: Some(name.to_owned()),
        ..record(session_id, pid)
    }
}

#[test]
fn a_session_without_a_folder_is_called_session_and_never_numbered() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&derived(A, 11, None, "x-11"), T0);
    engine.registry_record(&derived(B, 22, None, "x-22"), T0);
    assert_eq!([name(&engine, A), name(&engine, B)], ["session", "session"]);
}

#[test]
fn the_number_of_a_session_is_the_digits_after_the_last_dash() {
    for (known, shown) in [
        ("my-app-12", "test 12"),
        ("test-", "test"),
        ("test-1a", "test"),
        ("11", "test"),
    ] {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&derived(A, 111, Some("/home/x/Dev/test"), known), T0);
        engine.registry_record(&record(B, 222), T0);
        assert_eq!(name(&engine, A), shown, "{known}");
    }
}

#[test]
fn a_name_keeps_thirty_two_characters_in_plain_and_in_discreet_mode() {
    let letters = "abcdefghij".repeat(4);
    let whole = letters[..32].to_owned();
    let cut = format!("{}…", &letters[..31]);
    for (length, shown) in [(32, whole), (33, cut)] {
        let long = &letters[..length];
        let mut engine = new_engine(json!({}));
        let folder = format!("/home/x/{long}");
        let given = RegistryEntry {
            name_source: Some("user".to_owned()),
            ..derived(B, 222, Some("/home/x/b"), long)
        };
        engine.registry_record(&derived(A, 111, Some(&folder), "x-11"), T0);
        engine.registry_record(&given, T0);
        assert_eq!([name(&engine, A), name(&engine, B)], [&*shown, &*shown]);
        engine.set_environment(&discreet(true), T0);
        assert_eq!(name(&engine, A), shown);
    }
}

#[test]
fn the_title_of_the_session_comes_before_the_one_read_in_its_journal() {
    let mut engine = new_engine(json!({}));
    let titled = HookEvent {
        title: Some("Rewrite".to_owned()),
        ..hook(A, "SessionStart")
    };
    engine.hook_event(&titled, T0);
    engine.session_title(A, "Journal title", T0);
    assert_eq!(name(&engine, A), "Rewrite");
}
