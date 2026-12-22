use pacha_core::js::{self, JSON_DEPTH};
use pacha_core::reader::{Hook, parse_hook};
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
        r#"{{"hook_event_name": "PermissionRequest", "session_id": "aaaaaaaa-0000-4000-8000-000000000001", "pacha_request": "r1", "tool_name": "mcp__files__write", "tool_input": {{"payload": {}}}}}"#,
        nested(depth - 2)
    )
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
