use pacha_core::reader::{ProcStat, ProcState};

pub fn process_info(pid: u64) -> Option<ProcStat> {
    #[cfg(target_os = "linux")]
    return process_info_by_proc(pid);
    #[cfg(all(unix, not(target_os = "linux")))]
    return process_info_by_ps(pid);
    #[cfg(windows)]
    return process_info_by_handle(pid);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

fn gone() -> ProcStat {
    ProcStat {
        state: ProcState::Missing,
        start_time: String::new(),
        ppid: None,
    }
}

#[cfg(unix)]
fn parent(field: Option<&str>) -> Option<f64> {
    field
        .and_then(|parent| parent.parse::<u32>().ok())
        .map(f64::from)
}

#[cfg(unix)]
pub fn process_info_by_ps(pid: u64) -> Option<ProcStat> {
    let output = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.split_whitespace();
    let Some(state) = fields.next() else {
        return Some(gone());
    };
    let state = match state.chars().next() {
        Some('T' | 't') => ProcState::Stopped,
        Some('Z' | 'X' | 'x') => ProcState::Missing,
        _ => ProcState::Running,
    };
    Some(ProcStat {
        state,
        start_time: String::new(),
        ppid: parent(fields.next()),
    })
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the process is asked through the Win32 C interface"
)]
fn process_info_by_handle(pid: u64) -> Option<ProcStat> {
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

#[cfg(target_os = "linux")]
fn process_info_by_proc(pid: u64) -> Option<ProcStat> {
    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(gone()),
        Err(_) => return None,
    };
    parse_stat(&stat)
}

#[cfg(target_os = "linux")]
pub fn parse_stat(stat: &str) -> Option<ProcStat> {
    let end = stat.rfind(')')?;
    let fields: Vec<&str> = stat.get(end + 1..)?.split_whitespace().collect();
    let state = match *fields.first()? {
        "T" | "t" => ProcState::Stopped,
        "Z" | "X" | "x" => ProcState::Missing,
        _ => ProcState::Running,
    };
    Some(ProcStat {
        state,
        start_time: (*fields.get(19)?).to_owned(),
        ppid: parent(fields.get(1).copied()),
    })
}
