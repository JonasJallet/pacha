#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "AppKit is reached only from here")]
mod macos;
#[cfg(unix)]
#[expect(unsafe_code, reason = "the C library is reached only from here")]
mod unix;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the Win32 C interface is reached only from here"
)]
mod windows;
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) mod x11;

#[cfg(target_os = "macos")]
pub(crate) use macos::{screen_edges, settle};
#[cfg(unix)]
pub(crate) use unix::{leave_session, map_file};
#[cfg(windows)]
pub(crate) use windows::{Speaker, attach_console, settle, work_area};

#[cfg(not(windows))]
pub(crate) fn attach_console() {}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn settle(_window: &winit::window::Window) {}
