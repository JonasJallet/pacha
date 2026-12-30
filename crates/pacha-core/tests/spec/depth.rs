use crate::brain::{RUN_CAT, START, Scene, fresh};
use crate::conductor::{A, B, SETTINGS, deliver};
use pacha_core::basics::{self, JSON_DEPTH};
use pacha_core::brain::{Action, Input};
use pacha_core::memory::Memory;
use pacha_core::reader::{Hook, ProcStat, ProcState, parse_hook};
use pacha_core::time::Millis;
use serde_json::{Value, json};

const NICKNAME: &str = "Moustache";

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

fn around(depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", "[".repeat(depth), "]".repeat(depth))
}

fn nested(depth: usize) -> String {
    around(depth, "")
}

fn permission_request(depth: usize) -> String {
    format!(
        r#"{{"hook_event_name": "PermissionRequest", "session_id": "{A}", "pacha_request": "r1", "tool_name": "mcp__files__write", "tool_input": {{"payload": {}}}}}"#,
        nested(depth - 2)
    )
}

fn question_request(depth: usize, question: &str) -> String {
    format!(
        r#"{{"hook_event_name": "PermissionRequest", "session_id": "{A}", "pacha_request": "r2", "tool_name": "AskUserQuestion", "tool_input": {{"questions": [{{"question": {question}, "multiSelect": false, "options": [{{"label": "Yes deep", "preview": {}}}, {{"label": "No"}}]}}]}}}}"#,
        around(depth - 6, r#""deep""#)
    )
}

fn deep_question(depth: usize) -> String {
    question_request(depth, &around(depth - 4, r#""Deep?""#))
}

fn registry_record(depth: usize) -> String {
    format!(
        r#"{{"pid": 101, "sessionId": "{A}", "cwd": "/home/demo/Dev/shop", "name": "shop-101", "nameSource": "derived", "status": "idle", "waitingFor": null, "statusUpdatedAt": {}, "procStart": {}, "kind": "interactive"}}"#,
        START.0 - 1000,
        around(depth - 1, r#""1000""#)
    )
}

fn personal_language(depth: usize) -> String {
    format!(
        r#"{{"phrases": {{"polite": {{"ask.other": ["Deep ask?", {}]}}}}}}"#,
        nested(depth - 4)
    )
}

fn with_deep_key(object: &str) -> String {
    let rest = object.trim_start().strip_prefix('{').unwrap_or_default();
    format!("{{\"deep\":{},{rest}", nested(JSON_DEPTH - 1))
}

fn deep_world() -> Memory {
    let mut world = fresh();
    world.mkdir(&RUN_CAT.runtime);
    world.mkdir(&RUN_CAT.registry);
    world.put_at(
        &format!("{}/settings.json", RUN_CAT.data),
        &with_deep_key(SETTINGS),
        Millis(0),
    );
    world.put(&RUN_CAT.user_settings, &with_deep_key(r#"{"height": 140}"#));
    world.put(
        &RUN_CAT.prefs,
        &with_deep_key(r#"{"quiet": false, "language": "fr"}"#),
    );
    world.put(
        &format!("{}/language-fr.json", RUN_CAT.config),
        &personal_language(JSON_DEPTH),
    );
    let status = json!({"session_id": A, "context_window": {"used_percentage": 42}});
    world.put(
        &format!("{}/{A}.json", RUN_CAT.status),
        &with_deep_key(&status.to_string()),
    );
    let names = json!({"version": 1, "names": {A: {"name": NICKNAME, "seenAt": START.0 - 1000}}});
    world.put(&RUN_CAT.names, &with_deep_key(&names.to_string()));
    let saved = json!({"version": 1, "sessions": [{
        "id": B, "state": "done", "since": START.0 - 60_000, "cwd": "/home/demo/Dev/garden",
        "derivedName": "garden", "lastEventAt": START.0 - 60_000
    }]});
    world.put(&RUN_CAT.snapshot, &with_deep_key(&saved.to_string()));
    world.put(
        &format!("{}/101.json", RUN_CAT.registry),
        &registry_record(JSON_DEPTH),
    );
    world.set_process(
        101,
        Some(ProcStat {
            state: ProcState::Running,
            start_time: "1000".to_owned(),
            ppid: None,
        }),
    );
    world
}

fn live_run(scene: &mut Scene) {
    scene.advance(12_000);
    scene.drop_event("1.json", &permission_request(JSON_DEPTH));
    scene.advance(10_000);
    scene.drop_event("2.json", &deep_question(JSON_DEPTH));
    scene.advance(10_000);
    scene.drop_event("3.json", &question_request(JSON_DEPTH, r#""Deep?""#));
    scene.advance(10_000);
    scene.send(Input::Action(Action::Sound { value: false }));
    scene.send(Input::Action(Action::MenuOpened));
    scene.advance(10_000);
    let reloaded = with_deep_key(r#"{"height": 150}"#);
    scene
        .brain
        .host_mut()
        .drop_file(&RUN_CAT.config, "settings.json", &reloaded);
    deliver(&mut scene.brain);
    scene.advance(10_000);
}

fn shows_bubble(scene: &Scene, wanted: impl Fn(&Value) -> bool) -> bool {
    scene.bubbles().into_iter().any(wanted)
}

fn session_line<'a>(scene: &'a Scene, id: &str) -> Option<&'a Value> {
    scene.last("update")?["sessions"]
        .as_array()?
        .iter()
        .find(|line| line["id"] == id)
}

#[test]
fn json_is_read_down_to_six_hundred_levels() {
    on_small_stack(|| {
        assert!(basics::parse(&nested(600)).is_some());
        assert!(basics::parse(&nested(601)).is_none());
    });
}

#[test]
fn json_as_deep_as_the_bound_is_read_whole() {
    on_small_stack(|| {
        let readers: [fn(&str) -> Option<Value>; 2] = [basics::parse, basics::parse_bounded];
        for read in readers {
            let deepest = read(&nested(JSON_DEPTH));
            assert!(deepest.as_ref().is_some_and(Value::is_array));
            drop(deepest);
            assert!(read(&nested(JSON_DEPTH + 1)).is_none());
            assert!(read(&"[".repeat(1 << 20)).is_none());
            let brackets = "[".repeat(10_000);
            assert_eq!(read(&format!("[\"{brackets}\"]")), Some(json!([brackets])));
            assert_eq!(read(r#"["\"[[["]"#), Some(json!(["\"[[["])));
            assert!(read(&format!(r#"["\\",{}]"#, nested(JSON_DEPTH))).is_none());
            let at_the_bound = read(&format!(r#"["\\",{}]"#, nested(JSON_DEPTH - 1)));
            assert_eq!(
                at_the_bound.as_ref().and_then(|value| value.get(0)),
                Some(&json!("\\"))
            );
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
        assert_eq!(event.request_id, Some("r1".into()));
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
fn a_question_as_deep_as_the_bound_is_read_whole_and_has_no_buttons() {
    on_small_stack(|| {
        let Some(Hook::Event(event)) = parse_hook(&deep_question(JSON_DEPTH)) else {
            panic!("not an event");
        };
        assert!(!event.partial);
        let request = event.request.as_ref().unwrap();
        assert_eq!(request.questions[0].question, "Deep?");
        assert_eq!(request.questions[0].labels, []);
        for start in ["question: [[", "Yes deep.preview: [["] {
            let mut lines = request.lines.iter();
            assert!(lines.any(|line| line.text.starts_with(start)), "{start}");
        }
        let Some(Hook::Event(deeper)) = parse_hook(&deep_question(JSON_DEPTH + 1)) else {
            panic!("not an event");
        };
        assert!(deeper.partial);
    });
}

fn has_a_line(bubble: &Value, start: &str) -> bool {
    let lines = bubble.pointer("/decision/lines").and_then(Value::as_array);
    lines.is_some_and(|lines| {
        lines.iter().any(|line| {
            line["text"]
                .as_str()
                .is_some_and(|text| text.starts_with(start))
        })
    })
}

fn assert_requests_described(scene: &Scene) {
    let described = shows_bubble(scene, |bubble| has_a_line(bubble, "payload: [["));
    assert!(described, "{:?}", scene.methods());
    let asked = shows_bubble(scene, |bubble| {
        let choices = json!([
            {"shown": "Yes deep", "sent": "Yes deep"}, {"shown": "No", "sent": "No"},
        ]);
        bubble.pointer("/decision/choices") == Some(&choices)
            && has_a_line(bubble, "Yes deep.preview: [[")
            && bubble["lines"]
                .as_array()
                .is_some_and(|lines| lines.iter().any(|line| line == "Deep?"))
    });
    assert!(asked, "{:?}", scene.bubbles());
    let worded = shows_bubble(scene, |bubble| {
        bubble["lines"]
            .as_array()
            .is_some_and(|lines| lines.iter().any(|line| line == "Deep ask?"))
    });
    assert!(worded, "{:?}", scene.bubbles());
}

fn assert_settings_read_and_reloaded(scene: &Scene) {
    let height =
        |settings: Option<&Value>| settings.and_then(|settings| settings["height"].as_f64());
    assert_eq!(
        height(
            scene
                .calls("create")
                .first()
                .map(|create| &create["settings"])
        ),
        Some(140.0)
    );
    assert_eq!(height(scene.last("applySettings")), Some(150.0));
    let settings = scene.brain.settings();
    assert!(
        settings
            .and_then(|settings| settings.get("deep"))
            .is_some_and(Value::is_array)
    );
    assert_eq!(
        settings
            .and_then(|settings| settings.get("height"))
            .and_then(Value::as_f64),
        Some(150.0)
    );
}

fn assert_files_read(scene: &Scene) {
    let deep_key = format!("\"deep\":{}", nested(JSON_DEPTH - 1));
    let prefs = scene.world().text(&RUN_CAT.prefs).unwrap_or_default();
    assert!(prefs.contains(&deep_key), "{}", prefs.len());
    assert!(prefs.contains("\"sound\":false"));
    let line = |id: &str, key: &str| session_line(scene, id).map(|line| line[key].clone());
    assert_eq!(line(A, "nickname"), Some(json!(NICKNAME)));
    assert_eq!(line(B, "name"), Some(json!("garden")));
    assert_eq!(line(A, "contextPct"), Some(json!(42)));
    let snapshot = scene.world().text(&RUN_CAT.snapshot).unwrap_or_default();
    assert!(snapshot.contains(B) && !snapshot.contains("\"deep\""));
    assert!(snapshot.contains(r#""procStart":"1000""#), "{snapshot}");
}

#[test]
fn a_brain_fed_files_and_an_event_as_deep_as_the_bound_runs_on_a_small_stack() {
    on_small_stack(|| {
        let mut scene = Scene::start(deep_world());
        live_run(&mut scene);
        assert_eq!(scene.calls("create").len(), 1);
        assert_requests_described(&scene);
        assert_settings_read_and_reloaded(&scene);
        assert_files_read(&scene);
        let probe = scene.probe();
        assert_eq!(probe["errors"], 0, "{:?}", scene.world().logs());
        scene.stop();
        assert_eq!(scene.stopped, 1);
        drop(scene);
    });
}
