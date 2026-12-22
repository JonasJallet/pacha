use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;

use crate::process::gone;

const TIME_ZONE_ID_DAYLIGHT: u32 = 2;

pub(crate) fn utc_offset(_at: Millis) -> i32 {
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

pub(crate) fn process_info_by_handle(pid: u64) -> Option<ProcStat> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Ok(pid) = u32::try_from(pid) else {
        return Some(gone());
    };
    // SAFETY: the handle is checked for null before use and closed exactly once,
    // and code is a live local the call writes into.
    let code = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return (GetLastError() == ERROR_INVALID_PARAMETER).then(gone);
        }
        let mut code = 0u32;
        let known = GetExitCodeProcess(handle, &raw mut code) != 0;
        CloseHandle(handle);
        known.then_some(code)
    }?;
    if u32::try_from(STILL_ACTIVE).is_ok_and(|active| code == active) {
        Some(ProcStat {
            state: ProcState::Running,
            start_time: String::new(),
            ppid: None,
        })
    } else {
        Some(gone())
    }
}
