pub mod anim;
pub mod brain;
pub mod cat;
pub mod coat;
pub mod desk;
pub mod flags;
pub mod paint;
pub mod passage;
pub mod setup;
pub mod skin;
pub mod sound;
pub mod texts;
pub mod startup;

pub use resvg::tiny_skia;

pub mod builtin {
    pub const RIG: &str = include_str!("../../../skins/poli/rig.json");
    pub const MOVES: &str = include_str!("../../../skins/poli/moves.json");
    pub const ART: &str = include_str!("../../../skins/poli/chat.svg");
    pub const COATS: &str = include_str!("../../../skins/poli/pelages.json");
    pub const LANGUAGES: [(&str, &str); 3] = [
        ("fr", include_str!("../../../data/langues/fr.json")),
        ("en", include_str!("../../../data/langues/en.json")),
        ("ja", include_str!("../../../data/langues/ja.json")),
    ];
    pub const PATTERNS: [(&str, &str, &str); 6] = [
        ("taches", "Taches", include_str!("../../../skins/poli/motifs/taches.svg")),
        ("uni", "Uni", include_str!("../../../skins/poli/motifs/uni.svg")),
        ("tigre", "Tigré", include_str!("../../../skins/poli/motifs/tigre.svg")),
        ("siamois", "Siamois", include_str!("../../../skins/poli/motifs/siamois.svg")),
        ("smoking", "Smoking", include_str!("../../../skins/poli/motifs/smoking.svg")),
        ("tricolore", "Tricolore", include_str!("../../../skins/poli/motifs/tricolore.svg")),
    ];

    pub const SOUNDS: [(&str, &[u8]); 6] = [
        ("miaou", include_bytes!("../../../data/sons/miaou.wav")),
        ("miaouLong", include_bytes!("../../../data/sons/miaouLong.wav")),
        ("miaouDouble", include_bytes!("../../../data/sons/miaouDouble.wav")),
        ("miaouTriste", include_bytes!("../../../data/sons/miaouTriste.wav")),
        ("mrrp", include_bytes!("../../../data/sons/mrrp.wav")),
        ("ronron", include_bytes!("../../../data/sons/ronron.wav")),
    ];

    pub fn pattern(id: &str) -> Option<&'static str> {
        PATTERNS.iter().find(|(known, _, _)| *known == id).map(|(_, _, template)| *template)
    }
}
