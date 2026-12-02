#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
#[cfg(all(unix, not(target_os = "macos")))]
mod monitors;
#[cfg(all(unix, not(target_os = "macos")))]
mod shape;
mod stage;
mod veil;
mod voice;

use pacha_lib::desk::{OLD_NAME, Paths, XDG};
use pacha_lib::passage;
use pacha_lib::startup::Startup;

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

fn carry_over() -> Vec<String> {
    let startup = Startup::from_env();
    let old = Paths::locate_named(&home(), variable, XDG, OLD_NAME);
    passage::carry(&old.config, &declared().config, &startup, &startup.target()).unwrap_or_else(|error| vec![format!("reprise impossible : {error}")])
}

fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(unix)]
fn detach() -> bool {
    use std::io::IsTerminal;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    if !(std::io::stdout().is_terminal() && std::io::stderr().is_terminal()) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut command = Command::new(exe);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    unsafe {
        command.pre_exec(|| if libc::setsid() == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
    }
    command.spawn().is_ok()
}

#[cfg(not(unix))]
fn detach() -> bool {
    false
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = arguments.first().map(String::as_str).unwrap_or("");
    let rest = arguments.get(1..).unwrap_or(&[]);
    if !matches!(command, "" | "run" | "hook" | "statusline") {
        attach_console();
    }
    let carried = if matches!(command, "--version" | "-V" | "--help" | "-h" | "help") { Vec::new() } else { carry_over() };
    let code = match command {
        "hook" => {
            hook::run(&paths());
            0
        }
        "statusline" => cli::statusline(&paths()),
        "" if detach() => 0,
        "" | "run" => match stage::run(paths(), VERSION, &carried) {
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
            eprintln!("Commande inconnue : {other}.\n\n{}", cli::USAGE);
            2
        }),
    };
    std::process::exit(code);
}
