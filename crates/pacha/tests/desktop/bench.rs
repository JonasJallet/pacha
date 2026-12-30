use std::env;
use std::fs::{self, File};
use std::os::unix::fs::{DirBuilderExt, symlink};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, id};
use std::sync::{Mutex, PoisonError};

use serde_json::json;

use crate::bus::{Bus, Place};
use crate::clock::{pause, wait};
use crate::scene::{PLAYER, REPORT, SOUNDS, Scene};

const WORK: &str = "PACHA_TEST_WORK";
const KEEP: &str = "PACHA_TEST_KEEP";
const WALLPAPER: &str = "/usr/share/gnome-shell/perf-background.xml";
const DISPLAY_LINE: &str = "Using public X11 display ";
const KEY: &str = "x-key";
const KEY_OF_THE_SHELL: &str = ".mutter-Xwaylandauth.";
const FORGOTTEN: [&str; 13] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "GNOME_SHELL_SESSION_MODE",
    "CLAUDE_CONFIG_DIR",
    "LC_ALL",
    "LC_MESSAGES",
    "LANGUAGE",
    "PACHA_TRACE",
    "RUST_TEST_THREADS",
];
const SHELL: Place = Place {
    name: "org.gnome.Shell",
    path: "/org/gnome/Shell",
    interface: "org.freedesktop.DBus.Properties",
};

static ALONE: Mutex<()> = Mutex::new(());

struct Shell(Child);

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(crate) fn play(name: &str, screens: &[&str], seconds: u32, scene: impl FnOnce(&Scene)) {
    if let Some(work) = env::var_os(WORK) {
        inside(&PathBuf::from(work), screens, scene);
    } else {
        apart(name, seconds);
    }
}

fn apart(name: &str, seconds: u32) {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let unit = format!("pacha-desktop-{}-{name}", id());
    let work = env::temp_dir().join(&unit);
    let runtime = env::var_os("XDG_RUNTIME_DIR").expect("a session");
    let runtime = PathBuf::from(runtime).join(format!("pacha-{}", id()));
    fs::create_dir_all(work.join("out")).unwrap();
    fs::create_dir_all(work.join("home/.claude/sessions")).unwrap();
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let log = File::create(work.join("scene.log")).unwrap();

    let mut command = Command::new("systemd-run");
    command
        .args(["--user", "--scope", "--quiet", "--collect", "--unit", &unit])
        .args(["-p", "MemoryMax=900M", "-p", "MemorySwapMax=0", "--", "env"]);
    for forgotten in FORGOTTEN {
        command.args(["-u", forgotten]);
    }
    let sounds = work.join("out").join(SOUNDS);
    for (name, value) in [
        (WORK, work.as_path()),
        ("HOME", &work.join("home")),
        ("XDG_RUNTIME_DIR", &runtime),
        ("XAUTHORITY", &runtime.join(KEY)),
        ("XDG_CONFIG_DIRS", &work.join("system")),
        ("GSETTINGS_BACKEND", Path::new("memory")),
        ("SHELL_BACKGROUND_IMAGE", Path::new(WALLPAPER)),
        ("LANG", Path::new("fr_FR.UTF-8")),
        ("PACHA_LANGUAGE", Path::new("fr")),
        ("PACHA_SOUND_PLAYER", Path::new(PLAYER)),
        ("PACHA_TEST_SOUNDS", &sounds),
    ] {
        command.arg(format!("{name}={}", value.display()));
    }
    let status = command
        .args(["nice", "-n", "10", "timeout", "--kill-after=5"])
        .args([&seconds.to_string(), "dbus-run-session", "--"])
        .arg(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture", name])
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .status()
        .expect("systemd-run");
    let scope = format!("{unit}.scope");
    let _ = Command::new("systemctl")
        .args(["--user", "--quiet", "stop", &scope])
        .stderr(File::create(work.join("scope.log")).unwrap())
        .status();
    clear(&runtime);
    let report = fs::read_to_string(work.join(REPORT)).unwrap_or_default();
    println!("\n{name}\n{report}");
    assert!(
        status.success(),
        "{name} failed, look in {}",
        work.display()
    );
    if env::var_os(KEEP).is_none() {
        fs::remove_dir_all(&work).unwrap();
    }
}

fn clear(runtime: &Path) {
    let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let mounts = mounts.lines().filter_map(|line| line.split(' ').nth(4));
    for mount in mounts.filter(|mount| Path::new(mount).starts_with(runtime)) {
        let _ = Command::new("fusermount3").args(["-uz", mount]).status();
    }
    let _ = fs::remove_dir_all(runtime);
}

fn start_the_shell(work: &Path, screens: &[&str]) -> (Shell, String) {
    let log = work.join("shell.log");
    let output = File::create(&log).unwrap();
    let mut command = Command::new("gnome-shell");
    command
        .args(["--headless", "--wayland", "--unsafe-mode"])
        .args(["--force-animations", "--wayland-display", "pacha-desktop"])
        .stderr(output.try_clone().unwrap())
        .stdout(output);
    for screen in screens {
        command.args(["--virtual-monitor", screen]);
    }
    let shell = Shell(command.spawn().expect("GNOME Shell"));
    let mut display = None;
    let started = wait(20_000, || {
        let said = fs::read_to_string(&log).unwrap_or_default();
        let line = said.split_once(DISPLAY_LINE);
        display = line.and_then(|(_, rest)| Some(rest.split([' ', ',', '\n']).next()?.to_owned()));
        display.is_some() && find_the_key()
    });
    assert!(started, "GNOME Shell does not open its X display");
    (shell, display.unwrap())
}

fn find_the_key() -> bool {
    let key = PathBuf::from(env::var_os("XAUTHORITY").unwrap());
    let files = fs::read_dir(key.parent().unwrap()).unwrap().flatten();
    let is_key = |file: &fs::DirEntry| {
        let name = file.file_name();
        name.to_string_lossy().starts_with(KEY_OF_THE_SHELL)
    };
    let mut found = files.filter(is_key);
    found
        .next()
        .is_some_and(|file| symlink(file.path(), &key).is_ok())
}

fn leave_the_overview() {
    let mut bus = Bus::open();
    let which = [SHELL.name, "OverviewActive"];
    let shown = |bus: &mut Bus| {
        let found = bus.call(SHELL, "Get", "ss", &json!(which));
        found.is_ok_and(|found| found[0] == true)
    };
    wait(5000, || shown(&mut bus));
    let off = json!([which[0], which[1], ["b", false]]);
    let left = bus.call(SHELL, "Set", "ssv", &off);
    left.expect("the Shell leaves its overview");
    assert!(wait(5000, || !shown(&mut bus)), "still in the overview");
    pause(500);
}

fn inside(work: &Path, screens: &[&str], play: impl FnOnce(&Scene)) {
    let home = env::var_os("HOME").map(PathBuf::from);
    assert_eq!(
        home,
        Some(work.join("home")),
        "{WORK} is for the bench only"
    );
    let (shell, display) = start_the_shell(work, screens);
    leave_the_overview();
    let scene = Scene::new(work, display, shell.0.id());
    let played = catch_unwind(AssertUnwindSafe(|| play(&scene)));
    if let Err(reason) = &played {
        let text = reason.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| reason.downcast_ref::<&str>().copied());
        scene.check("the scene goes to its end", false, text);
        scene.picture("failure");
    }
    assert!(scene.end(), "a check failed");
}
