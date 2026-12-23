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

use pacha_core::ids::SessionId;
use pacha_core::text::{one_line, visible};
use pacha_desk::files::write_text;
use pacha_desk::paths::Paths;
use pacha_desk::setup::{self, EVENTS, Setup, calls_our_bar, has_hook, is_our_bar, is_ours};
use pacha_desk::startup::{Startup, hidden};
use serde_json::{Map, Value};

use crate::error::Failure;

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

const SESSIONS_SEEN: &str = "PACHA_STATUSLINE";
const MAX_SEEN: usize = 2;

fn setup_for(paths: &Paths, exe: PathBuf) -> Setup {
    Setup {
        exe,
        settings: paths.claude().join("settings.json"),
        config: paths.config.clone(),
        windows: cfg!(windows),
    }
}

fn show<E: std::fmt::Display>(title: &str, lines: Result<Vec<String>, E>) -> bool {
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
    let copied = (|| -> Result<Vec<String>, Failure> {
        let current = setup::current()?;
        if dry && current != target {
            return Ok(vec![format!("(dry run) copy to {}", target.display())]);
        }
        Ok(setup::place_program(&current, &target, cfg!(windows))?)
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
    let startup = Startup::from_env();
    let target = startup.installed_exe();
    let setup = setup_for(paths, target.clone());
    let ok = show("Claude Code settings", setup::uninstall(&setup));
    show(
        "Launch at login",
        startup.set(&target, false).map(|line| vec![line]),
    );
    let kept = std::fs::read_to_string(&setup.settings)
        .is_ok_and(|text| still_called(&text, &target, &startup.home));
    if kept {
        println!(
            "• Program kept: Claude Code's settings still call it ({}).",
            target.display()
        );
        println!("  Once the settings are fixed, run \"pacha uninstall\" again to finish.");
    } else if ok && setup::current().ok().as_ref() != Some(&target) {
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

fn still_called(settings: &str, target: &Path, home: &Path) -> bool {
    let plain = |text: &str| {
        let pieces = text.split(['/', '\\']).filter(|piece| !piece.is_empty());
        pieces.collect::<Vec<_>>().join("/")
    };
    let goes_on = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    let settings = plain(settings);
    let inside = target.strip_prefix(home).unwrap_or(target);
    let program = plain(&inside.to_string_lossy());
    settings.match_indices(&program).any(|(at, found)| {
        let after = settings.get(at + found.len()..).unwrap_or_default();
        !after.starts_with(goes_on)
    })
}

fn session_of(input: &str) -> Option<String> {
    let status = serde_json::from_str::<Value>(input).ok()?;
    let id = status.get("session_id")?.as_str()?;
    SessionId::from(id).names_a_file().then(|| id.to_string())
}

fn sessions_seen(outer: &str) -> Option<Vec<&str>> {
    let ids: Vec<&str> = outer.split_terminator(' ').collect();
    let ours = |id: &&str| SessionId::from(*id).names_a_file();
    (ids.len() <= MAX_SEEN && ids.iter().all(ours)).then_some(ids)
}

fn passed_on(outer: Option<&str>, session: Option<&str>) -> Option<String> {
    let outer = outer.and_then(sessions_seen);
    let again = outer.as_ref().is_some_and(|seen| {
        seen.len() >= MAX_SEEN || session.is_none_or(|session| seen.contains(&session))
    });
    let seen = outer.into_iter().flatten().chain(session);
    (!again).then(|| seen.collect::<Vec<_>>().join(" "))
}

fn keep_status(paths: &Paths, id: &str, input: &str) {
    if paths.refused().is_none() && (paths.volatile || paths.running()) {
        let file = paths.runtime.join("status").join(format!("{id}.json"));
        let _ = write_text(&file.to_string_lossy(), input);
    }
}

pub(crate) fn statusline(paths: &Paths) -> i32 {
    let mut input = String::new();
    let _ = std::io::stdin().take(1_048_576).read_to_string(&mut input);
    let session = session_of(&input);
    let outer = std::env::var(SESSIONS_SEEN).ok();
    let Some(seen) = passed_on(outer.as_deref(), session.as_deref()) else {
        return 0;
    };
    if let Some(id) = &session {
        keep_status(paths, id, &input);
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
        .env(SESSIONS_SEEN, seen)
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

fn shown(text: &str) -> String {
    one_line(&visible(text))
}

fn refusal(paths: &Paths) -> Option<String> {
    paths.refused().map(|error| shown(&error.to_string()))
}

fn exchange(paths: &Paths) -> Option<String> {
    let error = refusal(paths)?;
    Some(format!(
        "  exchange folder:      refused, no event gets through ({error})"
    ))
}

fn send(paths: &Paths, command: &str, argument: &str) -> i32 {
    if paths.config.join("stop").exists() {
        eprintln!("The cat is stopped (\"pacha start\" to restart it).");
        return 1;
    }
    if let Some(error) = refusal(paths) {
        eprintln!("The exchange folder is refused, the cat hears nothing ({error}).");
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
    if paths.refused().is_some() {
        return None;
    }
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
        && health_report(paths)
            .is_some_and(|report| report.get("bubble").and_then(Value::as_bool) == Some(true))
    {
        eprintln!("A bubble is waiting: answer it or mark it seen, then the cat can play.");
        return 1;
    }
    send(paths, "yarn", "")
}

fn remember(paths: &Paths, key: &str, value: bool) -> Result<(), Failure> {
    std::fs::create_dir_all(&paths.config)?;
    let file = paths.config.join("prefs.json");
    let mut prefs = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
        .unwrap_or_default();
    prefs.insert(key.to_string(), Value::Bool(value));
    Ok(write_text(
        &file.to_string_lossy(),
        &Value::Object(prefs).to_string(),
    )?)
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

fn bar_state(settings: &Value) -> &'static str {
    let command = settings
        .get("statusLine")
        .and_then(|bar| bar.get("command"))
        .and_then(Value::as_str);
    match command {
        Some(command) if is_our_bar(command) => "wrapped (quotas and context)",
        Some(command) if calls_our_bar(command) => "inside another command (quotas and context)",
        _ => "not wrapped (no quota, no context)",
    }
}

fn show_installation(paths: &Paths) {
    let setup = setup_for(paths, Startup::from_env().installed_exe());
    println!(
        "  installed program:    {}",
        if setup.exe.exists() {
            setup.exe.display().to_string()
        } else {
            "no (\"pacha install\")".into()
        }
    );
    let settings = std::fs::read_to_string(&setup.settings)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok());
    let Some(settings) = settings else {
        println!(
            "  Claude Code settings: not found or unreadable ({})",
            setup.settings.display()
        );
        return;
    };
    let wired = EVENTS
        .iter()
        .filter(|event| has_hook(&settings, event, is_ours))
        .count();
    println!(
        "  event scripts:        {wired} of {} in Claude Code's settings",
        EVENTS.len()
    );
    println!("  status line:          {}", bar_state(&settings));
}

fn sound_player() -> String {
    let reader = pacha_desk::sound::pick(
        std::env::var_os("PACHA_SOUND_PLAYER").map(PathBuf::from),
        pacha_desk::sound::on_path,
    );
    match reader {
        Some(reader) => reader.name(),
        None if cfg!(windows) => "PlaySound".into(),
        None => "none, the cat stays silent".into(),
    }
}

fn last_error(error: &str) -> String {
    format!(" (last: {})", shown(error))
}

fn session_line(session: &Value) -> String {
    let field = |key: &str, missing: &str| {
        shown(session.get(key).and_then(Value::as_str).unwrap_or(missing))
    };
    format!(
        "    - {}: {} ({})",
        field("name", "?"),
        field("label", "?"),
        field("sinceText", "")
    )
}

fn show_health(report: &Value) {
    let count = |key: &str| report.get(key).unwrap_or(&Value::Null);
    println!(
        "  errors:               {}{}",
        count("errors"),
        report
            .get("lastError")
            .and_then(Value::as_str)
            .map_or_default(last_error)
    );
    println!("  events received:      {}", count("events"));
    let sessions = report
        .get("view")
        .and_then(|view| view.get("sessions"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    println!("  sessions:             {}", sessions.len());
    for session in sessions.iter().take(12) {
        println!("{}", session_line(session));
    }
}

fn status(paths: &Paths, version: &str) -> i32 {
    println!("Pacha {version}");
    let alive = paths.running();
    println!(
        "  running:              {}",
        if alive { "yes" } else { "no" }
    );
    if let Some(line) = exchange(paths) {
        println!("{line}");
    }
    if paths.config.join("stop").exists() {
        println!("  stop requested:       yes (\"pacha start\" to lift it)");
    }
    show_installation(paths);
    println!("  sound player:         {}", sound_player());
    if alive && let Some(report) = health_report(paths) {
        show_health(&report);
    }
    0
}

fn start(paths: &Paths) -> i32 {
    let _ = std::fs::remove_file(paths.config.join("stop"));
    if paths.running() {
        println!("The cat is already running.");
        return 0;
    }
    if let Some(error) = refusal(paths) {
        eprintln!("The exchange folder is refused, the cat cannot start ({error}).");
        return 1;
    }
    let started = setup::current().and_then(|exe| {
        Command::new(exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    match started {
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
        "start" => start(paths),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_status_lines_show_no_raw_control_character() {
        let session =
            json!({"name": "a\u{1b}[2J\u{feff}b", "label": "x\u{202e}", "sinceText": "1 min"});
        assert_eq!(
            session_line(&session),
            "    - a‹U+001B›[2J‹U+FEFF›b: x‹U+202E› (1 min)"
        );
        assert_eq!(
            last_error("bad\u{1b}[2J\nfile"),
            " (last: bad‹U+001B›[2J file)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_exchange_folder_is_told() {
        let root = std::env::temp_dir().join(format!("pacha-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let run = root.join("run").display().to_string();
        let paths = Paths::from_env(&root, |name| {
            (name == "XDG_RUNTIME_DIR").then(|| run.clone())
        });
        assert_eq!(exchange(&paths), None);
        assert!(!paths.runtime.exists());
        std::fs::create_dir_all(&paths.runtime).unwrap();
        assert_eq!(exchange(&paths), None);
        std::fs::rename(&paths.runtime, root.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(root.join("elsewhere"), &paths.runtime).unwrap();
        let told = format!(
            "  exchange folder:      refused, no event gets through ({}: not a folder of this user)",
            paths.runtime.display()
        );
        assert_eq!(exchange(&paths), Some(told));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_command_leaves_a_refused_exchange_folder_alone() {
        let root = std::env::temp_dir().join(format!("pacha-command-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let run = root.join("run").display().to_string();
        let paths = Paths::from_env(&root, |name| {
            (name == "XDG_RUNTIME_DIR").then(|| run.clone())
        });
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(elsewhere.join("events")).unwrap();
        std::fs::write(elsewhere.join("health.json"), r#"{"bubble":true}"#).unwrap();
        std::fs::create_dir_all(paths.runtime.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &paths.runtime).unwrap();
        let _lock = paths.take().unwrap();
        for command in ["pet", "test", "seen"] {
            assert_eq!(send(&paths, command, ""), 1, "{command}");
        }
        assert_eq!(health_report(&paths), None);
        assert_eq!(
            std::fs::read_dir(elsewhere.join("events")).unwrap().count(),
            0
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_status_names_our_bar_and_no_other() {
        let ours = "'/usr/bin/pacha' statusline";
        let inside = format!("~/hud.sh | {ours}");
        for (command, said) in [
            (json!(ours), "wrapped (quotas and context)"),
            (json!(inside), "inside another command (quotas and context)"),
            (
                json!("~/pacha-theme/bar.sh"),
                "not wrapped (no quota, no context)",
            ),
            (json!(null), "not wrapped (no quota, no context)"),
        ] {
            let settings = json!({"statusLine": {"command": command}});
            assert_eq!(bar_state(&settings), said, "{command}");
        }
    }

    #[test]
    fn a_script_starts_once_for_a_session_and_for_two_at_most() {
        let (a, b, c) = (Some("aaaaaaaa"), Some("bbbbbbbb"), Some("cccccccc"));
        let both = Some("aaaaaaaa bbbbbbbb");
        for (outer, session, seen) in [
            (None, a, a),
            (a, a, None),
            (a, None, None),
            (a, b, both),
            (Some(""), None, None),
            (Some(""), b, b),
            (None, None, Some("")),
            (both, a, None),
            (both, c, None),
            (both, None, None),
            (Some("1"), None, Some("")),
            (Some("  "), None, Some("")),
        ] {
            let said = passed_on(outer, session);
            assert_eq!(said.as_deref(), seen, "{outer:?} {session:?}");
        }
    }

    fn calls(outer: Option<&str>, mut script: impl FnMut(&str) -> Vec<String>) -> usize {
        let mut waiting = vec![(outer.map(str::to_string), "00000000".to_string())];
        let mut calls = 0;
        while let Some((outer, session)) = waiting.pop() {
            calls += 1;
            assert!(calls < 100, "no end");
            let known = Some(session.as_str()).filter(|session| !session.is_empty());
            if let Some(seen) = passed_on(outer.as_deref(), known) {
                let back = script(&session).into_iter();
                waiting.extend(back.map(|session| (Some(seen.clone()), session)));
            }
        }
        calls
    }

    #[test]
    fn a_script_that_calls_back_ends_whatever_the_outer_variable() {
        let saved = |count: usize| (0..count).map(|n| format!("{n:08}")).collect::<Vec<_>>();
        let (long, three) = ("x".repeat(200_000), saved(3).join(" "));
        for outer in [
            None,
            Some(""),
            Some(" \t \n "),
            Some("  00000000  00000001  "),
            Some("1"),
            Some("two words"),
            Some("00000000 $(\u{e9}\u{fffd})"),
            Some(&three),
            Some(&long),
        ] {
            let said = outer.map(|text| text.chars().take(30).collect::<String>());
            let mut fresh = 0;
            let new = |_: &str| {
                fresh += 1;
                vec![format!("{fresh:08}")]
            };
            let turn = |session: &str| vec![saved(2)[usize::from(session == "00000000")].clone()];
            assert_eq!(calls(outer, |same| vec![same.into()]), 2, "same, {said:?}");
            assert_eq!(calls(outer, |_| vec![String::new()]), 2, "none, {said:?}");
            assert_eq!(calls(outer, new), 3, "new, {said:?}");
            assert_eq!(calls(outer, turn), 3, "in turn, {said:?}");
            assert_eq!(calls(outer, |_| saved(3)), 10, "3 saved, {said:?}");
            assert_eq!(calls(outer, |_| saved(5)), 26, "5 saved, {said:?}");
        }
    }

    #[test]
    fn only_an_identifier_that_names_a_file_is_a_session() {
        let id = "aaaaaaaa-0000-4000-8000-000000000001";
        let session = |id: Value| session_of(&json!({"session_id": id}).to_string());
        assert_eq!(session(json!(id)).as_deref(), Some(id));
        for id in [json!("../../escape"), json!(5), json!(null)] {
            assert_eq!(session(id.clone()), None, "{id}");
        }
        assert_eq!(session_of(""), None);
    }

    #[test]
    fn a_program_written_with_a_tilde_is_still_called() {
        let home = Path::new("/home/x");
        let target = home.join(".local/share/pacha/pacha");
        for (command, called) in [
            ("'/home/x/.local/share/pacha/pacha' statusline", true),
            ("~/.local/share/pacha/pacha statusline | sed s/a/b/", true),
            ("$HOME/.local/share/pacha/pacha statusline", true),
            ("~/.local/share//pacha/pacha statusline", true),
            ("\"$HOME/.local/share/pacha/pacha\" statusline", true),
            ("~/.local/share/pacha/pacha-notify.sh", false),
            ("~/.local/share/pacha/pacha_old statusline", false),
            ("~/.local/share/pacha/pacha.old statusline", false),
            ("~/.local/share/pacha/pachas statusline", false),
            ("~/.local/share/pacha/pacha2 statusline", false),
            (
                "~/.local/share/pacha/pacha-notify.sh; ~/.local/share/pacha/pacha statusline",
                true,
            ),
            ("/usr/bin/pacha statusline", false),
            ("", false),
        ] {
            let settings = json!({"statusLine": {"command": command}}).to_string();
            assert_eq!(still_called(&settings, &target, home), called, "{command}");
        }
        assert!(!still_called("", &target, home));
        let windows = r"C:\Users\x\AppData\Local\pacha\pacha.exe";
        let doubled = format!("{} hook | tee log", windows.replace('\\', r"\\"));
        for command in [windows, &doubled] {
            let settings = json!({"command": command}).to_string();
            let home = Path::new(r"C:\Users\x");
            assert!(
                still_called(&settings, Path::new(windows), home),
                "{command}"
            );
        }
    }
}
