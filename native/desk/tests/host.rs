#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use common::{Scratch, alone, layout, quiet_desk};
use pacha_core::engine::ReplyBody;
use pacha_core::host::{Hookup, Host, HostError, Level, WatchId, Wiring};
use pacha_core::time::Millis;
use pacha_desk::clock;
use pacha_desk::desk::log_line;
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
    desk.reply(&folder, "r1-2", &ReplyBody::Allow).unwrap();
    let requests = runtime.join("requests");
    assert_eq!(
        std::fs::read_to_string(requests.join("r1-2.json")).unwrap(),
        r#"{"decision":"allow"}"#
    );
    assert_eq!(
        desk.reply(&folder, "../x", &ReplyBody::Allow),
        Err(HostError("invalid request id: \"../x\"".into()))
    );
    assert_eq!(std::fs::read_dir(&requests).unwrap().count(), 1);
    assert!(!runtime.join("x.json").exists(), "nothing is written");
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
    let setup = Setup {
        exe: scratch.0.join("bin").join("pacha"),
        settings,
        config: scratch.0.join("config"),
        windows: false,
    };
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
