use super::{
    A, BOOT, Boot, LANGUAGE_FILES, PATHS, act, advance, boot, boot_with, bubbles, created, deliver,
    hook, last_board, last_prefs, outputs, running, session_of,
};
use pacha_core::basics;
use pacha_core::brain::{Action, Brain, Output};
use pacha_core::conductor::{ViewPrefs, system_language};
use pacha_core::languages;
use pacha_core::memory::Memory;
use pacha_core::text::Format;
use pacha_core::time::{Millis, format_duration};
use serde_json::{Value, json};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

#[expect(
    clippy::expect_used,
    reason = "a language without its shipped file is a broken test"
)]
fn file(code: &str) -> Value {
    LANGUAGE_FILES
        .into_iter()
        .find(|(name, _)| *name == code)
        .and_then(|(_, text)| basics::parse(text))
        .expect("a shipped language file")
}

fn entry(code: &str, pointer: &str) -> Value {
    file(code).pointer(pointer).cloned().unwrap_or(Value::Null)
}

fn format_of(code: &str) -> Format {
    Format::read(&entry(code, "/format"))
}

fn duration(ms: i64, format: &Format) -> String {
    format_duration(Millis(ms), format)
}

fn chosen(prefs: &ViewPrefs) -> [&str; 3] {
    [
        prefs.language.as_str(),
        prefs.language_shown.as_str(),
        prefs.language_system.as_str(),
    ]
}

fn language(brain: &mut Brain<Memory>, value: &str) {
    act(
        brain,
        Action::Language {
            value: value.to_owned(),
        },
    );
}

fn permission() -> String {
    hook(
        A,
        "PermissionRequest",
        json!({"tool_name": "Bash", "tool_input": {"command": "npm test"}}),
    )
}

fn drop_event(brain: &mut Brain<Memory>, text: &str) {
    brain.host_mut().drop_file(&PATHS.events, "1.json", text);
    deliver(brain);
}

fn hidden(outputs: &[Output]) -> usize {
    outputs
        .iter()
        .filter(|output| matches!(output, Output::HideBubble(_)))
        .count()
}

fn status_line(outputs: &[Output]) -> Option<&str> {
    last_board(outputs).map(|board| board.health.as_str())
}

fn personal(world: &mut Memory, value: &Value) {
    world.put(
        &format!("{}/language-fr.json", PATHS.config),
        &value.to_string(),
    );
}

fn variables(text: &str) -> String {
    let word = |unit: u8| unit.is_ascii_alphanumeric() || unit == b'_';
    let mut found = Vec::new();
    let mut rest = text.as_bytes();
    while let Some(open) = rest.iter().position(|unit| *unit == b'{') {
        let after = rest.get(open + 1..).unwrap_or_default();
        let length = after.iter().take_while(|unit| word(**unit)).count();
        if length > 0 && after.get(length) == Some(&b'}') {
            found.push(
                String::from_utf8_lossy(after.get(..length).unwrap_or_default()).into_owned(),
            );
            rest = after.get(length + 1..).unwrap_or_default();
        } else {
            rest = after;
        }
    }
    found.sort_unstable();
    found.join(",")
}

