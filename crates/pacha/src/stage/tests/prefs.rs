use pacha_core::conductor::ViewPrefs;
use pacha_puppet::builtin;
use pacha_puppet::coat::Coats;

use crate::stage::prefs::Prefs;

pub(super) fn prefs() -> ViewPrefs {
    ViewPrefs {
        coat: None,
        theme: None,
        pattern: None,
        sound: true,
        volume: 50.0,
        close_ms: Some(10_000.0),
        language: "en".into(),
        hooked: None,
        outdated: false,
        discreet: false,
        language_shown: "en".into(),
        language_system: "en".into(),
    }
}

fn read(prefs: &ViewPrefs) -> Prefs {
    Prefs::from(prefs, &Coats::parse(builtin::COATS).unwrap())
}

fn look(read: &Prefs) -> (&str, &str, bool, u8) {
    (&read.coat, &read.pattern, read.sound, read.volume)
}

#[test]
fn the_discreet_preference_is_read() {
    let discreet = read(&ViewPrefs {
        discreet: true,
        ..prefs()
    });
    assert!(discreet.discreet && !discreet.outdated);
    assert!(!read(&prefs()).discreet);
    let outdated = read(&ViewPrefs {
        outdated: true,
        ..prefs()
    });
    assert!(outdated.outdated && !outdated.discreet);
}

#[test]
fn closing_in_the_prefs() {
    for (close_ms, wanted) in [
        (None, None),
        (Some(60_000.0), Some(60_000)),
        (Some(12_345.0), Some(10_000)),
        (Some(20_000.5), Some(10_000)),
        (Some(f64::NAN), Some(10_000)),
    ] {
        let read = read(&ViewPrefs {
            close_ms,
            ..prefs()
        });
        assert_eq!(read.close_ms, wanted, "{close_ms:?}");
    }
}

#[test]
fn damaged_prefs_give_the_defaults() {
    for (coat, pattern, volume) in [
        (Some("zebra"), None, 300.0),
        (Some("tiger-of-old"), Some("plaid"), 101.0),
        (None, None, -1.0),
        (None, None, 20.5),
        (None, None, f64::NAN),
    ] {
        let read = read(&ViewPrefs {
            coat: coat.map(String::from),
            pattern: pattern.map(String::from),
            volume,
            ..prefs()
        });
        assert_eq!(look(&read), ("taupe", "spots", true, 50), "{volume}");
    }
    for volume in [0, 100] {
        let read = read(&ViewPrefs {
            volume: f64::from(volume),
            ..prefs()
        });
        assert_eq!(read.volume, volume);
    }
    let kept = read(&ViewPrefs {
        coat: Some("tiger-of-old".into()),
        pattern: Some("plaid".into()),
        sound: false,
        volume: 20.0,
        ..prefs()
    });
    assert_eq!(look(&kept), ("taupe", "spots", false, 20));
    let chosen = read(&ViewPrefs {
        coat: Some("ginger".into()),
        pattern: Some("tabby".into()),
        sound: false,
        volume: 30.0,
        ..prefs()
    });
    assert_eq!(look(&chosen), ("ginger", "tabby", false, 30));
}

#[test]
fn the_language_is_read_from_the_prefs() {
    let languages = |chosen: &str, shown: &str, system: &str| {
        let read = read(&ViewPrefs {
            language: chosen.into(),
            language_shown: shown.into(),
            language_system: system.into(),
            ..prefs()
        });
        [read.language, read.language_shown, read.language_system]
    };
    assert_eq!(languages("fr", "en", "ja"), ["fr", "en", "ja"]);
    assert_eq!(languages("auto", "ja", "fr"), ["auto", "ja", "fr"]);
    assert_eq!(languages("klingon", "3", ""), ["en", "en", "en"]);
    assert_eq!(languages("", "auto", "auto"), ["en", "en", "en"]);
}

#[test]
fn the_hookup_is_read_from_the_prefs() {
    for hooked in [Some(false), Some(true), None] {
        let read = read(&ViewPrefs { hooked, ..prefs() });
        assert_eq!(read.hooked, hooked);
    }
}
