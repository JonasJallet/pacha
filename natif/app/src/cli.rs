//! Les commandes du programme autres que « montrer le chat » : installation,
//! barre d'état, et les gestes qu'on peut faire au clavier (ou attacher à un raccourci).
use std::io::{Read, Write};

/// Comme `println!`, sans arrêter le programme si la sortie est fermée (tube rompu).
macro_rules! println {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($arg)*); }};
}
/// Comme `eprintln!`, sans arrêter le programme si la sortie d'erreur est fermée.
macro_rules! eprintln {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stderr(), $($arg)*); }};
}
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pacha_lib::desk::{Paths, write_text};
use pacha_lib::setup::{self, EVENTS, Setup, is_ours};
use pacha_lib::startup::{Startup, hidden};
use serde_json::Value;

pub const USAGE: &str = "\
Usage : pacha [COMMANDE]

  (rien)            lance le chat (depuis un terminal, il s'en détache et rend la main)
  run               lance le chat au premier plan : ses messages restent dans le terminal
  install           branche le chat sur Claude Code (réglages sauvegardés avant)
                    options : --autostart (le lancer à l'ouverture de session), --dry-run
  uninstall         défait l'installation
  etat              dit si le chat tourne et ce qu'il voit
  essai             envoie un faux événement : le chat doit répondre par une bulle
  vu                marque tout ce qui attend comme vu
  silence on|off    plus aucune bulle (la pastille continue de compter)
  discret on|off    aucun mot venu des sessions n'apparaît à l'écran
  caresse           caresse le chat
  jouer             sort le laser : le chat court après le point rouge (un clic l'arrête)
  coin              renvoie le chat dans son coin, d'où un jeu l'a sorti
  stop              arrête le chat et l'empêche de redémarrer
  start             lève l'arrêt et relance le chat
  hook, statusline  appelés par Claude Code, pas à la main";

fn setup_for(paths: &Paths, exe: PathBuf) -> Setup {
    Setup { exe, settings: paths.claude().join("settings.json"), config: paths.config.clone(), windows: cfg!(windows) }
}

fn show(title: &str, lines: Result<Vec<String>, String>) -> bool {
    println!("• {title}");
    match lines {
        Ok(lines) => {
            for line in lines {
                println!("  {line}");
            }
            true
        }
        Err(error) => {
            println!("  {error}");
            false
        }
    }
}

pub fn install(paths: &Paths, args: &[String]) -> i32 {
    let dry = args.iter().any(|arg| arg == "--dry-run");
    let target = Startup::from_env().installed_exe();
    let copied = (|| -> Result<Vec<String>, String> {
        let current = std::env::current_exe().map_err(|error| error.to_string())?;
        if dry && current != target {
            return Ok(vec![format!("(simulation) copie vers {}", target.display())]);
        }
        setup::place_program(&current, &target, cfg!(windows))
    })();
    if !show("Programme", copied) {
        return 1;
    }
    let ok = show("Réglages de Claude Code", setup::install(&setup_for(paths, target.clone()), dry));
    // Le dossier de Claude Code que dit ce terminal est retenu : le chat lancé à
    // l'ouverture de session, qui ne voit pas cette variable, regardera au même endroit.
    if ok && !dry {
        let given = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|value| !value.is_empty()).map(PathBuf::from);
        if let Err(error) = paths.remember_claude(given.as_deref()) {
            println!("  (dossier de Claude Code non retenu : {error})");
        } else if let Some(folder) = &given {
            println!("  dossier de Claude Code retenu : {}", folder.display());
        }
    }
    if args.iter().any(|arg| arg == "--autostart") {
        let result = if dry { Ok(vec!["(simulation) lancement à l'ouverture de session".into()]) } else { Startup::from_env().set(&target, true).map(|line| vec![line]) };
        show("Ouverture de session", result);
    }
    if !ok {
        println!("\nLes réglages de Claude Code n'ont pas été modifiés. Le chat verra quand même les");
        println!("sessions par le registre ; relancez « pacha install » une fois les réglages réparés.");
        return 1;
    }
    if !dry {
        println!("\nInstallation terminée.");
        println!("  → Pour voir le chat : {}", target.display());
        println!("  → Les sessions Claude Code déjà ouvertes sont vues par le registre ; leurs");
        println!("    événements détaillés arrivent dès que Claude Code relit ses réglages.");
    }
    0
}

pub fn uninstall(paths: &Paths) -> i32 {
    let target = Startup::from_env().installed_exe();
    let setup = setup_for(paths, target.clone());
    let ok = show("Réglages de Claude Code", setup::uninstall(&setup));
    show("Ouverture de session", Startup::from_env().set(&target, false).map(|line| vec![line]));
    // Tant que les réglages de Claude Code appellent encore le programme (une barre d'état
    // restée enveloppée, par exemple), il reste en place : le retirer la casserait.
    let still_called = std::fs::read_to_string(&setup.settings).is_ok_and(|text| text.contains(&*target.to_string_lossy()));
    if still_called {
        println!("• Programme gardé : les réglages de Claude Code l'appellent encore ({}).", target.display());
        println!("  Une fois les réglages réparés, relancez « pacha uninstall » pour finir.");
    } else if ok && std::env::current_exe().ok().as_ref() != Some(&target) {
        match setup::remove_program(&target) {
            Ok(true) => println!("• Programme retiré : {}", target.display()),
            Ok(false) => {}
            Err(error) => {
                println!("• Programme gardé, il ne se laisse pas retirer : {error}");
                println!("  Arrêtez le chat (« pacha stop »), puis relancez « pacha uninstall ».");
            }
        }
    }
    println!("\nDésinstallation terminée. Les préférences sont gardées dans {}.", paths.config.display());
    if ok { 0 } else { 1 }
}

/// `pacha statusline` : Claude Code donne l'état de la session (quotas, contexte)
/// sur l'entrée ; on en garde une copie pour le chat, puis on rend la main à la
/// commande de barre d'état d'origine, dont la sortie devient la barre d'état.
pub fn statusline(paths: &Paths) -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().take(1_048_576).read_to_string(&mut input);
    if let Ok(status) = serde_json::from_str::<Value>(&input) {
        let valid = |id: &&str| (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if let Some(id) = status["session_id"].as_str().filter(valid) {
            let folder = paths.runtime.join("status");
            // Comme pour les événements : là où ce dossier survit à la session, rien n'y
            // est déposé si aucun chat ne tourne pour le lire.
            if folder.is_dir() && (paths.volatile || paths.running()) {
                let _ = write_text(&folder.join(format!("{id}.json")).to_string_lossy(), &input);
            }
        }
    }
    let Ok(original) = std::fs::read_to_string(paths.config.join("statusline-original")) else { return 0 };
    let shell = if cfg!(windows) { ("powershell", "-Command") } else if Path::new("/bin/bash").exists() { ("/bin/bash", "-c") } else { ("/bin/sh", "-c") };
    let Ok(mut child) = hidden(Command::new(shell.0).arg(shell.1).arg(&original)).stdin(Stdio::piped()).spawn() else { return 0 };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    child.wait().ok().and_then(|status| status.code()).unwrap_or(0)
}

/// Dépose une commande dans le dossier que le chat surveille et attend qu'il la prenne.
/// Codes de retour : 0 prise ; 1 chat arrêté ou absent ; 3 pas de réponse à temps.
fn send(paths: &Paths, command: &str, argument: &str) -> i32 {
    if paths.config.join("stop").exists() {
        eprintln!("Le chat est à l'arrêt (« pacha start » pour le relancer).");
        return 1;
    }
    let events = paths.runtime.join("events");
    if !events.is_dir() || !paths.running() {
        eprintln!("Le chat ne tourne pas. Lancez-le avec « pacha ».");
        return 1;
    }
    let file = events.join(format!("commande-{}.json", std::process::id()));
    let payload = serde_json::json!({"chat_meme": command, "argument": argument}).to_string();
    if let Err(error) = write_text(&file.to_string_lossy(), &payload) {
        eprintln!("{error}");
        return 1;
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        if !file.exists() {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(&file);
    eprintln!("Le chat ne répond pas.");
    3
}

/// Note une préférence pour un chat qui ne tourne pas : appliquée à son démarrage.
fn remember(paths: &Paths, key: &str, value: bool) -> Result<(), String> {
    std::fs::create_dir_all(&paths.config).map_err(|error| error.to_string())?;
    let file = paths.config.join("prefs.json");
    let mut prefs = std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).filter(Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    prefs[key] = Value::Bool(value);
    write_text(&file.to_string_lossy(), &prefs.to_string())
}

fn on_off(paths: &Paths, command: &str, argument: Option<&String>) -> i32 {
    let Some(choice) = argument.map(String::as_str).filter(|choice| matches!(*choice, "on" | "off")) else {
        eprintln!("Précisez on ou off.");
        return 2;
    };
    if send(paths, command, choice) == 0 {
        return 0;
    }
    match remember(paths, command, choice == "on") {
        Ok(()) => {
            println!("Réglage noté, appliqué au prochain démarrage du chat.");
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn etat(paths: &Paths, version: &str) -> i32 {
    println!("Pacha {version}");
    let alive = paths.running();
    println!("  en marche            : {}", if alive { "oui" } else { "non" });
    if paths.config.join("stop").exists() {
        println!("  arrêt demandé        : oui (« pacha start » pour le lever)");
    }
    let setup = setup_for(paths, Startup::from_env().installed_exe());
    println!("  programme installé   : {}", if setup.exe.exists() { setup.exe.display().to_string() } else { "non (« pacha install »)".into() });
    match std::fs::read_to_string(&setup.settings).ok().and_then(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok()) {
        Some(settings) => {
            let wired = EVENTS
                .iter()
                .filter(|event| {
                    settings["hooks"][**event].as_array().is_some_and(|groups| {
                        groups.iter().any(|group| group["hooks"].as_array().is_some_and(|hooks| hooks.iter().any(is_ours)))
                    })
                })
                .count();
            println!("  scripts d'événement  : {wired} sur {} dans les réglages de Claude Code", EVENTS.len());
            let bar = settings["statusLine"]["command"].as_str().is_some_and(|command| command.contains("pacha"));
            println!("  barre d'état         : {}", if bar { "enveloppée (quotas et contexte)" } else { "non enveloppée (ni quota ni contexte)" });
        }
        None => println!("  réglages Claude Code : introuvables ou illisibles ({})", setup.settings.display()),
    }
    // Le même choix que le chat : le lecteur d'un essai, sinon celui du système.
    let reader = pacha_lib::sound::pick(std::env::var_os("PACHA_SOUND_PLAYER").map(PathBuf::from), pacha_lib::sound::on_path);
    let reader = match reader {
        Some(reader) => reader.name(),
        None if cfg!(windows) => "PlaySound".into(),
        None => "aucun, le chat se tait".into(),
    };
    println!("  lecteur de sons      : {reader}");
    if !alive {
        return 0;
    }
    // Le chat écrit son état à la demande : on le lui demande, puis on le lit.
    let health = paths.runtime.join("health.json");
    let before = std::fs::metadata(&health).and_then(|meta| meta.modified()).ok();
    if send(paths, "dump", "") == 0 {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(2) && std::fs::metadata(&health).and_then(|meta| meta.modified()).ok() == before {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if let Some(report) = std::fs::read_to_string(&health).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()) {
        println!("  erreurs              : {}{}", report["errors"], report["lastError"].as_str().map(|error| format!(" (dernière : {error})")).unwrap_or_default());
        println!("  événements reçus     : {}", report["events"]);
        let sessions = report["view"]["sessions"].as_array().cloned().unwrap_or_default();
        println!("  sessions             : {}", sessions.len());
        for session in sessions.iter().take(12) {
            println!("    - {} : {} ({})", session["name"].as_str().unwrap_or("?"), session["label"].as_str().unwrap_or("?"), session["sinceText"].as_str().unwrap_or(""));
        }
    }
    0
}

/// Les gestes au clavier. Rend le code de sortie, ou rien si la commande n'en est pas un.
pub fn gesture(paths: &Paths, version: &str, command: &str, args: &[String]) -> Option<i32> {
    Some(match command {
        "etat" => etat(paths, version),
        "essai" => send(paths, "test", ""),
        "vu" => send(paths, "seen", ""),
        "caresse" => send(paths, "pet", ""),
        "jouer" => send(paths, "play", ""),
        "coin" => send(paths, "home", ""),
        "silence" => on_off(paths, "quiet", args.first()),
        "discret" => on_off(paths, "discreet", args.first()),
        "stop" => {
            let made = std::fs::create_dir_all(&paths.config).and_then(|()| std::fs::write(paths.config.join("stop"), ""));
            match made {
                Ok(()) => {
                    println!("Le chat s'arrête et ne redémarrera pas avant « pacha start ».");
                    0
                }
                Err(error) => {
                    eprintln!("{error}");
                    1
                }
            }
        }
        "start" => {
            let _ = std::fs::remove_file(paths.config.join("stop"));
            if paths.running() {
                println!("Le chat tourne déjà.");
                return Some(0);
            }
            let exe = std::env::current_exe().ok()?;
            match Command::new(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                Ok(_) => {
                    println!("Le chat est relancé.");
                    0
                }
                Err(error) => {
                    eprintln!("{error}");
                    1
                }
            }
        }
        _ => return None,
    })
}