fn differences(source: &Value, other: &Value, path: &str) -> Vec<String> {
    match source {
        Value::String(source) => match other.as_str() {
            Some(other) if !basics::trim(other).is_empty() => {
                let (wanted, given) = (variables(source), variables(other));
                if wanted == given {
                    Vec::new()
                } else {
                    vec![format!(
                        "{path}: variables {{{given}}} instead of {{{wanted}}}"
                    )]
                }
            }
            _ => vec![format!("{path}: text expected")],
        },
        Value::Array(items) => {
            let Some(other) = other.as_array().filter(|other| !other.is_empty()) else {
                return vec![format!("{path}: non-empty list expected")];
            };
            let reference = json!(items.iter().find_map(Value::as_str).unwrap_or_default());
            other
                .iter()
                .enumerate()
                .flat_map(|(index, item)| {
                    differences(&reference, item, &format!("{path}[{index}]"))
                })
                .collect()
        }
        Value::Object(source) => {
            let Some(other) = other.as_object() else {
                return vec![format!("{path}: object expected")];
            };
            let mut found = Vec::new();
            for (key, value) in source {
                match other.get(key) {
                    None => found.push(format!("{path}.{key}: missing")),
                    Some(item) => found.extend(differences(value, item, &format!("{path}.{key}"))),
                }
            }
            found.extend(
                other
                    .keys()
                    .filter(|key| !source.contains_key(*key))
                    .map(|key| format!("{path}.{key}: extra")),
            );
            found
        }
        _ => Vec::new(),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn same_keys_and_variables_as_french(code: &str) {
    let generated: Vec<&str> = languages::ALL
        .into_iter()
        .map(|language| language.code)
        .filter(|language| *language != languages::SOURCE)
        .collect();
    assert_eq!(generated, ["en", "ja"], "one test per language but French");
    let found = differences(&file(languages::SOURCE), &file(code), "");
    let found: Vec<&str> = found
        .iter()
        .map(String::as_str)
        .filter(|line| !line.starts_with(".language"))
        .collect();
    assert_eq!(found, Vec::<&str>::new(), "{code}");
}

#[test]
fn durations_in_english() {
    let en = format_of("en");
    assert_eq!(duration(30 * 1000, &en), "just now");
    assert_eq!(duration(12 * MINUTE, &en), "12 min");
    assert_eq!(duration(65 * MINUTE, &en), "1 h 05");
    assert_eq!(duration(26 * HOUR, &en), "1 d 2 h");
    assert_eq!(duration(3 * DAY, &en), "3 d");
}

#[test]
fn durations_in_japanese() {
    let ja = format_of("ja");
    assert_eq!(duration(30 * 1000, &ja), "たった今");
    assert_eq!(duration(12 * MINUTE, &ja), "12分");
    assert_eq!(duration(65 * MINUTE, &ja), "1時間05分");
    assert_eq!(duration(26 * HOUR, &ja), "1日2時間");
    assert_eq!(duration(3 * DAY, &ja), "3日");
}

#[test]
fn without_a_format_durations_fall_back_to_english() {
    let none = Format::default();
    assert_eq!(duration(12 * MINUTE, &none), "12 min");
    assert_eq!(duration(65 * MINUTE, &none), "1 h 05");
    assert_eq!(duration(26 * HOUR, &none), "1 d 2 h");
    assert_eq!(
        duration(30 * 1000, &format_of("en")),
        duration(30 * 1000, &none)
    );
}

#[test]
fn the_system_one_if_pacha_speaks_it_otherwise_english() {
    let cases = [
        ("ja_JP.UTF-8", "ja"),
        ("ja_JP.eucJP", "ja"),
        ("fr_FR.UTF-8", "fr"),
        ("fr_CA", "fr"),
        ("en_GB.UTF-8", "en"),
        ("de_DE.UTF-8", "en"),
        ("pt_BR", "en"),
        ("C", "en"),
        ("C.UTF-8", "en"),
        ("POSIX", "en"),
        ("", "en"),
    ];
    for (locale, expected) in cases {
        assert_eq!(system_language(Some(locale)), expected, "{locale}");
    }
    assert_eq!(system_language(None), "en");
}

#[test]
fn english_on_install_even_on_a_french_system() {
    let options = Boot {
        first_run: true,
        start_language: None,
        ..BOOT
    };
    let mut brain = boot_with(|_| {}, options);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let said = bubbles(&seen);
    assert_eq!(said[0].kind.name(), "hello");
    assert_eq!(
        json!(said[0].lines[0]),
        entry("en", "/phrases/polite/hello/0")
    );
    let prefs = &created(&seen).expect("the view was built").prefs;
    assert_eq!(chosen(prefs), ["en", "en", "fr"]);
    brain.stop(brain.host().time());
}

#[test]
fn the_host_can_give_the_starting_language_pacha_language_a_saved_choice_wins() {
    let japanese = Boot {
        start_language: Some("ja"),
        ..BOOT
    };
    let mut brain = boot_with(|_| {}, japanese);
    let seen = outputs(&mut brain);
    assert_eq!(created(&seen).expect("a view").prefs.language_shown, "ja");
    brain.stop(brain.host().time());
    let saved = |world: &mut Memory| world.put(&PATHS.prefs, r#"{"language":"en"}"#);
    let mut brain = boot_with(saved, japanese);
    let seen = outputs(&mut brain);
    assert_eq!(created(&seen).expect("a view").prefs.language_shown, "en");
    brain.stop(brain.host().time());
    let klingon = Boot {
        start_language: Some("klingon"),
        ..BOOT
    };
    let mut brain = boot_with(|_| {}, klingon);
    let seen = outputs(&mut brain);
    assert_eq!(
        created(&seen).expect("a view").prefs.language_shown,
        "en",
        "an unknown value: the default"
    );
    brain.stop(brain.host().time());
}

#[test]
fn auto_on_a_japanese_system_the_cat_says_hello_in_japanese() {
    let options = Boot {
        first_run: true,
        locale: "ja_JP.UTF-8",
        ..BOOT
    };
    let auto = |world: &mut Memory| world.put(&PATHS.prefs, r#"{"language":"auto"}"#);
    let mut brain = boot_with(auto, options);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let said = bubbles(&seen);
    assert_eq!(said[0].kind.name(), "hello");
    assert_eq!(
        json!(said[0].lines[0]),
        entry("ja", "/phrases/polite/hello/0")
    );
    let prefs = &created(&seen).expect("the view was built").prefs;
    assert_eq!(chosen(prefs), ["auto", "ja", "ja"]);
    brain.stop(brain.host().time());
}

#[test]
fn chosen_in_the_settings_it_applies_to_the_next_bubbles_and_is_saved() {
    let mut brain = boot(|_| {});
    language(&mut brain, "en");
    drop_event(&mut brain, &permission());
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let bubble = *bubbles(&seen).last().expect("a bubble");
    assert_eq!(bubble.kind.name(), "permission");
    let texts = entry("en", "/phrases/polite/permission.0");
    let texts = texts.as_array().expect("English permission texts");
    assert!(
        texts
            .iter()
            .filter_map(Value::as_str)
            .any(|text| bubble.lines[0] == text.replacen("{name}", "shop", 1)),
        "{}",
        bubble.lines[0]
    );
    assert_eq!(
        bubble.lines[1], "“Bash: npm test”",
        "English quotes and colon"
    );
    let saved = brain.host().json(&PATHS.prefs).expect("prefs.json");
    assert_eq!(saved["language"], json!("en"));
    assert_eq!(chosen(last_prefs(&seen)), ["en", "en", "fr"]);
    brain.stop(brain.host().time());
}

#[test]
fn the_session_state_is_sent_again_at_once_in_the_new_language_the_bubble_on_screen_stays_as_it_is()
{
    let mut brain = boot(|_| {});
    drop_event(&mut brain, &permission());
    advance(&mut brain, 1000);
    let mut seen = outputs(&mut brain);
    let shown = bubbles(&seen).len();
    let removed = hidden(&seen);
    language(&mut brain, "ja");
    advance(&mut brain, 50);
    seen.extend(outputs(&mut brain));
    assert_eq!(bubbles(&seen).len(), shown, "no new bubble");
    assert_eq!(
        hidden(&seen),
        removed,
        "the bubble on screen is not removed"
    );
    let line = session_of(&seen, A).expect("the session line");
    assert_eq!(json!(line.label), entry("ja", "/phrases/labels/permission"));
    brain.stop(brain.host().time());
}

#[test]
fn an_unknown_value_is_refused() {
    let mut brain = boot(|_| {});
    language(&mut brain, "klingon");
    let seen = outputs(&mut brain);
    let saved = brain.host().json(&PATHS.prefs);
    assert_eq!(saved.and_then(|prefs| prefs.get("language").cloned()), None);
    assert_eq!(last_prefs(&seen).language_shown, "fr");
    brain.stop(brain.host().time());
}

#[test]
fn a_partial_personal_file_overrides_the_rest_comes_from_the_shipped_file() {
    let mut brain = boot(|world| {
        personal(
            world,
            &json!({"phrases": {"polite": {"test": ["Meow, test."]}}}),
        );
    });
    drop_event(&mut brain, r#"{"pacha":"test"}"#);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    assert_eq!(
        bubbles(&seen).last().expect("a bubble").lines[0],
        "Meow, test."
    );
    assert_eq!(last_board(&seen).expect("a view").view.sessions.len(), 0);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn an_unreadable_personal_file_is_ignored_the_cat_starts_in_french() {
    let mut brain = boot(|world| {
        world.put(&format!("{}/language-fr.json", PATHS.config), "{ not json");
    });
    drop_event(&mut brain, r#"{"pacha":"test"}"#);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    let bubble = *bubbles(&seen).last().expect("a bubble");
    assert_eq!(
        json!(bubble.lines[0]),
        entry("fr", "/phrases/polite/test/0")
    );
    brain.stop(brain.host().time());
}

#[test]
fn the_panel_status_line_speaks_the_language_of_the_cat() {
    let mut brain = boot(|_| {});
    let seen = outputs(&mut brain);
    assert_eq!(
        status_line(&seen),
        Some("aucun événement reçu · aucune erreur")
    );
    language(&mut brain, "en");
    advance(&mut brain, 50);
    let seen = outputs(&mut brain);
    assert_eq!(status_line(&seen), Some("no event received · no errors"));
    language(&mut brain, "ja");
    advance(&mut brain, 50);
    let seen = outputs(&mut brain);
    assert_eq!(status_line(&seen), Some("イベント未受信 · エラーなし"));
    brain.stop(brain.host().time());
}

#[test]
fn a_malformed_personal_format_is_ignored_the_cat_does_not_crash() {
    let mut brain = boot(|world| {
        personal(
            world,
            &json!({"format": {"quote": null, "list": 3, "detail": ["x"], "now": "right away"}}),
        );
    });
    drop_event(&mut brain, &permission());
    advance(&mut brain, 1000);
    advance(&mut brain, 5000);
    let seen = outputs(&mut brain);
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    let bubble = *bubbles(&seen).last().expect("a bubble");
    assert_eq!(bubble.lines[1], "« Bash : npm test »");
    let line = session_of(&seen, A).expect("the session line");
    assert_eq!(line.since_text, "right away", "a text value is taken");
    brain.stop(brain.host().time());
}

#[test]
fn the_personal_file_is_reloaded_live() {
    let mut brain = boot(|_| {});
    brain.host_mut().drop_file(
        &PATHS.config,
        "language-fr.json",
        r#"{"phrases":{"polite":{"test":["Reloaded live."]}}}"#,
    );
    deliver(&mut brain);
    advance(&mut brain, 1000);
    drop_event(&mut brain, r#"{"pacha":"test"}"#);
    advance(&mut brain, 1000);
    let seen = outputs(&mut brain);
    assert_eq!(
        bubbles(&seen).last().expect("a bubble").lines[0],
        "Reloaded live."
    );
    brain.stop(brain.host().time());
}

#[test]
fn each_language_has_a_file_with_its_name_written_in_that_language() {
    let names: Vec<Value> = languages::ALL
        .into_iter()
        .map(|language| entry(language.code, "/language"))
        .collect();
    assert_eq!(
        names,
        [json!("Français"), json!("English"), json!("日本語")]
    );
}

#[test]
fn french_has_the_three_parts_phrases_format_ui() {
    let french = file("fr");
    for part in ["phrases", "format", "ui"] {
        assert!(
            matches!(french.get(part), Some(Value::Object(_) | Value::Array(_))),
            "{part}"
        );
    }
    for tone in ["labels", "reasons", "polite", "sober", "buttons"] {
        assert!(
            french["phrases"].get(tone).is_some_and(truthy),
            "phrases.{tone}"
        );
    }
    assert_eq!(french["phrases"]["buttons"]["hookup"], json!("Brancher"));
}

#[test]
fn en_same_keys_and_same_variables_as_french() {
    same_keys_and_variables_as_french("en");
}

#[test]
fn ja_same_keys_and_same_variables_as_french() {
    same_keys_and_variables_as_french("ja");
}

#[test]
fn quotes_are_a_pair_of_texts() {
    for code in languages::ALL.map(|language| language.code) {
        let quote = entry(code, "/format/quote");
        assert!(
            quote
                .as_array()
                .is_some_and(|parts| parts.len() == 2 && parts.iter().all(Value::is_string)),
            "{code}"
        );
    }
}

#[test]
fn only_auto_or_a_listed_code_can_be_chosen() {
    assert!(languages::is_choice("auto"));
    assert!(languages::is_choice("ja"));
    assert!(!languages::is_choice("klingon"));
    assert!(!languages::is_choice(""));
}
