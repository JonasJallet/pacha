#![expect(
    clippy::indexing_slicing,
    reason = "moved from pacha-puppet unchanged, reshaped with the workspace layout"
)]

mod install;
mod program;
mod wiring;

pub use install::{hookup, install, uninstall, write_back};
pub use program::{packaged, place_program, remove_program};
pub use wiring::{EVENTS, Setup, Wiring, is_ours, wiring};
