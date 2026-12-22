mod cat;
#[expect(clippy::unwrap_used, reason = "a failed step fails the test")]
mod common;
mod desk;
mod host;
mod installation;
mod request;
#[cfg(all(unix, not(target_os = "macos")))]
mod startup;
