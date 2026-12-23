use super::{
    A, B, T0, advance, bubbles, discreet, hook, kinds, new_engine, permission, record, session,
    settings,
};
use pacha_core::engine::{BubbleKind, Effect, Engine};
use pacha_core::ids::{Nickname, SessionId};
use pacha_core::reader::{HookEvent, RegistryEntry, last_ai_title};
use serde_json::json;

const PRIVATE_CWD: &str = "/home/x/Dev/private";

fn private(session_id: &str, pid: u64) -> RegistryEntry {
    RegistryEntry {
        cwd: Some(PRIVATE_CWD.to_owned()),
        name: Some("private-79".to_owned()),
        ..record(session_id, pid)
    }
}

#[test]
fn without_a_title_the_folder_without_the_registry_number() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "private");
}

#[test]
fn the_claude_code_title_replaces_the_folder_number_name() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.session_title(&A.into(), "Resume previous session", T0);
    assert_eq!(
        session(&engine, A, T0).unwrap().name,
        "Resume previous session"
    );
}

#[test]
fn two_sessions_in_the_same_folder_without_a_title_the_folder_and_their_number() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.registry_record(
        &RegistryEntry {
            cwd: Some(PRIVATE_CWD.to_owned()),
            name: Some("private-80".to_owned()),
            ..record(B, 102)
        },
        T0,
    );
    let names = [A, B].map(|id| session(&engine, id, T0).unwrap().name);
    assert_eq!(names, ["private 79", "private 80"]);
}

#[test]
fn a_name_given_to_the_session_comes_before_the_title() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            name: Some("My rewrite".to_owned()),
            name_source: Some("user".to_owned()),
            ..private(A, 101)
        },
        T0,
    );
    engine.session_title(&A.into(), "Resume previous session", T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "My rewrite");
}

#[test]
fn in_discreet_mode_the_folder_only() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    engine.registry_record(&private(A, 101), T0);
    engine.session_title(&A.into(), "Invoice rewrite for a private client", T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "private");
}

#[test]
fn the_title_is_read_at_the_end_of_the_journal_the_last_one_quotes_included() {
    let journal = [
        r#"{"type":"user","message":"hello"}"#,
        r#"{"type":"ai-title","aiTitle":"First title","sessionId":"x"}"#,
        r#"{"type":"assistant"}"#,
        r#"{"type":"ai-title","aiTitle":"The \"polite\" cat and its sounds","sessionId":"x"}"#,
    ]
    .join("\n");
    assert_eq!(
        last_ai_title(&journal).as_deref(),
        Some("The \"polite\" cat and its sounds")
    );
    assert_eq!(last_ai_title(r#"{"type":"user"}"#), None);
    assert_eq!(
        last_ai_title(r#""aiTitle":"cut in the mid"#),
        None,
        "a title cut off by reading only the end does not count"
    );
}

#[test]
fn a_nickname_given_in_pacha_comes_before_every_other_name() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(
        &RegistryEntry {
            name: Some("My rewrite".to_owned()),
            name_source: Some("user".to_owned()),
            ..private(A, 101)
        },
        T0,
    );
    engine.session_title(&A.into(), "Resume previous session", T0);
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    assert_eq!(session(&engine, A, T0).unwrap().name, "Boutique en ligne");
    assert_eq!(
        session(&engine, A, T0)
            .unwrap()
            .nickname
            .as_ref()
            .map(Nickname::as_str),
        Some("Boutique en ligne")
    );
}

#[test]
fn a_nickname_of_emoji_is_shown_whole() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.set_nickname(&A.into(), Nickname::read(&"🐱".repeat(20)));
    assert_eq!(session(&engine, A, T0).unwrap().name, "🐱".repeat(20));
}

#[test]
fn a_nickname_is_cut_only_when_writing_it_out_makes_it_too_long() {
    let letters = |count: usize| "a".repeat(count);
    for (nickname, shown) in [
        (letters(32), letters(32)),
        (
            format!("\u{202e}{}", letters(24)),
            format!("‹U+202E›{}", letters(24)),
        ),
        (
            format!("\u{202e}{}", letters(25)),
            format!("‹U+202E›{}…", letters(23)),
        ),
        (
            "\u{202e}".repeat(32),
            "‹U+202E›‹U+202E›‹U+202E›‹U+202E…".to_owned(),
        ),
    ] {
        let mut engine = new_engine(json!({}));
        engine.registry_record(&private(A, 101), T0);
        engine.set_nickname(&A.into(), Nickname::read(&nickname));
        let line = session(&engine, A, T0).unwrap();
        assert_eq!(line.name, shown);
        assert_eq!(
            line.nickname.as_ref().map(Nickname::as_str),
            Some(&*nickname)
        );
    }
}

#[test]
fn a_joined_emoji_is_drawn_in_every_name_that_was_given() {
    let letters = |count: usize| "a".repeat(count);
    let cases = [
        ("👨\u{200d}💻 API".to_owned(), "👨💻 API".to_owned()),
        (
            "❤\u{fe0f}\u{200d}🔥 API".to_owned(),
            "❤\u{fe0f}🔥 API".to_owned(),
        ),
        (
            format!("👨\u{200d}💻{}", letters(28)),
            format!("👨💻{}", letters(28)),
        ),
        (
            "👩\u{1f3fb}\u{200d}💻 API".to_owned(),
            "👩💻 API".to_owned(),
        ),
        ("👍\u{1f3ff} API".to_owned(), "👍 API".to_owned()),
        ("a\u{1f3fb}b".to_owned(), "a‹U+1F3FB›b".to_owned()),
        ("a\u{200d}b".to_owned(), "a‹U+200D›b".to_owned()),
        ("👨\u{200d}rm".to_owned(), "👨‹U+200D›rm".to_owned()),
    ];
    for (given, shown) in cases {
        let named = |name_source: Option<&str>, title: Option<&str>| {
            let mut engine = new_engine(json!({}));
            let entry = RegistryEntry {
                name: Some(given.clone()),
                name_source: name_source.map(str::to_owned),
                ..private(A, 101)
            };
            engine.registry_record(&entry, T0);
            let titled = HookEvent {
                title: title.map(str::to_owned),
                cwd: Some(PRIVATE_CWD.to_owned()),
                ..hook(A, "SessionStart")
            };
            engine.hook_event(&titled, T0);
            engine
        };
        let name = |engine: &Engine| session(engine, A, T0).unwrap().name;
        assert_eq!(name(&named(Some("user"), None)), shown, "given");
        assert_eq!(name(&named(None, Some(&given))), shown, "title");
        let mut read = named(None, None);
        read.session_title(&A.into(), &given, T0);
        assert_eq!(name(&read), shown, "journal");
        let mut renamed = named(None, None);
        renamed.set_nickname(&A.into(), Nickname::read(&given));
        assert_eq!(name(&renamed), shown, "nickname");
        let raw = session(&renamed, A, T0).unwrap().nickname;
        assert_eq!(raw.as_ref().map(Nickname::as_str), Some(&*given));
    }
}

#[test]
fn a_nickname_of_joined_emoji_is_shown_whole() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.set_nickname(&A.into(), Nickname::read(&"👨\u{200d}💻".repeat(10)));
    assert_eq!(session(&engine, A, T0).unwrap().name, "👨💻".repeat(10));
}

