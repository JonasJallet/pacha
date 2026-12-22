use std::io::{Read, Write};

macro_rules! println {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($arg)*); }};
}
macro_rules! eprintln {
    ($($arg:tt)*) => {{ let _ = writeln!(std::io::stderr(), $($arg)*); }};
}
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pacha_desk::files::write_text;
use pacha_desk::paths::Paths;
use pacha_desk::setup::{self, EVENTS, Setup, is_ours};
use pacha_desk::startup::{Startup, hidden};
use serde_json::Value;

pub(crate) const USAGE: &str = "\
Usage: pacha [COMMAND]

  (none)            starts the cat (from a terminal, it detaches and gives the prompt back)
  run               starts the cat in the foreground: its messages stay in the terminal
  install           hooks the cat up to Claude Code (settings backed up first)
                    options: --autostart (start it at login), --dry-run
  uninstall         undoes the installation
  status            says whether the cat is running and what it sees
  test              sends a fake event: the cat should answer with a bubble
  seen              marks everything waiting as seen
  quiet on|off      no more bubbles (the badge keeps counting)
  discreet on|off   no word from the sessions shows on screen
  pet               pets the cat
  play              brings out the laser: the cat chases the red dot (a click stops it)
  yarn              brings out a ball of yarn: the cat plays on its own (a click on it stops it)
  home              sends the cat back to its corner, after a game took it away
  stop              stops the cat and keeps it from starting again
  start             lifts the stop and starts the cat again
  hook, statusline  called by Claude Code, not by hand";

