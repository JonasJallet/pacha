use pacha_puppet::builtin;
use pacha_puppet::coat::Coats;
use serde_json::json;

use crate::stage::prefs::Prefs;

#[test]
fn the_discreet_preference_is_read() {
    let coats = Coats::parse(builtin::COATS).unwrap();
    assert!(Prefs::from(&json!({"discreet": true}), &coats).discreet);
    assert!(!Prefs::from(&json!({}), &coats).discreet);
    assert!(Prefs::from(&json!({"outdated": true}), &coats).outdated);
}

#[test]
fn closing_in_the_prefs() {
    let coats = pacha_puppet::coat::Coats::parse(pacha_puppet::builtin::COATS).unwrap();
    assert_eq!(
        Prefs::from(&serde_json::json!({"closeMs": null}), &coats).close_ms,
        None
    );
    assert_eq!(
        Prefs::from(&serde_json::json!({"closeMs": 60000}), &coats).close_ms,
        Some(60_000)
    );
    assert_eq!(
        Prefs::from(&serde_json::json!({}), &coats).close_ms,
        Some(10_000)
    );
}

#[test]
fn damaged_prefs_give_the_defaults() {
    let coats = Coats::parse(builtin::COATS).unwrap();
    let prefs = Prefs::from(
        &json!({"coat": "zebra", "pattern": null, "volume": 300}),
        &coats,
    );
    assert_eq!(
        (
            prefs.coat.as_str(),
            prefs.pattern.as_str(),
            prefs.sound,
            prefs.volume
        ),
        ("taupe", "spots", true, 50)
    );
    let prefs = Prefs::from(
        &json!({"coat": "ginger", "pattern": "tabby", "sound": false, "volume": 30}),
        &coats,
    );
    assert_eq!(
        (
            prefs.coat.as_str(),
            prefs.pattern.as_str(),
            prefs.sound,
            prefs.volume
        ),
        ("ginger", "tabby", false, 30)
    );
    let prefs = Prefs::from(&serde_json::Value::Null, &coats);
    assert_eq!(
        (
            prefs.coat.as_str(),
            prefs.pattern.as_str(),
            prefs.sound,
            prefs.volume
        ),
        ("taupe", "spots", true, 50)
    );
}

#[test]
fn the_language_is_read_from_the_prefs() {
    let coats = Coats::parse(builtin::COATS).unwrap();
    let prefs = Prefs::from(
        &json!({"language": "en", "languageShown": "en", "languageSystem": "ja"}),
        &coats,
    );
    assert_eq!(
        (
            prefs.language.as_str(),
            prefs.language_shown.as_str(),
            prefs.language_system.as_str()
        ),
        ("en", "en", "ja")
    );
    let prefs = Prefs::from(&json!({"language": "klingon", "languageShown": 3}), &coats);
    assert_eq!(
        (
            prefs.language.as_str(),
            prefs.language_shown.as_str(),
            prefs.language_system.as_str()
        ),
        ("en", "en", "en")
    );
}

#[test]
fn the_hookup_is_read_from_the_prefs() {
    let coats = Coats::parse(builtin::COATS).unwrap();
    assert_eq!(
        Prefs::from(&json!({"hooked": false}), &coats).hooked,
        Some(false)
    );
    assert_eq!(
        Prefs::from(&json!({"hooked": true}), &coats).hooked,
        Some(true)
    );
    assert_eq!(Prefs::from(&json!({"hooked": null}), &coats).hooked, None);
    assert_eq!(Prefs::from(&json!({}), &coats).hooked, None);
}