#[test]
fn an_empty_nickname_gives_back_the_name_from_claude() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    engine.set_nickname(&A.into(), None);
    assert_eq!(session(&engine, A, T0).unwrap().name, "private");
    assert_eq!(session(&engine, A, T0).unwrap().nickname, None);
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    engine.set_nickname(&A.into(), None);
    assert_eq!(session(&engine, A, T0).unwrap().nickname, None);
}

#[test]
fn in_discreet_mode_the_nickname_is_hidden_like_the_titles() {
    let mut engine = new_engine(json!({}));
    engine.set_environment(&discreet(true), T0);
    engine.registry_record(&private(A, 101), T0);
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    assert_eq!(session(&engine, A, T0).unwrap().name, "private");
    assert_eq!(session(&engine, A, T0).unwrap().nickname, None);
    assert!(engine.view(T0).discreet);
}

#[test]
fn a_nickname_set_before_its_session_is_known_applies_when_it_appears() {
    let mut engine = new_engine(json!({}));
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    engine.registry_record(&private(A, 101), T0);
    assert_eq!(session(&engine, A, T0).unwrap().name, "Boutique en ligne");
}

#[test]
fn a_bubble_about_a_renamed_session_uses_its_nickname() {
    let mut engine = new_engine(json!({}));
    engine.registry_record(&private(A, 101), T0);
    engine.set_nickname(&A.into(), Nickname::read("Boutique en ligne"));
    engine.hook_event(
        &HookEvent {
            tool: Some("Bash".to_owned()),
            tool_detail: "npm test".to_owned(),
            cwd: Some(PRIVATE_CWD.to_owned()),
            ..hook(A, "PermissionRequest")
        },
        T0,
    );
    let bubble = bubbles(&advance(&mut engine, T0 + settings(json!({})).settle_ms))[0].clone();
    assert!(bubble.lines[0].contains("Boutique en ligne"));
}

#[test]
fn a_title_for_an_unknown_session_changes_nothing() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.drain_effects();
    engine.session_title(&B.into(), "Invoice rewrite", T0 + settle);
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    let ids: Vec<SessionId> = engine
        .view(T0 + settle)
        .sessions
        .into_iter()
        .map(|line| line.id)
        .collect();
    assert_eq!(ids, [A]);
    engine.tick(T0 + settle);
    assert_eq!(
        kinds(&bubbles(&engine.drain_effects())),
        [BubbleKind::Permission]
    );
}

#[test]
fn a_blank_title_changes_nothing() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.session_title(&A.into(), "Invoice rewrite", T0);
    engine.drain_effects();
    engine.session_title(&A.into(), " \n\t ", T0 + settle);
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert_eq!(
        session(&engine, A, T0 + settle).unwrap().name,
        "Invoice rewrite"
    );
    engine.tick(T0 + settle);
    assert_eq!(
        kinds(&bubbles(&engine.drain_effects())),
        [BubbleKind::Permission]
    );
}

#[test]
fn the_same_title_twice_changes_nothing() {
    let settle = settings(json!({})).settle_ms;
    let mut engine = new_engine(json!({}));
    engine.hook_event(&permission(A), T0);
    engine.session_title(&A.into(), "Invoice rewrite", T0);
    engine.drain_effects();
    engine.session_title(&A.into(), "Invoice rewrite", T0 + settle);
    assert_eq!(engine.drain_effects(), Vec::<Effect>::new());
    assert_eq!(
        session(&engine, A, T0 + settle).unwrap().name,
        "Invoice rewrite"
    );
    engine.tick(T0 + settle);
    assert_eq!(
        kinds(&bubbles(&engine.drain_effects())),
        [BubbleKind::Permission]
    );
}
