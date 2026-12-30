use std::process::{Command, Stdio};

const PORTAL: [&str; 8] = [
    "call",
    "--session",
    "--timeout=2",
    "--dest=org.freedesktop.portal.Desktop",
    "--object-path=/org/freedesktop/portal/desktop",
    "--method=org.freedesktop.portal.Settings.Read",
    "org.freedesktop.appearance",
    "color-scheme",
];
const GNOME: [&str; 3] = ["get", "org.gnome.desktop.interface", "color-scheme"];

fn answer(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    String::from_utf8(output.stdout).ok()
}

pub fn said_by_the_portal(answer: &str) -> Option<bool> {
    let value = answer.split_once("uint32 ")?.1;
    let digits = value.split(|c: char| !c.is_ascii_digit()).next()?;
    match digits {
        "1" => Some(true),
        "0" | "2" => Some(false),
        _ => None,
    }
}

pub fn said_by_gnome(answer: &str) -> Option<bool> {
    match answer.trim().trim_matches('\'') {
        "prefer-dark" => Some(true),
        "prefer-light" | "default" => Some(false),
        _ => None,
    }
}

pub fn prefers_dark() -> Option<bool> {
    if cfg!(any(windows, target_os = "macos")) {
        return None;
    }
    answer("gdbus", &PORTAL)
        .and_then(|answer| said_by_the_portal(&answer))
        .or_else(|| answer("gsettings", &GNOME).and_then(|answer| said_by_gnome(&answer)))
}
