mod cat;
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
mod common;
mod desk;
mod home;
mod hook_entries;
mod hookup;
mod host;
mod install;
mod program;
mod request;
#[cfg(all(unix, not(target_os = "macos")))]
mod startup;
mod uninstall;
