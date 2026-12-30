#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_core::basics::JSON_DEPTH;
use pacha_desk::paths::Paths;
use serde_json::{Value, json};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let root = std::env::temp_dir().join(format!(
            "pacha-hook-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&root);
        let home = Home(root);
        std::fs::create_dir_all(home.events()).unwrap();
        std::fs::create_dir_all(home.state()).unwrap();
        home
    }

    fn environment(&self) -> [(&'static str, PathBuf); 7] {
        [
            ("HOME", self.0.clone()),
            ("USERPROFILE", self.0.clone()),
            ("XDG_RUNTIME_DIR", self.0.join("run")),
            ("XDG_STATE_HOME", self.0.join("state")),
            ("XDG_CONFIG_HOME", self.0.join("config")),
            ("XDG_CACHE_HOME", self.0.join("cache")),
            ("CLAUDE_CONFIG_DIR", self.0.join("claude")),
        ]
    }

    fn paths(&self) -> Paths {
        let environment = self.environment();
        Paths::from_env(&self.0, |name| {
            environment
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string_lossy().into_owned())
        })
    }

    fn runtime(&self) -> PathBuf {
        self.paths().runtime
    }

    fn events(&self) -> PathBuf {
        self.runtime().join("events")
    }

    fn state(&self) -> PathBuf {
        self.paths().state
    }

    fn hold(&self) -> std::fs::File {
        let lock = std::fs::File::create(self.state().join("pacha.lock")).unwrap();
        lock.try_lock().unwrap();
        lock
    }

    fn hook(&self, wait_ms: u64, payload: &Value) -> Child {
        self.run(&["hook", "--wait"], wait_ms, payload)
    }

    fn run(&self, args: &[&str], wait_ms: u64, payload: &Value) -> Child {
        let mut child = Command::new(env!("CARGO_BIN_EXE_pacha"))
            .args(args)
            .envs(self.environment())
            .env("PACHA_REQUEST_WAIT_MS", wait_ms.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload.to_string().as_bytes())
            .unwrap();
        child
    }

    fn event_files(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(self.events())
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect();
        paths.sort();
        paths
    }

    fn events_written(&self, count: usize) -> Vec<Value> {
        let start = Instant::now();
        loop {
            let found: Vec<Value> = self
                .event_files()
                .iter()
                .filter_map(|path| serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok())
                .collect();
            if found.len() >= count || start.elapsed() > Duration::from_secs(5) {
                return found;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn event_texts(&self) -> Vec<String> {
        self.event_files()
            .iter()
            .map(|path| std::fs::read_to_string(path).unwrap())
            .collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn permission() -> Value {
    json!({"session_id": "aaaaaaaa-0000-4000-8000-000000000001", "cwd": "/tmp", "hook_event_name": "PermissionRequest",
        "tool_name": "Bash", "tool_input": {"command": "git push"}})
}

fn permission_as_deep_as(depth: usize) -> Value {
    let mut payload = json!([]);
    for _ in 3..depth {
        payload = json!([payload]);
    }
    json!({"session_id": "aaaaaaaa-0000-4000-8000-000000000001", "cwd": "/tmp", "hook_event_name": "PermissionRequest",
        "tool_name": "mcp__files__write", "tool_input": {"payload": payload}})
}

fn output(child: Child) -> String {
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

#[cfg(unix)]
fn mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn allow_the_request(home: &Home) -> Value {
    let request = home.events_written(1).remove(0);
    let id = request
        .get("pacha_request")
        .and_then(Value::as_str)
        .unwrap();
    pacha_desk::request::write_reply(&home.runtime(), &id.into(), &json!({"decision": "allow"}))
        .unwrap();
    request
}

#[test]
fn the_hook_prints_the_decision_written_for_its_request() {
    let home = Home::new();
    let _lock = home.hold();
    let child = home.hook(20000, &permission());
    let request = allow_the_request(&home);
    assert_eq!(request["tool_input"]["command"], "git push");
    let printed: Value = serde_json::from_str(output(child).trim()).expect("a JSON decision");
    assert_eq!(
        printed,
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    );
}

#[test]
fn the_hook_leaves_quietly_when_nobody_reads_its_answer() {
    let home = Home::new();
    let _lock = home.hold();
    let mut child = home.hook(20000, &permission());
    drop(child.stdout.take());
    allow_the_request(&home);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    assert_eq!(home.event_files().len(), 1, "no RequestEnd after an answer");
}

#[test]
fn the_hook_returns_at_once_when_the_cat_is_not_running() {
    let home = Home::new();
    let start = Instant::now();
    let child = home.hook(20000, &permission());
    assert_eq!(output(child), "");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    let kept = usize::from(home.paths().volatile);
    let events = home.events_written(kept);
    assert_eq!(
        events.len(),
        kept,
        "a lasting folder keeps nothing while the cat is away: {events:?}"
    );
    assert!(
        events
            .iter()
            .all(|event| event.get("pacha_request").is_none()),
        "{events:?}"
    );
}

#[test]
fn the_hook_leaves_a_request_end_event_when_nobody_answers() {
    let home = Home::new();
    let _lock = home.hold();
    let child = home.hook(3000, &permission());
    let request = home.events_written(1).remove(0);
    assert_eq!(request["hook_event_name"], "PermissionRequest");
    std::fs::remove_file(&home.event_files()[0]).unwrap();
    assert_eq!(output(child), "");
    let events = home.events_written(1);
    assert_eq!(events.len(), 1, "{events:?}");
    let end = &events[0];
    assert_eq!(end["hook_event_name"], "RequestEnd");
    assert!(end["pacha_request"].is_string());
    assert_eq!(end["pacha_request"], request["pacha_request"]);
    assert_eq!(end["session_id"], "aaaaaaaa-0000-4000-8000-000000000001");
}

#[test]
fn other_events_are_left_as_they_were() {
    let home = Home::new();
    let _lock = home.hold();
    let child = home.hook(
        20000,
        &json!({"session_id": "aaaaaaaa-0000-4000-8000-000000000001", "hook_event_name": "Stop"}),
    );
    assert_eq!(output(child), "");
    let events = home.events_written(1);
    assert!(events[0].get("pacha_request").is_none());
}

#[test]
fn a_plain_hook_never_waits_for_a_permission() {
    let home = Home::new();
    let _lock = home.hold();
    let start = Instant::now();
    let child = home.run(&["hook"], 20000, &permission());
    assert_eq!(output(child), "");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    let events = home.events_written(1);
    assert!(
        events[0].get("pacha_request").is_none(),
        "an old hookup keeps the bubble of today: {}",
        events[0]
    );
}

#[test]
fn the_hook_reads_its_input_before_leaving() {
    let home = Home::new();
    std::fs::remove_dir_all(home.events()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pacha"))
        .args(["hook", "--wait"])
        .envs(home.environment())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let big =
        json!({"session_id": "s", "hook_event_name": "PermissionRequest", "tool_name": "Write",
        "tool_input": {"file_path": "/tmp/a", "content": "x".repeat(1_000_000)}})
        .to_string();
    let written = child.stdin.take().unwrap().write_all(big.as_bytes());
    assert!(
        written.is_ok(),
        "Claude Code could write the whole event: {written:?}"
    );
    assert_eq!(output(child), "");
}

#[test]
fn a_permission_request_as_deep_as_the_core_reads_waits_for_its_card() {
    let home = Home::new();
    let _lock = home.hold();
    let child = home.hook(3000, &permission_as_deep_as(JSON_DEPTH));
    let start = Instant::now();
    while home.event_files().is_empty() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let request = home.event_texts().remove(0);
    let tag = "{\"pacha_request\":\"";
    assert!(request.starts_with(tag), "the request is tagged");
    let id = request[tag.len()..].split('"').next().unwrap();
    assert_eq!(output(child), "");
    let texts = home.event_texts();
    assert_eq!(texts.len(), 1, "the end alone, the request was not read");
    let end: Value = serde_json::from_str(&texts[0]).expect("a flat RequestEnd");
    assert_eq!(end["hook_event_name"], "RequestEnd");
    assert_eq!(end["pacha_request"], id);

    let deeper = Home::new();
    let _held = deeper.hold();
    let child = deeper.hook(300, &permission_as_deep_as(JSON_DEPTH + 1));
    assert_eq!(output(child), "");
    let texts = deeper.event_texts();
    assert_eq!(texts.len(), 1, "left as it came, without waiting");
    assert!(!texts[0].contains("pacha_request"));
}

#[test]
fn the_hook_never_waits_for_a_request_without_a_session() {
    for session in [json!(null), json!(""), json!(5)] {
        let home = Home::new();
        let _lock = home.hold();
        let start = Instant::now();
        let mut payload = permission();
        payload["session_id"] = session.clone();
        assert_eq!(output(home.hook(20000, &payload)), "");
        assert!(start.elapsed() < Duration::from_secs(2), "{session}");
        assert!(
            !home.event_texts()[0].contains("pacha_request"),
            "{session}"
        );
    }
}

#[test]
fn the_hook_leaves_when_another_cat_takes_over() {
    let home = Home::new();
    let lock = home.hold();
    let start = Instant::now();
    let child = home.hook(20000, &permission());
    home.events_written(1);
    lock.set_modified(std::time::SystemTime::now() + Duration::from_secs(5))
        .unwrap();
    assert_eq!(output(child), "");
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    let left = home.events_written(1);
    assert_eq!(left.len(), 1, "the request nobody read is gone: {left:?}");
    assert_eq!(left[0]["hook_event_name"], "RequestEnd");
}

#[test]
fn the_hook_leaves_without_a_word_when_the_cat_stops() {
    let home = Home::new();
    let lock = home.hold();
    let start = Instant::now();
    let child = home.hook(20000, &permission());
    home.events_written(1);
    drop(lock);
    assert_eq!(output(child), "");
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(
        std::fs::read_dir(home.events()).unwrap().count(),
        0,
        "nothing of the request is left, and nobody to tell"
    );
}

#[cfg(unix)]
#[test]
fn an_exchange_folder_that_is_a_link_gets_nothing() {
    for name in ["pacha", "events", "requests", "status"] {
        let home = Home::new();
        let _lock = home.hold();
        let folder = match name {
            "pacha" => home.runtime(),
            inside => home.runtime().join(inside),
        };
        let elsewhere = home.0.join("elsewhere");
        std::fs::create_dir_all(home.runtime().join("status")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::rename(&folder, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
        let start = Instant::now();
        assert_eq!(output(home.hook(20000, &permission())), "", "{name}");
        assert!(start.elapsed() < Duration::from_secs(2), "{name}");
        assert_eq!(home.event_files(), Vec::<PathBuf>::new(), "{name}");
        let id = "aaaaaaaa-0000-4000-8000-000000000001";
        output(home.run(&["statusline"], 0, &json!({"session_id": id})));
        let kept = home.runtime().join("status").join(format!("{id}.json"));
        assert!(!kept.exists(), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn a_full_exchange_is_noted_without_following_a_link() {
    let home = Home::new();
    let _lock = home.hold();
    for index in 0..300 {
        std::fs::write(home.events().join(format!("{index}.json")), "{}").unwrap();
    }
    let mine = home.0.join("mine");
    std::fs::write(&mine, "mine").unwrap();
    let overflow = home.runtime().join("overflow");
    std::os::unix::fs::symlink(&mine, &overflow).unwrap();
    assert_eq!(output(home.hook(20000, &permission())), "");
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine");
    assert!(std::fs::symlink_metadata(&overflow).unwrap().is_file());
    assert_eq!(home.event_files().len(), 300);
}

#[cfg(unix)]
fn script_runs(home: &Home, status: &Value, back: &str) -> usize {
    let config = home.paths().config;
    let count = home.0.join("count");
    let script = format!(
        "echo x >> '{count}'; n=$(wc -l < '{count}'); [ $n -lt 5 ] && echo '{back}' | '{exe}' statusline; true",
        count = count.display(),
        exe = env!("CARGO_BIN_EXE_pacha"),
    );
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("statusline-original"), script).unwrap();
    output(home.run(&["statusline"], 0, status));
    std::fs::read_to_string(&count).unwrap().lines().count()
}

#[cfg(unix)]
#[test]
fn a_status_line_that_goes_from_one_session_to_another_runs_twice() {
    let status = json!({"session_id": "aaaaaaaa-0"});
    let other = r#"{"session_id": "aaaaaaaa-'$((n % 2))'"}"#;
    assert_eq!(script_runs(&Home::new(), &status, other), 2);
}

#[cfg(unix)]
#[test]
fn a_status_line_that_calls_the_cat_back_runs_once() {
    let home = Home::new();
    let _lock = home.hold();
    let id = "aaaaaaaa-0000-4000-8000-000000000001";
    let kept = home.runtime().join("status");
    std::fs::create_dir_all(&kept).unwrap();
    let status = json!({"session_id": id, "context_window": {"used_percentage": 42}});
    let less = json!({"session_id": id}).to_string();
    assert_eq!(script_runs(&home, &status, &less), 1);
    let kept = std::fs::read_to_string(kept.join(format!("{id}.json"))).unwrap();
    assert_eq!(kept, status.to_string());
}

#[cfg(unix)]
#[test]
fn the_hook_never_waits_for_an_event_it_cannot_write() {
    let home = Home::new();
    let _lock = home.hold();
    set_mode(&home.events(), 0o500);
    if std::fs::write(home.events().join("probe"), "").is_ok() {
        return;
    }
    let start = Instant::now();
    assert_eq!(output(home.hook(20000, &permission())), "");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn an_open_exchange_folder_is_closed_before_anything_is_written() {
    let home = Home::new();
    let _lock = home.hold();
    set_mode(&home.events(), 0o777);
    set_mode(&home.runtime(), 0o777);
    let stop =
        json!({"session_id": "aaaaaaaa-0000-4000-8000-000000000001", "hook_event_name": "Stop"});
    assert_eq!(output(home.hook(20000, &stop)), "");
    assert_eq!(mode(&home.runtime()), 0o700);
    assert_eq!(mode(&home.events()), 0o700);
    assert_eq!(home.event_files().len(), 1);
}

#[test]
fn no_detail_of_a_request_is_kept_while_the_cat_is_away() {
    let home = Home::new();
    assert_eq!(output(home.hook(20000, &permission())), "");
    let texts = home.event_texts();
    assert_eq!(texts.len(), usize::from(home.paths().volatile));
    assert!(
        texts.iter().all(|text| !text.contains("git push")),
        "{texts:?}"
    );
}

#[test]
fn a_status_line_before_the_first_start_creates_nothing() {
    let home = Home::new();
    let _lock = home.hold();
    std::fs::remove_dir_all(home.runtime()).unwrap();
    let status = json!({"session_id": "aaaaaaaa-0000-4000-8000-000000000001"});
    output(home.run(&["statusline"], 0, &status));
    assert!(!home.runtime().exists());
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn an_uninstallation_leaves_the_start_at_login_of_the_package_alone() {
    let home = Home::new();
    let system = home.0.join("system");
    let entry = system.join("autostart").join("pacha.desktop");
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "[Desktop Entry]\nExec=/usr/bin/pacha\n").unwrap();
    let told = Command::new(env!("CARGO_BIN_EXE_pacha"))
        .arg("uninstall")
        .env_clear()
        .envs(home.environment())
        .env("XDG_DATA_HOME", home.0.join("data"))
        .env("XDG_CONFIG_DIRS", &system)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = String::from_utf8(told.stdout).unwrap();
    assert!(told.status.success(), "{said}");
    assert!(said.contains("goes away with the package"), "{said}");
    let personal = home.0.join("config").join("autostart");
    assert!(!personal.exists(), "nothing masks a later installation");
    assert!(entry.exists());
}
