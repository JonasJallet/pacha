pub mod cat;
pub mod clock;
pub mod desk;
pub mod files;
mod json;
pub mod paths;
mod platform;
pub mod process;
pub mod request;
pub mod setup;
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "moved as it was, reshaped next"
)]
pub mod sound;
pub mod startup;
pub mod watch;
