#![forbid(unsafe_code)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry in f32"
)]

pub mod cat;
pub mod coat;
pub mod error;
pub mod flags;
pub mod paint;

pub use error::PuppetError;
pub use resvg::tiny_skia;

pub mod builtin {
    pub const YARN: &str = include_str!("../../../skins/polite/yarn.svg");
    pub const ICONS: &str = include_str!("../../../skins/polite/icons.svg");
    pub const COATS: &str = include_str!("../../../skins/polite/coats.json");
}
