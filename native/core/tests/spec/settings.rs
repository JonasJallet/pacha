use pacha_core::js;
use pacha_core::settings::{merge_phrases, merge_settings};
use serde_json::{Map, Value, json};

#[expect(
    clippy::unwrap_used,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
fn defaults() -> Map<String, Value> {
    let parsed = js::parse(include_str!("../../../../data/settings.json")).unwrap();
    parsed.as_object().unwrap().clone()
}

#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a shipped data file that does not read is a mistake in the test"
)]
fn phrases() -> Map<String, Value> {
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
