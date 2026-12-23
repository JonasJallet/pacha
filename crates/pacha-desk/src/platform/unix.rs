use std::ffi::CString;
use std::fs::Metadata;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use pacha_core::time::Millis;

pub(crate) fn open_to_anyone(folder: &Metadata) -> bool {
    folder.mode() & 0o1002 == 0o002
}

fn used_up<T: Copy + Default + PartialEq>(all: T, left: T) -> bool {
    all != T::default() && left == T::default()
}

pub(crate) fn takes_a_folder(folder: &Path) -> bool {
    let Ok(folder) = CString::new(folder.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `folder` is a live string ended by a zero, only read by both calls. An all-zero
    // `statvfs` is a valid value (integers only), `disk` is a live local, and it is read only
    // when the call that fills it succeeded.
    unsafe {
        let mut disk: libc::statvfs = std::mem::zeroed();
        libc::access(folder.as_ptr(), libc::W_OK | libc::X_OK) == 0
            && (libc::statvfs(folder.as_ptr(), &raw mut disk) != 0
                || !(used_up(disk.f_blocks, disk.f_bavail) || used_up(disk.f_files, disk.f_favail)))
    }
}

pub(crate) fn user() -> u32 {
    // SAFETY: `geteuid` takes no argument, touches no memory and cannot fail.
    unsafe { libc::geteuid() }
}

pub(crate) fn utc_offset(at: Millis) -> i32 {
    let Some(seconds) = libc::time_t::try_from(at.0.div_euclid(1000)).ok() else {
        return 0;
    };
    // SAFETY: an all-zero `tm` is a valid value (integers and a null pointer),
    // `localtime_r` is the reentrant form that only reads `seconds` and writes
    // into `local`, two live locals, and `local` is read only when it succeeded.
    let east = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&raw const seconds, &raw mut local).is_null() {
            None
        } else {
            Some(local.tm_gmtoff)
        }
    };
    east.and_then(|offset| i32::try_from(offset / 60).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{takes_a_folder, used_up};

    #[test]
    fn a_disk_is_full_when_it_counts_and_has_nothing_left() {
        assert!(used_up(100, 0));
        assert!(!used_up(100, 1));
        assert!(!used_up(0, 0), "a disk that does not count");
        assert!(takes_a_folder(&std::env::temp_dir()));
    }
}
