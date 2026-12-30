#![expect(clippy::expect_used, reason = "a failed step fails the test")]

use pacha_puppet::builtin;
use pacha_puppet::cat::Pattern;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};

fn coats() -> Coats {
    Coats::parse(builtin::COATS).expect("the shipped coats parse")
}

#[test]
fn every_coat_wears_every_pattern() {
    let coats = coats();
    for coat in coats.names() {
        for pattern in Pattern::ALL {
            assert!(coats.outfit(coat, pattern).is_some(), "{coat} {pattern:?}");
        }
    }
}

#[test]
fn an_unknown_coat_is_refused() {
    let coats = coats();
    assert!(coats.outfit("zebra", Pattern::Spots).is_none());
    assert_eq!(coats.label("zebra"), None);
    assert_eq!(coats.swatch("zebra"), None);
}

#[test]
fn six_coats_six_patterns() {
    let coats = coats();
    assert_eq!(
        coats.names(),
        [
            "taupe",
            "black",
            "blue-grey",
            "ginger",
            "cream",
            "chocolate"
        ]
    );
    assert_eq!(
        Pattern::ALL.map(Pattern::id),
        ["spots", "plain", "tabby", "siamese", "tuxedo", "calico"]
    );
    assert_eq!(
        Pattern::ALL.map(|pattern| Pattern::named(pattern.id())),
        Pattern::ALL.map(Some)
    );
    assert_eq!(Pattern::named("zebra"), None);
    assert_eq!(coats.label("blue-grey"), Some("Blue grey"));
    assert_eq!(coats.label("cream"), Some("Cream"));
    assert_eq!(
        coats.swatch("taupe"),
        Some(([0x6c, 0x5a, 0x58], [0xfd, 0xf6, 0xf2]))
    );
    assert_eq!((DEFAULT_COAT, DEFAULT_PATTERN), ("taupe", "spots"));
}
