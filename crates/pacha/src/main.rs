#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![expect(
    clippy::indexing_slicing,
    reason = "written before the workspace lints, removed when the crate is reshaped"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "pixel geometry in f32"
)]

use std::io::Write;

macro_rules! println {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($arg)*); }};
}
macro_rules! eprintln {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stderr(), $($arg)*); }};
}

mod cli;
mod floor;
mod fonts;
mod hook;
mod platform;
mod stage;
mod texts;
mod veil;
mod voice;
mod yarn;

use pacha_desk::paths::{Paths, XDG};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn home() -> std::path::PathBuf {
    std::env::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn paths() -> Paths {
    Paths::from_env(&home(), variable)
}

fn declared() -> Paths {
    Paths::locate(&home(), variable, XDG)
}

#[cfg(unix)]
fn detach() -> bool {
    use std::io::IsTerminal;
    use std::process::{Command, Stdio};
    if paths().refused().is_some()
        || !(std::io::stdout().is_terminal() && std::io::stderr().is_terminal())
    {
        return false;
    }
    let Ok(exe) = pacha_desk::setup::current() else {
        return false;
    };
    let mut command = Command::new(exe);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    platform::leave_session(&mut command);
    command.spawn().is_ok()
}

#[cfg(not(unix))]
fn detach() -> bool {
    false
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = arguments.first().map_or("", String::as_str);
    let rest = arguments.get(1..).unwrap_or(&[]);
    if !matches!(command, "" | "run" | "hook" | "statusline") {
        platform::attach_console();
    }
    let code = match command {
        "hook" => {
            hook::run(&paths(), rest.iter().any(|argument| argument == "--wait"));
            0
        }
        "statusline" => cli::statusline(&paths()),
        "" if detach() => 0,
        "" | "run" => match stage::run(paths(), VERSION) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("[pacha] {error}");
                1
            }
        },
        "install" => cli::install(&declared(), rest),
        "uninstall" => cli::uninstall(&paths()),
        "--version" | "-V" => {
            println!("pacha {VERSION}");
            0
        }
        "--help" | "-h" | "help" => {
            println!("pacha {VERSION}\n\n{}", cli::USAGE);
            0
        }
        other => cli::gesture(&paths(), VERSION, other, rest).unwrap_or_else(|| {
            eprintln!("Unknown command: {other}.\n\n{}", cli::USAGE);
            2
        }),
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_numbers_are_read_to_the_last_digit() {
        assert_eq!(
            serde_json::from_str::<f64>("51.248178375505404")
                .unwrap()
                .to_bits(),
            51.248_178_375_505_404_f64.to_bits()
        );
    }
}