fn setup_for(paths: &Paths, exe: PathBuf) -> Setup {
    Setup {
        exe,
        settings: paths.claude().join("settings.json"),
        config: paths.config.clone(),
        windows: cfg!(windows),
    }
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

pub(crate) fn install(paths: &Paths, args: &[String]) -> i32 {
    let dry = args.iter().any(|arg| arg == "--dry-run");
    let target = Startup::from_env().installed_exe();
    let copied = (|| -> Result<Vec<String>, String> {
        let current = std::env::current_exe().map_err(|error| error.to_string())?;
        if dry && current != target {
            return Ok(vec![format!("(dry run) copy to {}", target.display())]);
        }
        setup::place_program(&current, &target, cfg!(windows))
    })();
    if !show("Program", copied) {
        return 1;
    }
    let ok = show(
        "Claude Code settings",
        setup::install(&setup_for(paths, target.clone()), dry),
    );
    if ok && !dry {
        let given = std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        if let Err(error) = paths.remember_claude(given.as_deref()) {
            println!("  (Claude Code folder not remembered: {error})");
        } else if let Some(folder) = &given {
            println!("  Claude Code folder remembered: {}", folder.display());
        }
    }
    if args.iter().any(|arg| arg == "--autostart") {
        let result = if dry {
            Ok(vec!["(dry run) launch at login".into()])
        } else {
            Startup::from_env()
                .set(&target, true)
                .map(|line| vec![line])
        };
        show("Launch at login", result);
    }
    if !ok {
        println!("\nClaude Code's settings were not changed. The cat will still see the sessions");
        println!("through the registry, run \"pacha install\" again once the settings are fixed.");
        return 1;
    }
    if !dry {
        println!("\nInstallation complete.");
        println!("  → To see the cat: {}", target.display());
        println!("  → Claude Code sessions already open are seen through the registry, their");
        println!("    detailed events arrive as soon as Claude Code rereads its settings.");
    }
    0
}

pub(crate) fn uninstall(paths: &Paths) -> i32 {
    let target = Startup::from_env().installed_exe();
    let setup = setup_for(paths, target.clone());
    let ok = show("Claude Code settings", setup::uninstall(&setup));
    show(
        "Launch at login",
        Startup::from_env()
            .set(&target, false)
            .map(|line| vec![line]),
    );
    let still_called = std::fs::read_to_string(&setup.settings)
        .is_ok_and(|text| text.contains(&*target.to_string_lossy()));
    if still_called {
        println!(
            "• Program kept: Claude Code's settings still call it ({}).",
            target.display()
        );
        println!("  Once the settings are fixed, run \"pacha uninstall\" again to finish.");
    } else if ok && std::env::current_exe().ok().as_ref() != Some(&target) {
        match setup::remove_program(&target) {
            Ok(true) => println!("• Program removed: {}", target.display()),
            Ok(false) => {}
            Err(error) => {
                println!("• Program kept, it cannot be removed: {error}");
                println!("  Stop the cat (\"pacha stop\"), then run \"pacha uninstall\" again.");
            }
        }
    }
    println!(
        "\nUninstallation complete. Preferences are kept in {}.",
        paths.config.display()
    );
    i32::from(!ok)
}

pub(crate) fn statusline(paths: &Paths) -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().take(1_048_576).read_to_string(&mut input);
    if let Ok(status) = serde_json::from_str::<Value>(&input) {
        let valid = |id: &&str| {
            (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
        };
        if let Some(id) = status["session_id"].as_str().filter(valid) {
            let folder = paths.runtime.join("status");
            if folder.is_dir() && (paths.volatile || paths.running()) {
                let _ = write_text(&folder.join(format!("{id}.json")).to_string_lossy(), &input);
            }
        }
    }
    let Ok(original) = std::fs::read_to_string(paths.config.join("statusline-original")) else {
        return 0;
    };
    let shell = if cfg!(windows) {
        ("powershell", "-Command")
    } else if Path::new("/bin/bash").exists() {
        ("/bin/bash", "-c")
    } else {
        ("/bin/sh", "-c")
    };
    let Ok(mut child) = hidden(Command::new(shell.0).arg(shell.1).arg(&original))
        .stdin(Stdio::piped())
        .spawn()
    else {
        return 0;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(0)
}

fn send(paths: &Paths, command: &str, argument: &str) -> i32 {
    if paths.config.join("stop").exists() {
        eprintln!("The cat is stopped (\"pacha start\" to restart it).");
        return 1;
    }
    let events = paths.runtime.join("events");
    if !events.is_dir() || !paths.running() {
        eprintln!("The cat is not running. Start it with \"pacha\".");
        return 1;
    }
    let file = events.join(format!("command-{}.json", std::process::id()));
    let payload = serde_json::json!({"pacha": command, "argument": argument}).to_string();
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
    eprintln!("The cat is not answering.");
    3
}

fn health_report(paths: &Paths) -> Option<Value> {
    let health = paths.runtime.join("health.json");
    let before = std::fs::metadata(&health)
        .and_then(|meta| meta.modified())
        .ok();
    if send(paths, "dump", "") == 0 {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(2)
            && std::fs::metadata(&health)
                .and_then(|meta| meta.modified())
                .ok()
                == before
        {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    std::fs::read_to_string(&health)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
}

fn yarn(paths: &Paths) -> i32 {
    if !paths.config.join("stop").exists()
        && paths.running()
        && health_report(paths).is_some_and(|report| report["bubble"] == true)
    {
        eprintln!("A bubble is waiting: answer it or mark it seen, then the cat can play.");
        return 1;
    }
    send(paths, "yarn", "")
}

fn remember(paths: &Paths, key: &str, value: bool) -> Result<(), String> {
    std::fs::create_dir_all(&paths.config).map_err(|error| error.to_string())?;
    let file = paths.config.join("prefs.json");
    let mut prefs = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    prefs[key] = Value::Bool(value);
    write_text(&file.to_string_lossy(), &prefs.to_string())
}

fn on_off(paths: &Paths, command: &str, argument: Option<&String>) -> i32 {
    let Some(choice) = argument
        .map(String::as_str)
        .filter(|choice| matches!(*choice, "on" | "off"))
    else {
        eprintln!("Say on or off.");
        return 2;
    };
    if send(paths, command, choice) == 0 {
        return 0;
    }
    match remember(paths, command, choice == "on") {
        Ok(()) => {
            println!("Setting saved, applied the next time the cat starts.");
            0
        }
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn status(paths: &Paths, version: &str) -> i32 {
    println!("Pacha {version}");
    let alive = paths.running();
    println!(
        "  running:              {}",
        if alive { "yes" } else { "no" }
    );
    if paths.config.join("stop").exists() {
        println!("  stop requested:       yes (\"pacha start\" to lift it)");
    }
    let setup = setup_for(paths, Startup::from_env().installed_exe());
    println!(
        "  installed program:    {}",
        if setup.exe.exists() {
            setup.exe.display().to_string()
        } else {
            "no (\"pacha install\")".into()
        }
    );
    match std::fs::read_to_string(&setup.settings)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok())
    {
        Some(settings) => {
            let wired = EVENTS
                .iter()
                .filter(|event| {
                    settings["hooks"][**event].as_array().is_some_and(|groups| {
                        groups.iter().any(|group| {
                            group["hooks"]
                                .as_array()
                                .is_some_and(|hooks| hooks.iter().any(is_ours))
                        })
                    })
                })
                .count();
            println!(
                "  event scripts:        {wired} of {} in Claude Code's settings",
                EVENTS.len()
            );
            let bar = settings["statusLine"]["command"]
                .as_str()
                .is_some_and(|command| command.contains("pacha"));
            println!(
                "  status line:          {}",
                if bar {
                    "wrapped (quotas and context)"
                } else {
                    "not wrapped (no quota, no context)"
                }
            );
        }
        None => println!(
            "  Claude Code settings: not found or unreadable ({})",
            setup.settings.display()
        ),
    }
    let reader = pacha_puppet::sound::pick(
        std::env::var_os("PACHA_SOUND_PLAYER").map(PathBuf::from),
        pacha_puppet::sound::on_path,
    );
    let reader = match reader {
        Some(reader) => reader.name(),
        None if cfg!(windows) => "PlaySound".into(),
        None => "none, the cat stays silent".into(),
    };
    println!("  sound player:         {reader}");
    if !alive {
        return 0;
    }
    if let Some(report) = health_report(paths) {
        println!(
            "  errors:               {}{}",
            report["errors"],
            report["lastError"]
                .as_str()
                .map_or_default(|error| format!(" (last: {error})"))
        );
        println!("  events received:      {}", report["events"]);
        let sessions = report["view"]["sessions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        println!("  sessions:             {}", sessions.len());
        for session in sessions.iter().take(12) {
            println!(
                "    - {}: {} ({})",
                session["name"].as_str().unwrap_or("?"),
                session["label"].as_str().unwrap_or("?"),
                session["sinceText"].as_str().unwrap_or("")
            );
        }
    }
    0
}

pub(crate) fn gesture(paths: &Paths, version: &str, command: &str, args: &[String]) -> Option<i32> {
    Some(match command {
        "status" => status(paths, version),
        "test" => send(paths, "test", ""),
        "seen" => send(paths, "seen", ""),
        "pet" => send(paths, "pet", ""),
        "play" => send(paths, "play", ""),
        "yarn" => yarn(paths),
        "home" => send(paths, "home", ""),
        "quiet" => on_off(paths, "quiet", args.first()),
        "discreet" => on_off(paths, "discreet", args.first()),
        "stop" => {
            let made = std::fs::create_dir_all(&paths.config)
                .and_then(|()| std::fs::write(paths.config.join("stop"), ""));
            match made {
                Ok(()) => {
                    println!("The cat stops and will not start again before \"pacha start\".");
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
                println!("The cat is already running.");
                return Some(0);
            }
            let exe = std::env::current_exe().ok()?;
            match Command::new(exe)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(_) => {
                    println!("The cat is started again.");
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
