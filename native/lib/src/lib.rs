#![expect(
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "written before the workspace lints, removed when the crate is reshaped"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "pixel geometry in f32"
)]

pub mod anim;
pub mod brain;
pub mod cat;
pub mod coat;
pub mod desk;
pub mod flags;
pub mod paint;
pub mod request;
pub mod setup;
pub mod skin;
pub mod sound;
pub mod startup;
pub mod texts;

pub use resvg::tiny_skia;

pub mod builtin {
    pub const RIG: &str = include_str!("../../../skins/polite/rig.json");
    pub const MOVES: &str = include_str!("../../../skins/polite/moves.json");
    pub const ART: &str = include_str!("../../../skins/polite/cat.svg");
    pub const YARN: &str = include_str!("../../../skins/polite/yarn.svg");
    pub const ICONS: &str = include_str!("../../../skins/polite/icons.svg");
    pub const COATS: &str = include_str!("../../../skins/polite/coats.json");
    pub const LANGUAGES: [(&str, &str); 3] = [
        ("fr", include_str!("../../../data/languages/fr.json")),
        ("en", include_str!("../../../data/languages/en.json")),
        ("ja", include_str!("../../../data/languages/ja.json")),
    ];
    pub const PATTERNS: [(&str, &str, &str); 6] = [
        (
            "spots",
            "Spots",
            include_str!("../../../skins/polite/patterns/spots.svg"),
        ),
        (
            "plain",
            "Plain",
            include_str!("../../../skins/polite/patterns/plain.svg"),
        ),
        (
            "tabby",
            "Tabby",
            include_str!("../../../skins/polite/patterns/tabby.svg"),
        ),
        (
            "siamese",
            "Siamese",
            include_str!("../../../skins/polite/patterns/siamese.svg"),
        ),
        (
            "tuxedo",
            "Tuxedo",
            include_str!("../../../skins/polite/patterns/tuxedo.svg"),
        ),
        (
            "calico",
            "Calico",
            include_str!("../../../skins/polite/patterns/calico.svg"),
        ),
    ];

    pub const SOUNDS: [(&str, &[u8]); 6] = [
        ("meow", include_bytes!("../../../data/sounds/meow.wav")),
        (
            "meowLong",
            include_bytes!("../../../data/sounds/meowLong.wav"),
        ),
        (
            "meowDouble",
            include_bytes!("../../../data/sounds/meowDouble.wav"),
        ),
        (
            "meowSad",
            include_bytes!("../../../data/sounds/meowSad.wav"),
        ),
        ("mrrp", include_bytes!("../../../data/sounds/mrrp.wav")),
        ("purr", include_bytes!("../../../data/sounds/purr.wav")),
    ];

    pub fn pattern(id: &str) -> Option<&'static str> {
        PATTERNS
            .iter()
            .find(|(known, _, _)| *known == id)
            .map(|(_, _, template)| *template)
    }
}
