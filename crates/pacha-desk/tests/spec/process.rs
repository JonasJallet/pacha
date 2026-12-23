use std::os::unix::process::ExitStatusExt;
use std::process::{ExitStatus, Output};

use pacha_core::reader::ProcState;
use pacha_desk::process::parse_ps;

const EXITED: fn(i32) -> ExitStatus = |code| ExitStatus::from_raw(code << 8);

fn told(status: ExitStatus, stdout: &str, stderr: &str) -> Option<ProcState> {
    let output = Output {
        status,
        stdout: stdout.into(),
        stderr: stderr.into(),
    };
    parse_ps(&output).map(|info| info.state)
}

#[test]
fn ps_tells_a_process_that_is_gone_from_a_look_that_failed() {
    let refused = "ps: process id too large: 4000000\n";
    let broken = "Failure calling sysctl: Operation not permitted\n";
    for (name, status, stdout, stderr, state) in [
        ("absent", EXITED(1), "", "", Some(ProcState::Missing)),
        (
            "a blank line",
            EXITED(1),
            "\n",
            "",
            Some(ProcState::Missing),
        ),
        ("refused", EXITED(1), "", refused, None),
        ("broken, called a success", EXITED(0), "", broken, None),
        ("a silent success", EXITED(0), "", "", None),
        ("another code", EXITED(2), "", "", None),
        ("killed", ExitStatus::from_raw(9), "", "", None),
        ("alive", EXITED(0), "Ss 562\n", "", Some(ProcState::Running)),
        (
            "stopped",
            EXITED(0),
            "T 562\n",
            "",
            Some(ProcState::Stopped),
        ),
        (
            "a zombie",
            EXITED(0),
            "Z 562\n",
            "",
            Some(ProcState::Missing),
        ),
        (
            "alive, with a word",
            EXITED(1),
            "S 562\n",
            broken,
            Some(ProcState::Running),
        ),
    ] {
        assert_eq!(told(status, stdout, stderr), state, "{name}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_is_gone_only_from_a_proc_that_is_there() {
    use super::common::Scratch;
    use pacha_desk::process::process_info_in;
    let scratch = Scratch::new();
    let state = |pid| process_info_in(&scratch.0, pid).map(|info| info.state);
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(scratch.0.join(name)).unwrap();
        std::fs::write(scratch.0.join(name).join("stat"), text).unwrap();
    };
    assert_eq!(state(41), None, "nothing there");
    std::fs::create_dir_all(scratch.0.join("self")).unwrap();
    assert_eq!(state(41), None, "a folder that is no /proc");
    write("self", "1 (pacha) S 1\n");
    assert_eq!(state(41), Some(ProcState::Missing));
    write("41", &format!("41 (pacha) S {}\n", "1 ".repeat(30)));
    assert_eq!(state(41), Some(ProcState::Running));
    std::fs::create_dir_all(scratch.0.join("42/stat")).unwrap();
    assert_eq!(state(42), None, "there, but not to be read");
}

#[cfg(target_os = "linux")]
#[test]
fn a_process_that_ends_while_it_is_read_is_gone() {
    use super::common::Scratch;
    use pacha_desk::process::process_info_in;
    use std::os::fd::AsRawFd;
    let scratch = Scratch::new();
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let open = std::fs::File::open(format!("/proc/{}/stat", child.id())).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    std::fs::create_dir_all(scratch.0.join("41")).unwrap();
    let still = format!("/proc/self/fd/{}", open.as_raw_fd());
    std::os::unix::fs::symlink(&still, scratch.0.join("41/stat")).unwrap();
    let error = std::fs::read_to_string(&still).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(3), "{error}");
    let state = process_info_in(&scratch.0, 41).map(|info| info.state);
    assert_eq!(state, Some(ProcState::Missing));
}
