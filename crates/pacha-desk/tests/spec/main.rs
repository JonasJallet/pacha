#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failed step fails the test"
)]
mod answer;
mod cat;
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
mod common;
mod desk;
#[cfg(unix)]
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
mod folders;
mod home;
mod hook_entries;
mod hookup;
mod host;
mod install;
#[cfg(target_os = "linux")]
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
mod messages;
#[cfg(unix)]
mod process;
mod program;
mod request;
mod scheme;
mod sound;
#[cfg(all(unix, not(target_os = "macos")))]
mod startup;
mod uninstall;
