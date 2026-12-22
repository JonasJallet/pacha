use crate::brain::{RUN_CAT, START, Scene, fresh};
use crate::conductor::{A, SETTINGS};
use pacha_core::brain::{Action, Input};
use pacha_core::js::{self, JSON_DEPTH};
use pacha_core::reader::{Hook, parse_hook};
use pacha_core::time::Millis;
use serde_json::{Value, json};

#[expect(
    clippy::unwrap_used,
    reason = "a thread that cannot start or a failed check inside it must fail the test"
)]
fn on_small_stack(run: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

fn permission_request(depth: usize) -> String {
    format!(
        r#"{{"hook_event_name": "PermissionRequest", "session_id": "{A}", "pacha_request": "r1", "tool_name": "mcp__files__write", "tool_input": {{"payload": {}}}}}"#,
        nested(depth - 2)
    )
}

fn with_deep_key(object: &str) -> String {
    let rest = object.trim_start().strip_prefix('{').unwrap_or_default();
    format!("{{\"deep\":{},{rest}", nested(JSON_DEPTH - 1))
}

#[test]
fn json_as_deep_as_the_bound_is_read_whole() {
    on_small_stack(|| {
        const { assert!(JSON_DEPTH >= 128) };
        let readers: [fn(&str) -> Option<Value>; 2] = [js::parse, js::parse_bounded];
        for read in readers {
            let deepest = read(&nested(JSON_DEPTH));
            assert!(deepest.as_ref().is_some_and(Value::is_array));
            drop(deepest);
            assert!(read(&nested(JSON_DEPTH + 1)).is_none());
            assert!(read(&"[".repeat(1 << 20)).is_none());
            let brackets = "[".repeat(10_000);
            assert_eq!(read(&format!("[\"{brackets}\"]")), Some(json!([brackets])));
            assert_eq!(read(r#"["\"[[["]"#), Some(json!(["\"[[["])));
        }
    });
}

#[test]
fn a_permission_request_as_deep_as_the_bound_is_read_and_described_whole() {
    on_small_stack(|| {
        let hook = parse_hook(&permission_request(JSON_DEPTH));
        let Some(Hook::Event(event)) = &hook else {
            panic!("not an event: {hook:?}");
        };
        assert!(!event.partial);
        assert_eq!(event.request_id.as_deref(), Some("r1"));
        let request = event.request.as_ref().unwrap();
        assert!(
            request
                .lines
                .iter()
                .any(|line| line.text.starts_with("payload: [["))
        );
        drop(hook);
        let Some(Hook::Event(deeper)) = parse_hook(&permission_request(JSON_DEPTH + 1)) else {
            panic!("not an event");
        };
        assert!(deeper.partial);
        assert_eq!(deeper.event, "PermissionRequest");
    });
}

#[test]
fn a_brain_fed_files_and_an_event_as_deep_as_the_bound_runs_on_a_small_stack() {
    on_small_stack(|| {
        let mut world = fresh();
        world.mkdir(&RUN_CAT.runtime);
        world.put_at(
            &format!("{}/settings.json", RUN_CAT.data),
            &with_deep_key(SETTINGS),
            Millis(0),
        );
        world.put(&RUN_CAT.user_settings, &with_deep_key(r#"{"height": 140}"#));
        world.put(&RUN_CAT.prefs, &with_deep_key(r#"{"quiet": false}"#));
        let names = json!({"version": 1, "names": {A: {"name": "Shop", "seenAt": START.0 - 1000}}});
        world.put(&RUN_CAT.names, &with_deep_key(&names.to_string()));
        world.put(
            &RUN_CAT.snapshot,
            &with_deep_key(r#"{"version": 1, "sessions": []}"#),
        );
        let mut scene = Scene::start(world);
        scene.advance(12_000);
        scene.drop_event("1.json", &permission_request(JSON_DEPTH));
        scene.advance(10_000);
        scene.send(Input::Action(Action::Sound { value: false }));
        scene.advance(10_000);
        assert_eq!(scene.calls("create").len(), 1);
        let described = scene.bubbles().iter().any(|bubble| {
            bubble["decision"]["lines"].as_array().is_some_and(|lines| {
                lines.iter().any(|line| {
                    line["text"]
                        .as_str()
                        .is_some_and(|text| text.starts_with("payload: [["))
                })
            })
        });
        assert!(described, "{:?}", scene.methods());
        let settings = scene.brain.settings().unwrap();
        assert!(settings.get("deep").is_some_and(Value::is_array));
        assert_eq!(settings.get("height").and_then(Value::as_f64), Some(140.0));
        let deep_key = format!("\"deep\":{}", nested(JSON_DEPTH - 1));
        let prefs = scene.world().text(&RUN_CAT.prefs).unwrap_or_default();
        assert!(prefs.contains(&deep_key), "{}", prefs.len());
        assert!(prefs.contains("\"sound\":false"));
        let snapshot = scene.world().text(&RUN_CAT.snapshot).unwrap_or_default();
        assert!(
            snapshot.contains(A) && !snapshot.contains("\"deep\""),
            "{snapshot}"
        );
        let probe = scene.probe();
        assert_eq!(probe["errors"], 0, "{:?}", scene.world().logs());
        scene.stop();
        assert_eq!(scene.stopped, 1);
        drop(scene);
    });
}
