#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pacha_core::js::JSON_DEPTH;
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

    fn events_written(&self, count: usize) -> Vec<Value> {
        let start = Instant::now();
        loop {
            let mut found: Vec<(PathBuf, Value)> = std::fs::read_dir(self.events())
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "json")
                })
                .filter_map(|path| {
                    Some((
                        path.clone(),
                        serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?,
                    ))
                })
                .collect();
            if found.len() >= count || start.elapsed() > Duration::from_secs(5) {
                found.sort_by(|a, b| a.0.cmp(&b.0));
                return found.into_iter().map(|(_, event)| event).collect();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn event_texts(&self) -> Vec<String> {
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

#[test]
fn the_hook_prints_the_decision_written_for_its_request() {
    let home = Home::new();
    let _lock = home.hold();
    let child = home.hook(20000, &permission());
    let events = home.events_written(1);
    let id = events[0]["pacha_request"]
        .as_str()
        .expect("a tagged request")
        .to_string();
    assert_eq!(events[0]["tool_input"]["command"], "git push");
    pacha_desk::request::write_reply(&home.runtime(), &id, &json!({"decision": "allow"})).unwrap();
    let printed: Value = serde_json::from_str(output(child).trim()).expect("a JSON decision");
    assert_eq!(
        printed,
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    );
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
    let child = home.hook(300, &permission());
    assert_eq!(output(child), "");
    let events = home.events_written(2);
    assert_eq!(events.len(), 2, "{events:?}");
    let id = events
        .iter()
        .find(|event| event["hook_event_name"] == "PermissionRequest")
        .unwrap()["pacha_request"]
        .clone();
    let end = events
        .iter()
        .find(|event| event["hook_event_name"] == "RequestEnd")
        .expect("a RequestEnd");
    assert_eq!(end["pacha_request"], id);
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
    let child = home.hook(300, &permission_as_deep_as(JSON_DEPTH));
    assert_eq!(output(child), "");
    let texts = home.event_texts();
    assert_eq!(texts.len(), 2, "the request, then its end");
    let tag = "{\"pacha_request\":\"";
    let request = texts
        .iter()
        .find(|text| text.starts_with(tag))
        .expect("the request is tagged");
    let id = request[tag.len()..].split('"').next().unwrap();
    let end: Value = texts
        .iter()
        .find(|text| !text.starts_with(tag))
        .and_then(|text| serde_json::from_str(text).ok())
        .expect("a flat RequestEnd");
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
