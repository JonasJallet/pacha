use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::common::{Scratch, alone, layout, quiet_desk};
#[cfg(unix)]
use super::common::{mode, set_mode};
use pacha_core::engine::ReplyBody;
use pacha_core::host::{Hookup, Host, HostError, Level, WatchId, Wiring};
use pacha_core::time::Millis;
use pacha_desk::clock;
use pacha_desk::desk::{hook_up, log_line};
#[cfg(unix)]
use pacha_desk::files::{private_folder, trusted, write_text};
#[cfg(unix)]
use pacha_desk::request::write_reply;
use pacha_desk::setup::{self, Setup};

fn instants() -> [Millis; 3] {
    let now = clock::now();
    let half_year = Millis(183 * 24 * 60 * 60 * 1000);
    [now, now - half_year, now + half_year]
}

#[test]
fn replies_are_written_where_the_hook_waits_and_bad_ids_are_refused() {
    let scratch = Scratch::new();
    let runtime = layout(&scratch).runtime;
    let folder = runtime.to_string_lossy().into_owned();
    let mut desk = quiet_desk();
    assert_eq!(
        desk.reply(&folder, &"../x".into(), &ReplyBody::Allow),
        Err(HostError("invalid request id: \"../x\"".into()))
    );
    assert!(
        std::fs::read_dir(&scratch.0).unwrap().next().is_none(),
        "a refused id writes nothing, not even the requests folder"
    );
    desk.reply(&folder, &"r1-2".into(), &ReplyBody::Allow)
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(runtime.join("requests").join("r1-2.json")).unwrap(),
        r#"{"decision":"allow"}"#
    );
}

#[test]
fn unwatching_twice_is_harmless() {
    let _alone = alone();
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let folder = scratch.path("events");
    std::fs::create_dir_all(&folder).unwrap();
    let watch = desk.watch(&folder).unwrap();
    desk.unwatch(watch);
    desk.unwatch(watch);
    desk.unwatch(WatchId(watch.0 + 1));
    desk.unwatch(WatchId(u64::MAX));
    assert_eq!(desk.watch_count(), 0);
}

#[test]
fn the_desk_reads_the_wiring_of_the_settings_it_is_given() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    let claude = scratch.0.join("claude");
    let settings = claude.join("settings.json");
    let path = settings.to_string_lossy().into_owned();
    assert_eq!(desk.setup_status(&path).unwrap(), Wiring::Absent);
    std::fs::create_dir_all(&claude).unwrap();
    assert_eq!(desk.setup_status(&path).unwrap(), Wiring::Unhooked);
    let mut setup = Setup {
        exe: scratch.0.join("bin").join("pacha"),
        settings,
        config: scratch.0.join("config"),
        windows: false,
    };
    std::fs::create_dir_all(scratch.0.join("bin")).unwrap();
    std::fs::write(&setup.exe, "program").unwrap();
    setup::install(&setup, false).unwrap();
    assert_eq!(desk.setup_status(&path).unwrap(), Wiring::Hooked);
    std::fs::remove_file(&setup.exe).unwrap();
    assert_eq!(desk.setup_status(&path).unwrap(), Wiring::Outdated);
    setup.exe = PathBuf::from("pacha");
    setup::install(&setup, false).unwrap();
    assert_eq!(desk.setup_status(&path).unwrap(), Wiring::Hooked);
}

#[test]
fn the_real_desk_hooks_up_through_setup() {
    let scratch = Scratch::new();
    let mut desk = quiet_desk();
    assert!(desk.has_setup());
    let nowhere = scratch.0.join("nowhere");
    let hookup = desk
        .hookup(
            &scratch.path("nowhere/settings.json"),
            &scratch.path("config"),
        )
        .unwrap();
    assert_eq!(
        hookup,
        Hookup {
            ok: false,
            message: format!("no Claude Code folder ({})", nowhere.display()),
        }
    );
    assert!(!nowhere.exists(), "nothing is created");
}

#[test]
fn a_program_that_is_gone_is_not_hooked_up() {
    let scratch = Scratch::new();
    let claude = scratch.0.join("claude");
    std::fs::create_dir_all(&claude).unwrap();
    let settings = claude.join("settings.json");
    std::fs::write(&settings, "{}").unwrap();
    let gone = std::path::Path::new("/usr/nowhere/pacha");
    let hookup = hook_up(
        gone,
        &scratch.0.join("installed/pacha"),
        &settings,
        &scratch.0.join("config"),
    );
    assert_eq!(
        hookup,
        Hookup {
            ok: false,
            message: format!(
                "the program is no longer there ({}): restart the cat, then try again",
                gone.display()
            ),
        }
    );
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{}");
}

