use super::hooks::known;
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
    engine.session_title(&A.into(), "Journal title", T0);
    assert_eq!(name(&engine, A), "Rewrite");
}

#[test]
fn two_sessions_of_one_folder_keep_their_numbers_in_discreet_mode() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&record(A, 11), T0);
    engine.registry_record(&record(B, 22), T0);
    engine.set_environment(&discreet(true), T0);
    assert_eq!([name(&engine, A), name(&engine, B)], ["test 11", "test 22"]);
}

#[test]
fn a_line_break_in_the_name_of_a_folder_is_written_out() {
    let cwd = "/home/x/Dev/shop\nvalide ";
    for hides in [false, true] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&discreet(hides), T0);
        engine.registry_record(&derived(A, 11, Some(cwd), "x-11"), T0);
        let alone = session(&engine, A, T0).unwrap();
        assert_eq!(alone.name, "shop‹U+000A›valide ", "{hides}");
        assert_eq!(alone.folder, "shop‹U+000A›valide ", "{hides}");
        engine.registry_record(&derived(B, 22, Some(cwd), "x-22"), T0);
        assert_eq!(name(&engine, A), "shop‹U+000A›valide  11", "{hides}");
    }
}

#[test]
fn a_joined_emoji_keeps_its_code_in_the_name_of_a_folder() {
    for hides in [false, true] {
        let mut engine = new_engine(json!({}));
        engine.set_environment(&discreet(hides), T0);
        let cwd = "/home/x/Dev/👍\u{1f3fb}👨\u{200d}💻";
        engine.registry_record(&derived(A, 11, Some(cwd), "x-11"), T0);
        let line = session(&engine, A, T0).unwrap();
        assert_eq!(line.name, "👍‹U+1F3FB›👨‹U+200D›💻", "{hides}");
        assert_eq!(line.folder, "👍‹U+1F3FB›👨‹U+200D›💻", "{hides}");
    }
}

#[test]
fn the_last_name_and_folder_said_replace_the_ones_before() {
    let mut engine = new_engine(json!({}));
    for (title, folder) in [("Rewrite", "one"), ("Shop", "shop")] {
        let titled = HookEvent {
            cwd: Some(format!("/home/x/Dev/{folder}")),
            title: Some(title.to_owned()),
            ..hook(A, "SessionStart")
        };
        engine.hook_event(&titled, T0);
        engine.session_title(&A.into(), &format!("{title} it"), T0);
    }
    let said = known(&engine, A);
    assert_eq!(said.title.as_deref(), Some("Shop"));
    assert_eq!(said.ai_title.as_deref(), Some("Shop it"));
    assert_eq!(said.cwd.as_deref(), Some("/home/x/Dev/shop"));
    for (folder, number) in [("one", 11), ("two", 12)] {
        let cwd = format!("/home/x/Dev/{folder}");
        let named = derived(B, 222, Some(&cwd), &format!("{folder}-{number}"));
        engine.registry_record(&named, T0);
    }
    for given in ["First", "Second"] {
        let named = RegistryEntry {
            name_source: Some("user".to_owned()),
            ..derived(B, 222, None, given)
        };
        engine.registry_record(&named, T0);
    }
    let read = known(&engine, B);
    assert_eq!(read.cwd.as_deref(), Some("/home/x/Dev/two"));
    assert_eq!(read.derived_name.as_deref(), Some("two-12"));
    assert_eq!(read.given_name.as_deref(), Some("Second"));
}

#[test]
fn the_name_of_a_folder_is_judged_with_the_path_it_comes_from() {
    let shown = "‹U+0441›‹U+043E›‹U+0440›‹U+0443›";
    for (cwd, shown) in [
        ("/home/x/\u{441}\u{43e}\u{440}\u{443}", shown),
        ("/home/x/a\tb", "a‹U+0009›b"),
        ("/home/x/l’outil", "l‹’›outil"),
    ] {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&derived(A, 11, Some(cwd), "x-11"), T0);
        let alone = session(&engine, A, T0).unwrap();
        assert_eq!([alone.name.as_str(), alone.folder.as_str()], [shown; 2]);
    }
}
