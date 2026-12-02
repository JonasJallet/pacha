//! Pacha : un chat sur le bureau, porte-parole des sessions de Claude Code.
//!
//! Sans argument, le programme montre le chat. Les autres commandes sont dans `cli.rs`
//! (« pacha --help » les liste).
// Sous Windows, pas de fenêtre de console derrière le chat.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::Write;

/// Comme `println!` et `eprintln!`, sans arrêter le programme si la sortie est fermée.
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

/// Les dossiers du chat, tels que toute commande les retrouve (y compris le dossier de
/// Claude Code retenu à l'installation).
fn paths() -> Paths {
    Paths::from_env(&home(), variable)
}

/// Les dossiers d'après l'environnement seul : ce que suit l'installation, qui retient
/// ensuite le dossier de Claude Code pour les autres commandes.
fn declared() -> Paths {
    Paths::locate(&home(), variable, XDG)
}

/// Le passage de l'ancien nom à Pacha : à la première commande, quelle qu'elle soit (la
/// barre d'état de Claude Code a besoin des réglages repris dès l'installation du paquet),
/// les réglages et le choix du démarrage sont repris (voir passage.rs). Rend ce qui a été
/// fait, sans rien afficher : un script d'événement ne doit rien dire.
fn carry_over() -> Vec<String> {
    let startup = Startup::from_env();
    let old = Paths::locate_named(&home(), variable, XDG, OLD_NAME);
    passage::carry(&old.config, &declared().config, &startup, &startup.target()).unwrap_or_else(|error| vec![format!("reprise impossible : {error}")])
}

/// Sous Windows le programme n'a pas de console à lui (une fenêtre noire s'ouvrirait
/// derrière le chat) : pour répondre à une commande, il s'attache à celle du terminal
/// qui l'a lancé. Sans terminal (double-clic), il n'y a personne à qui répondre.
fn attach_console() {
    #[cfg(windows)]
    // SAFETY : appel simple de l'API Windows, sans pointeur ; un échec est sans conséquence.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Lancé depuis un terminal (ses deux sorties y vont), le chat se relance détaché : une
/// nouvelle session, sans terminal ni sorties, et le terminal est rendu aussitôt. Une
/// sortie redirigée (« pacha 2> trace.txt ») le garde au premier plan, comme
/// « pacha run ». Rend vrai si le chat détaché est parti.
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
    // SAFETY : entre fork et exec, seul `setsid` est appelé, sûr à cet endroit (pas
    // d'allocation ni de verrou).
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
    // Le chat lui-même n'a rien à dire dans un terminal ; les scripts lancés par Claude
    // Code parlent par des tubes, qu'il ne faut pas détourner.
    if !matches!(command, "" | "run" | "hook" | "statusline") {
        attach_console();
    }
    let carried = if matches!(command, "--version" | "-V" | "--help" | "-h" | "help") { Vec::new() } else { carry_over() };
    let code = match command {
        // Appelés par Claude Code : ne rien afficher, ne jamais échouer.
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
