use serde_json::{Value, json};

pub(crate) fn process_info(pid: u64) -> Value {
    #[cfg(target_os = "linux")]
    return process_info_by_proc(pid);
    #[cfg(all(unix, not(target_os = "linux")))]
    return process_info_by_ps(pid);
    #[cfg(windows)]
    return process_info_by_handle(pid);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        Value::Null
    }
}

fn gone() -> Value {
    json!({"state": "missing", "startTime": null, "ppid": null})
}

#[cfg(unix)]
pub fn process_info_by_ps(pid: u64) -> Value {
    let output = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(output) = output else {
        return Value::Null;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.split_whitespace();
    let Some(state) = fields.next() else {
        return gone();
    };
    let state = match state.chars().next() {
        Some('T' | 't') => "stopped",
        Some('Z' | 'X' | 'x') => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": null, "ppid": fields.next().and_then(|parent| parent.parse::<u64>().ok())})
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the process is asked through the Win32 C interface"
)]
fn process_info_by_handle(pid: u64) -> Value {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Ok(pid) = u32::try_from(pid) else {
        return gone();
    };
    // SAFETY: the handle is checked for null before use and closed exactly once,
    // and code is a live local the call writes into.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return if GetLastError() == ERROR_INVALID_PARAMETER {
                gone()
            } else {
                Value::Null
            };
        }
        let mut code = 0u32;
        let known = GetExitCodeProcess(handle, &raw mut code) != 0;
        CloseHandle(handle);
        if !known {
            return Value::Null;
        }
        if code == STILL_ACTIVE as u32 {
            json!({"state": "running", "startTime": null, "ppid": null})
        } else {
            gone()
        }
    }
}

#[cfg(target_os = "linux")]
fn process_info_by_proc(pid: u64) -> Value {
    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return gone(),
        Err(_) => return Value::Null,
    };
    let Some(end) = stat.rfind(')') else {
        return Value::Null;
    };
    let fields: Vec<&str> = stat[end + 1..].split_whitespace().collect();
    if fields.len() < 20 {
        return Value::Null;
    }
    let state = match fields[0] {
        "T" | "t" => "stopped",
        "Z" | "X" | "x" => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": fields[19], "ppid": fields[1].parse::<u64>().ok()})
}
