#![expect(
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "moved from pacha-lib unchanged, cleaned when the desk is split"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "moved from pacha-lib unchanged, cleaned when the desk is split"
)]

pub mod bridge;
pub mod desk;
pub mod files;
pub mod paths;
pub mod process;
pub mod request;
pub mod setup;
pub mod startup;
pub mod watch;
