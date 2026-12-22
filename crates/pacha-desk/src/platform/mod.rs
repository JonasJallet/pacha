#[cfg(unix)]
#[expect(unsafe_code, reason = "the C library is reached only from here")]
mod unix;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the Win32 C interface is reached only from here"
)]
mod windows;

#[cfg(unix)]
pub(crate) use unix::{user, utc_offset};
#[cfg(windows)]
pub(crate) use windows::{process_info_by_handle as process_info, utc_offset};

#[cfg(not(any(unix, windows)))]
pub(crate) fn utc_offset(_at: pacha_core::time::Millis) -> i32 {
    0
}
