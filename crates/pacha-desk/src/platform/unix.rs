use pacha_core::time::Millis;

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
