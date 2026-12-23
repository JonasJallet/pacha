use std::process::Command;

use pacha_core::reader::{ProcStat, ProcState};

pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub fn process_info(pid: u64) -> Option<ProcStat> {
    #[cfg(target_os = "linux")]
    return process_info_by_proc(pid);
    #[cfg(all(unix, not(target_os = "linux")))]
    return process_info_by_ps(pid);
    #[cfg(windows)]
    return crate::platform::process_info(pid);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

pub(crate) fn gone() -> ProcStat {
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
