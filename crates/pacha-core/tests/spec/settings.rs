use pacha_core::js;
use pacha_core::settings::{Phrases, Settings, merge_phrases, merge_settings};
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};

#[expect(
    clippy::unwrap_used,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
pub(crate) fn defaults() -> Map<String, Value> {
    let parsed = js::parse(include_str!("../../../../data/settings.json")).unwrap();
    parsed.as_object().unwrap().clone()
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
pub(crate) fn phrases() -> Map<String, Value> {
    let parsed = js::parse(include_str!("../../../../data/languages/fr.json")).unwrap();
    parsed["phrases"].as_object().unwrap().clone()
}

#[test]
fn user_settings_override_the_shipped_ones() {
    let settings = defaults();
    assert_eq!(
        merge_settings(&settings, &json!({"size": 144}))["size"],
        json!(144)
    );
    assert_eq!(
        merge_settings(&settings, &json!({"size": 144}))["tone"],
        settings["tone"]
    );
}

#[test]
fn an_unknown_setting_or_one_of_the_wrong_type_is_ignored() {
    let settings = defaults();
    let merged = merge_settings(
        &settings,
        &json!({"size": "big", "unknown": 1, "tone": 12, "bubbleMs": -5}),
    );
    assert_eq!(merged["size"], settings["size"]);
    assert_eq!(merged["tone"], settings["tone"]);
    assert_eq!(merged["bubbleMs"], settings["bubbleMs"]);
    assert!(!merged.contains_key("unknown"));
}

#[test]
fn settings_that_are_not_an_object_are_ignored() {
    let settings = defaults();
    assert_eq!(merge_settings(&settings, &Value::Null), settings);
    assert_eq!(merge_settings(&settings, &json!([1, 2])), settings);
}

#[test]
fn malformed_reminder_delays_keep_the_shipped_ones() {
    let settings = defaults();
    let merged = merge_settings(
        &settings,
        &json!({"remind": {"permission": "soon", "question": [60000, "x"], "failed": [1000]}}),
    );
    assert_eq!(
        merged["remind"]["permission"],
        settings["remind"]["permission"]
    );
    assert_eq!(merged["remind"]["question"], settings["remind"]["question"]);
    assert_eq!(merged["remind"]["failed"], json!([1000]));
}

#[test]
fn malformed_thresholds_keep_the_shipped_ones() {
    let settings = defaults();
    let merged = merge_settings(
        &settings,
        &json!({"contextSteps": [70, "x"], "quotaSteps": {"fiveHour": [50, 200], "sevenDay": [80]}}),
    );
    assert_eq!(merged["contextSteps"], settings["contextSteps"]);
    assert_eq!(
        merged["quotaSteps"]["fiveHour"],
        settings["quotaSteps"]["fiveHour"]
    );
    assert_eq!(merged["quotaSteps"]["sevenDay"], json!([80]));
}

#[test]
fn an_out_of_range_size_is_brought_back_within_bounds() {
    let settings = defaults();
    assert_eq!(
        merge_settings(&settings, &json!({"size": 5000}))["size"],
        json!(512)
    );
    assert_eq!(
        merge_settings(&settings, &json!({"size": 2}))["size"],
        json!(48)
    );
}

#[test]
fn user_phrases_override_the_shipped_ones_situation_by_situation() {
    let base = phrases();
    let merged = merge_phrases(&base, &json!({"polite": {"test": ["Hi there."]}}));
    assert_eq!(merged["polite"]["test"], json!(["Hi there."]));
    assert_eq!(merged["polite"]["hello"], base["polite"]["hello"]);
}

#[test]
fn a_phrase_given_as_plain_text_becomes_a_list_of_one_phrase() {
    let merged = merge_phrases(&phrases(), &json!({"polite": {"test": "Hi there."}}));
    assert_eq!(merged["polite"]["test"], json!(["Hi there."]));
}

#[test]
fn an_empty_or_malformed_phrase_keeps_the_shipped_one() {
    let base = phrases();
    let merged = merge_phrases(
        &base,
        &json!({"polite": {"test": [], "hello": "", "pet": [1, 2], "cleared": ["Well done.", ""]}}),
    );
    assert_eq!(merged["polite"]["test"], base["polite"]["test"]);
    assert_eq!(merged["polite"]["hello"], base["polite"]["hello"]);
    assert_eq!(merged["polite"]["pet"], base["polite"]["pet"]);
    assert_eq!(merged["polite"]["cleared"], json!(["Well done."]));
}

#[test]
fn labels_and_stop_reasons_can_be_customized_too() {
    let base = phrases();
    assert_eq!(
        merge_phrases(&base, &json!({"labels": {"busy": "grinding"}}))["labels"]["busy"],
        json!("grinding")
    );
    assert_eq!(
        merge_phrases(&base, &json!({"labels": {"busy": ["x"]}}))["labels"]["busy"],
        base["labels"]["busy"]
    );
}

#[test]
fn the_yarn_game_wakes_for_a_bounded_time() {
    let settings = defaults();
    assert_eq!(settings["yarnAwakeMs"], json!(180_000));
    assert_eq!(
        merge_settings(&settings, &json!({"yarnAwakeMs": 500}))["yarnAwakeMs"],
        json!(1000)
    );
    assert_eq!(
        merge_settings(&settings, &json!({"yarnAwakeMs": "long"}))["yarnAwakeMs"],
        json!(180_000)
    );
    assert_eq!(
        merge_settings(&settings, &json!({"yarnAwakeMs": 20000}))["yarnAwakeMs"],
        json!(20_000)
    );
}

#[test]
fn a_merged_whole_number_stays_an_integer() {
    let merged = merge_settings(&defaults(), &json!({"size": 144.0, "dozeMs": 2.5}));
    assert_eq!(merged["size"], json!(144));
    assert!(merged["size"].is_u64());
    assert_eq!(merged["dozeMs"], json!(2.5));
}

#[test]
fn a_phrase_key_named_proto_is_never_an_own_key() {
    let merged = merge_phrases(
        &phrases(),
        &json!({"zz": {"__proto__": "x", "kept": "y"}, "labels": {"__proto__": "x"}}),
    );
    assert_eq!(merged["zz"], json!({"kept": ["y"]}));
    assert!(
        !merged["labels"]
            .as_object()
            .unwrap()
            .contains_key("__proto__")
    );
}

#[test]
fn a_phrase_group_named_proto_is_never_an_own_key() {
    let base = phrases();
    let merged = merge_phrases(&base, &json!({"__proto__": {"kept": "y"}}));
    assert_eq!(merged, base);
}

#[test]
fn the_shipped_settings_read_as_engine_settings() {
    let settings = Settings::read(&defaults()).unwrap();
    assert_eq!(settings.tone, "polite");
    assert_eq!(settings.settle_ms, Millis(700));
    assert_eq!(settings.bubble_ms_per_char, Millis(45));
    assert_eq!(settings.forgotten_ms, Millis(21_600_000));
    assert_eq!(settings.remind.permission, Vec::<Millis>::new());
    assert_eq!(settings.quota_steps.five_hour, vec![50.0, 75.0, 90.0]);
    assert_eq!(settings.context_steps, vec![70.0, 85.0, 95.0]);
}

#[test]
fn settings_missing_a_duration_do_not_read() {
    let mut map = defaults();
    map.remove("settleMs");
    assert_eq!(Settings::read(&map), None);
    let mut map = defaults();
    map.insert("gapMs".to_owned(), json!("1200"));
    assert_eq!(Settings::read(&map), None);
}

#[test]
fn settings_read_decimals_and_missing_lists() {
    let mut map = defaults();
    map.insert("settleMs".to_owned(), json!(700.0));
    map.insert("remind".to_owned(), json!({"permission": [120_000.0]}));
    map.remove("contextSteps");
    let settings = Settings::read(&map).unwrap();
    assert_eq!(settings.settle_ms, Millis(700));
    assert_eq!(settings.remind.permission, vec![Millis(120_000)]);
    assert_eq!(settings.remind.question, Vec::<Millis>::new());
    assert_eq!(settings.context_steps, Vec::<f64>::new());
}

#[test]
fn phrases_keep_their_texts_as_lists_without_empty_ones() {
    let read = Phrases::read(
        json!({
            "polite": {"one": "Hello", "many": ["A", "", 3, "B"], "none": [""], "blank": ""},
            "labels": {"busy": "works", "empty": "", "odd": 3},
            "reasons": {"unknown": "?"},
            "buttons": {"later": ""},
            "broken": "text"
        })
        .as_object()
        .unwrap(),
    );
    assert_eq!(read.texts("polite", "one"), Some(&["Hello".to_owned()][..]));
    assert_eq!(
        read.texts("polite", "many"),
        Some(&["A".to_owned(), "B".to_owned()][..])
    );
    assert_eq!(read.texts("polite", "none"), None);
    assert_eq!(read.texts("polite", "blank"), None);
    assert_eq!(read.texts("broken", "x"), None);
    assert_eq!(read.label("busy"), Some("works"));
    assert_eq!(read.label("empty"), Some(""));
    assert_eq!(read.label("odd"), None);
    assert_eq!(read.reason("unknown"), Some("?"));
    assert_eq!(read.button("later"), Some(""));
}

#[test]
fn a_plain_group_also_serves_as_a_tone() {
    let read = Phrases::read(json!({"labels": {"test": "Works."}}).as_object().unwrap());
    assert_eq!(
        read.texts("labels", "test"),
        Some(&["Works.".to_owned()][..])
    );
}

#[test]
fn the_shipped_french_phrases_read() {
    let read = Phrases::read(&phrases());
    assert_eq!(read.label("busy"), Some("travaille"));
    assert!(read.texts("polite", "test").is_some());
    assert_eq!(
        read.texts("sober", "test"),
        Some(&["Essai réussi.".to_owned()][..])
    );
}
