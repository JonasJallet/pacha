use std::time::{SystemTime, UNIX_EPOCH};

use pacha_core::time::Millis;

pub fn now() -> Millis {
    epoch_millis(SystemTime::now())
}

pub(crate) fn epoch_millis(time: SystemTime) -> Millis {
    time.duration_since(UNIX_EPOCH)
        .map_or(Millis(0), |elapsed| {
            Millis(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        })
}

#[cfg(unix)]
#[expect(
    unsafe_code,
    reason = "the local time zone is asked through the C library"
)]
pub fn utc_offset(at: Millis) -> i32 {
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

#[cfg(windows)]
const TIME_ZONE_ID_DAYLIGHT: u32 = 2;

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the time zone is asked through the Win32 C interface"
)]
pub fn utc_offset(_at: Millis) -> i32 {
    use windows_sys::Win32::System::Time::{
        GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
    };
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SAFETY: the call only writes into `zone`, a live local of the type it expects.
    let current = unsafe { GetTimeZoneInformation(&raw mut zone) };
    match current {
        TIME_ZONE_ID_INVALID => 0,
        TIME_ZONE_ID_DAYLIGHT => zone.Bias.saturating_add(zone.DaylightBias).saturating_neg(),
        _ => zone.Bias.saturating_neg(),
    }
}

#[cfg(not(any(unix, windows)))]
pub fn utc_offset(_at: Millis) -> i32 {
    0
}
