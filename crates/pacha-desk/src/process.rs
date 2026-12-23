#[cfg(target_os = "linux")]
use std::path::Path;
use std::process::Command;
#[cfg(unix)]
use std::process::Output;

use pacha_core::reader::{ProcStat, ProcState};

#[cfg(unix)]
const NOBODY: i32 = 1;
#[cfg(target_os = "macos")]
const LAST_PID: u64 = 99_999;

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
    return process_info_in(Path::new("/proc"), pid);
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
    #[cfg(target_os = "macos")]
    if pid > LAST_PID {
        return Some(gone());
    }
    let output = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    parse_ps(&output)
}

#[cfg(unix)]
pub fn parse_ps(output: &Output) -> Option<ProcStat> {
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.split_whitespace();
    let Some(state) = fields.next() else {
        let absent = output.status.code() == Some(NOBODY) && output.stderr.is_empty();
        return absent.then(gone);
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
pub fn process_info_in(proc: &Path, pid: u64) -> Option<ProcStat> {
    let stat = match std::fs::read_to_string(proc.join(pid.to_string()).join("stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return proc.join("self/stat").exists().then(gone);
        }
        Err(error) if error.raw_os_error() == Some(libc::ESRCH) => return Some(gone()),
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