#[test]
fn the_local_offset_is_a_real_time_zone() {
    let desk = quiet_desk();
    for at in instants() {
        let offset = desk.utc_offset(at);
        assert!(
            offset.abs() <= 14 * 60 && offset % 15 == 0,
            "{offset} minutes at {at:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_local_offset_is_the_system_s() {
    let desk = quiet_desk();
    for at in instants() {
        let seconds = at.0.div_euclid(1000).to_string();
        let mut date = std::process::Command::new("date");
        if cfg!(target_os = "linux") {
            date.arg("-d").arg(format!("@{seconds}"));
        } else {
            date.arg("-r").arg(&seconds);
        }
        let output = date.arg("+%z").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let zone = text.trim();
        let hours: i32 = zone[1..3].parse().unwrap();
        let minutes: i32 = zone[3..5].parse().unwrap();
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        assert_eq!(
            desk.utc_offset(at),
            sign * (hours * 60 + minutes),
            "date says {zone} at {seconds}"
        );
    }
}

#[test]
fn the_desk_time_is_epoch_milliseconds() {
    let wall = || {
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        i64::try_from(elapsed.as_millis()).unwrap()
    };
    let before = wall();
    let now = clock::now();
    let after = wall();
    assert!(
        before <= now.0 && now.0 <= after,
        "{before} <= {now:?} <= {after}"
    );
}

#[test]
fn log_lines_name_their_level() {
    assert_eq!(log_line(Level::Warn, "x"), "[pacha] warn: x");
    assert_eq!(log_line(Level::Info, "x"), "[pacha] info: x");
    assert_eq!(log_line(Level::Error, "x"), "[pacha] error: x");
}

#[cfg(unix)]
#[test]
fn a_written_file_is_for_its_owner_only() {
    let scratch = Scratch::new();
    let file = scratch.path("note");
    write_text(&file, "new").unwrap();
    assert_eq!(mode(&file), 0o600, "a new file");
    set_mode(&file, 0o644);
    write_text(&file, "again").unwrap();
    assert_eq!(mode(&file), 0o600, "a file that was open");
}

#[cfg(unix)]
#[test]
fn a_link_left_at_the_temporary_name_is_not_followed() {
    let scratch = Scratch::new();
    let victim = scratch.path("victim");
    let path = scratch.path("note");
    std::fs::write(&victim, "kept").unwrap();
    std::os::unix::fs::symlink(&victim, format!("{path}.{}.tmp", std::process::id())).unwrap();
    write_text(&path, "new").unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept");
    assert!(std::fs::symlink_metadata(&path).unwrap().is_file());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
}

#[cfg(unix)]
#[test]
fn a_link_that_cannot_be_removed_is_not_followed_either() {
    let scratch = Scratch::new();
    let victim = scratch.path("victim");
    let closed = scratch.0.join("closed");
    std::fs::write(&victim, "kept").unwrap();
    std::fs::create_dir(&closed).unwrap();
    let path = closed.join("note").to_string_lossy().into_owned();
    std::os::unix::fs::symlink(&victim, format!("{path}.{}.tmp", std::process::id())).unwrap();
    set_mode(&closed, 0o500);
    let _ = write_text(&path, "new");
    set_mode(&closed, 0o700);
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "kept");
}

#[cfg(unix)]
#[test]
fn a_reply_does_not_follow_an_exchange_folder_that_became_a_link() {
    let scratch = Scratch::new();
    let elsewhere = scratch.0.join("elsewhere");
    let run = scratch.0.join("run");
    std::fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &run).unwrap();
    write_reply(
        &run,
        &"r1-2".into(),
        &serde_json::json!({"decision": "allow"}),
    )
    .unwrap_err();
    assert!(std::fs::read_dir(&elsewhere).unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn a_private_folder_is_closed_whether_new_or_open() {
    let scratch = Scratch::new();
    let new = scratch.0.join("new");
    private_folder(&new).unwrap();
    assert_eq!(mode(&new), 0o700, "a new folder");
    for open in [0o777, 0o750] {
        set_mode(&new, open);
        private_folder(&new).unwrap();
        assert_eq!(mode(&new), 0o700, "a folder in {open:o}");
    }
    private_folder(&scratch.0.join("deep/new")).unwrap();
    assert_eq!(mode(scratch.0.join("deep")), 0o700, "a parent it created");
}

#[cfg(unix)]
#[test]
fn a_private_folder_that_is_a_link_or_a_file_is_refused() {
    let scratch = Scratch::new();
    let target = scratch.0.join("target");
    std::fs::create_dir(&target).unwrap();
    set_mode(&target, 0o755);
    let link = scratch.0.join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    private_folder(&link).unwrap_err();
    assert_eq!(mode(&target), 0o755);
    let dead = scratch.0.join("dead");
    std::os::unix::fs::symlink(scratch.0.join("nowhere"), &dead).unwrap();
    private_folder(&dead).unwrap_err();
    let file = scratch.0.join("file");
    std::fs::write(&file, "kept").unwrap();
    private_folder(&file).unwrap_err();
}

#[cfg(unix)]
#[test]
fn a_folder_that_anyone_could_replace_is_refused() {
    let scratch = Scratch::new();
    let parent = scratch.0.join("parent");
    let folder = parent.join("run");
    private_folder(&folder).unwrap();
    set_mode(&parent, 0o777);
    let refused = private_folder(&folder).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{}: ", parent.display())),
        "the folder to fix is named: {refused}"
    );
    for safe in [0o1777, 0o775] {
        set_mode(&parent, safe);
        assert!(private_folder(&folder).is_ok(), "a parent in {safe:o}");
    }
}

#[cfg(unix)]
#[test]
fn only_a_real_folder_of_this_user_is_trusted() {
    assert!(trusted(true, 7, 7));
    assert!(!trusted(false, 7, 7), "not a folder");
    assert!(!trusted(true, 0, 7), "another user's");
}
