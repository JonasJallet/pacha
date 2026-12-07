#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a failed step fails the test"
)]
#![expect(
    clippy::cast_possible_truncation,
    reason = "the test values are small and whole"
)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pacha_lib::brain::{Brain, Host, join};
use serde_json::{Value, json};

#[derive(Default)]
struct Fake {
    now: f64,
    files: BTreeMap<String, (String, f64)>,
    folders: BTreeSet<String>,
    alarms: BTreeMap<u32, f64>,
    watches: BTreeMap<u32, String>,
    views: Vec<(String, Value)>,
    cat: Vec<Value>,
    logs: Vec<String>,
    stopped: usize,
    deaf: bool,
    wiring: &'static str,
    hookups: Vec<Vec<Value>>,
}

fn text(args: &[Value], index: usize) -> String {
    args.get(index)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

impl Host for Fake {
    #[expect(
        clippy::too_many_lines,
        clippy::match_same_arms,
        reason = "one arm per operation of the host"
    )]
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        Ok(match operation {
            "now" => json!(self.now),
            "log" => {
                self.logs
                    .push(format!("{}: {}", text(args, 0), text(args, 1)));
                Value::Null
            }
            "kind" => {
                let path = text(args, 0);
                if self.folders.contains(&path) {
                    json!("folder")
                } else if self.files.contains_key(&path) {
                    json!("file")
                } else {
                    Value::Null
                }
            }
            "ensureFolder" => {
                let path = text(args, 0);
                let mut built = String::new();
                for part in path.split('/').filter(|part| !part.is_empty()) {
                    built = format!("{built}/{part}");
                    self.folders.insert(built.clone());
                }
                Value::Null
            }
            "readBounded" => match self.files.get(&text(args, 0)) {
                Some((content, _)) => json!(content),
                None => Value::Null,
            },
            "readTail" => match self.files.get(&text(args, 0)) {
                Some((content, _)) => {
                    let max = args[1].as_u64().unwrap_or(0) as usize;
                    json!(content[content.len().saturating_sub(max)..])
                }
                None => Value::Null,
            },
            "writeText" => {
                self.files.insert(text(args, 0), (text(args, 1), self.now));
                Value::Null
            }
            "remove" => {
                self.files.remove(&text(args, 0));
                Value::Null
            }
            "list" => {
                let prefix = format!("{}/", text(args, 0));
                let entries: Vec<Value> = self
                    .files
                    .iter()
                    .filter_map(|(path, (_, mtime))| {
                        let name = path.strip_prefix(&prefix)?;
                        (!name.contains('/')).then(|| json!({"name": name, "mtime": mtime}))
                    })
                    .collect();
                json!(entries)
            }
            "arm" => {
                let id = args[0].as_u64().unwrap() as u32;
                self.alarms.insert(id, self.now + args[1].as_f64().unwrap());
                Value::Null
            }
            "disarm" => {
                self.alarms.remove(&(args[0].as_u64().unwrap() as u32));
                Value::Null
            }
            "watch" if self.deaf => json!(0),
            "watch" => {
                let id = self.watches.keys().max().copied().unwrap_or(0) + 1;
                self.watches.insert(id, text(args, 0));
                json!(id)
            }
            "unwatch" => {
                self.watches.remove(&(args[0].as_u64().unwrap() as u32));
                Value::Null
            }
            "processInfo" => Value::Null,
            "setupStatus" => json!(if self.wiring.is_empty() {
                "hooked"
            } else {
                self.wiring
            }),
            "hookup" => {
                self.hookups.push(args.to_vec());
                self.wiring = "hooked";
                json!({"ok": true, "message": "hooked up to Claude Code"})
            }
            "quiet" => json!(false),
            "history" | "historyClear" | "goTo" => Value::Null,
            "stopped" => {
                self.stopped += 1;
                Value::Null
            }
            "view" => {
                self.views
                    .push((text(args, 0), args.get(1).cloned().unwrap_or(Value::Null)));
                Value::Null
            }
            "cat" => {
                self.cat
                    .extend(args[0].as_array().cloned().unwrap_or_default());
                Value::Null
            }
            "locale" => json!("fr_FR.UTF-8"),
            "defaultLanguage" => Value::Null,
            other => return Err(format!("unknown operation: {other}")),
        })
    }
}

const SESSION: &str = "aaaaaaaa-0000-4000-8000-000000000001";

fn paths() -> Value {
    json!({
        "runtime": "/run/cat", "config": "/cfg", "state": "/state",
        "events": "/run/cat/events", "status": "/run/cat/status",
        "snapshot": "/run/cat/state.json", "health": "/run/cat/health.json",
        "overflow": "/run/cat/overflow", "marker": "/state/starting", "stop": "/cfg/stop",
        "prefs": "/cfg/prefs.json", "names": "/state/names.json", "userSettings": "/cfg/settings.json",
        "registry": "/claude/sessions", "data": "/data",
    })
}

fn fresh() -> (Rc<RefCell<Fake>>, Brain) {
    let mut fake = Fake {
        now: 1_700_000_000_000.0,
        ..Fake::default()
    };
    fake.files.insert(
        "/data/settings.json".into(),
        (include_str!("../../../data/settings.json").into(), 0.0),
    );
    fake.files.insert(
        "/data/languages/fr.json".into(),
        (include_str!("../../../data/languages/fr.json").into(), 0.0),
    );
    fake.folders.insert("/data".into());
    let fake = Rc::new(RefCell::new(fake));
    let brain = Brain::new(fake.clone()).expect("brain");
    (fake, brain)
}

fn advance(fake: &Rc<RefCell<Fake>>, brain: &Brain, by: f64) {
    let target = fake.borrow().now + by;
    loop {
        let due = {
            let fake = fake.borrow();
            fake.alarms
                .iter()
                .filter(|(_, at)| **at <= target)
                .min_by(|a, b| a.1.total_cmp(b.1))
                .map(|(id, at)| (*id, *at))
        };
        let Some((id, at)) = due else { break };
        {
            let mut fake = fake.borrow_mut();
            fake.now = fake.now.max(at);
            fake.alarms.remove(&id);
        }
        brain.send("fire", json!([id])).expect("alarm");
    }
    fake.borrow_mut().now = target;
}

fn bubbles(fake: &Rc<RefCell<Fake>>) -> Vec<Value> {
    fake.borrow()
        .views
        .iter()
        .filter(|(method, _)| method == "showBubble")
        .map(|(_, payload)| payload.clone())
        .collect()
}

#[test]
fn module_names_resolve_like_paths() {
    assert_eq!(join("host.js", "./core/conductor.js"), "core/conductor.js");
    assert_eq!(join("core/conductor.js", "./engine.js"), "core/engine.js");
    assert_eq!(
        join("tests/core/run.js", "../../core/text.js"),
        "core/text.js"
    );
    assert_eq!(join("tests/core/run.js", "gi://GLib"), "gi://GLib");
}

#[test]
fn at_first_start_the_cat_introduces_itself() {
    let (fake, brain) = fresh();
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    {
        let fake = fake.borrow();
        assert_eq!(
            fake.views.first().map(|(method, _)| method.as_str()),
            Some("create"),
            "{:?}",
            fake.logs
        );
        assert!(fake.folders.contains("/run/cat/events") && fake.folders.contains("/cfg"));
        assert!(
            fake.watches
                .values()
                .any(|folder| folder == "/run/cat/events")
        );
    }
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(shown.len(), 1, "a single bubble: {shown:?}");
    assert_eq!(shown[0]["kind"], "hello");
    assert!(
        shown[0]["lines"][0]
            .as_str()
            .is_some_and(|line| !line.is_empty())
    );
    let probe = brain.send("probe", json!([])).expect("diagnostic");
    assert_eq!(probe["alive"], true);
    assert_eq!(probe["errors"], 0, "{:?}", fake.borrow().logs);
}

#[test]
fn an_end_of_turn_becomes_a_bubble_then_a_session_to_see() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 12_000.0);
    assert!(
        bubbles(&fake).is_empty(),
        "nothing to say at start: {:?}",
        bubbles(&fake)
    );

    let event = json!({
        "session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop",
        "last_assistant_message": "I fixed the shader.\n\nEverything compiles.",
    });
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files
            .insert("/run/cat/events/42.json".into(), (event.to_string(), now));
        *fake
            .watches
            .iter()
            .find(|(_, folder)| *folder == "/run/cat/events")
            .expect("events watch")
            .0
    };
    brain
        .send("watchEvent", json!([watch, "42.json", "written"]))
        .expect("event");
    assert!(
        !fake.borrow().files.contains_key("/run/cat/events/42.json"),
        "the read event is removed"
    );
    advance(&fake, &brain, 2000.0);

    let shown = bubbles(&fake);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0]["kind"], "done");
    assert_eq!(shown[0]["mood"], "happy");
    assert!(
        shown[0]["lines"]
            .to_string()
            .contains("Everything compiles"),
        "{}",
        shown[0]["lines"]
    );
    let fake_ref = fake.borrow();
    let state = fake_ref
        .views
        .iter()
        .rev()
        .find(|(method, _)| method == "update")
        .map(|(_, payload)| payload)
        .expect("a state");
    assert_eq!(state["sessions"][0]["state"], "done");
    assert_eq!(state["sessions"][0]["folder"], "game");
    assert_eq!(state["badge"]["count"], 1);
    assert_eq!(state["mood"], "happy");
}

#[test]
fn a_user_gesture_reaches_the_engine() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 12_000.0);
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop", "last_assistant_message": "Done."});
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files
            .insert("/run/cat/events/7.json".into(), (event.to_string(), now));
        *fake
            .watches
            .iter()
            .find(|(_, folder)| *folder == "/run/cat/events")
            .unwrap()
            .0
    };
    brain
        .send("watchEvent", json!([watch, "7.json", "written"]))
        .unwrap();
    advance(&fake, &brain, 2000.0);
    brain
        .send("action", json!([{"type": "seenAll"}]))
        .expect("gesture");
    let fake_ref = fake.borrow();
    let state = fake_ref
        .views
        .iter()
        .rev()
        .find(|(method, _)| method == "update")
        .map(|(_, payload)| payload)
        .unwrap();
    assert_eq!(
        state["badge"],
        Value::Null,
        "everything is seen: {}",
        state["badge"]
    );
    assert_eq!(state["pose"], "hidden");
}

#[test]
fn on_stop_the_cat_tidies_everything() {
    let (fake, brain) = fresh();
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 1500.0);
    brain.send("stop", json!([])).expect("stop");
    let fake = fake.borrow();
    assert_eq!(
        fake.views.last().map(|(method, _)| method.as_str()),
        Some("destroy")
    );
    assert!(
        fake.alarms.is_empty(),
        "remaining alarms: {:?}",
        fake.alarms
    );
    assert!(
        fake.watches.is_empty(),
        "remaining watches: {:?}",
        fake.watches
    );
    assert_eq!(fake.stopped, 1);
    assert!(
        fake.files.contains_key("/run/cat/state.json"),
        "the state is saved on stop"
    );
}

#[test]
fn an_unknown_entry_is_an_error_not_a_crash() {
    let (_fake, brain) = fresh();
    let error = brain.send("dance", json!([])).unwrap_err();
    assert!(error.contains("dance"), "{error}");
    assert!(brain.memory() > 0);
}

fn cat(fake: &Rc<RefCell<Fake>>, kind: &str) -> Vec<String> {
    fake.borrow()
        .cat
        .iter()
        .filter(|command| command["type"] == kind)
        .map(|command| command["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_cat_sleeps_then_gets_up_to_announce_good_news() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 12_000.0);
    assert_eq!(cat(&fake, "pose"), ["loaf"], "without a session, it sleeps");
    assert!(
        cat(&fake, "play").contains(&"snooze".to_string()),
        "it breathes: {:?}",
        cat(&fake, "play")
    );

    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop", "last_assistant_message": "Done."});
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files
            .insert("/run/cat/events/9.json".into(), (event.to_string(), now));
        *fake
            .watches
            .iter()
            .find(|(_, folder)| *folder == "/run/cat/events")
            .unwrap()
            .0
    };
    brain
        .send("watchEvent", json!([watch, "9.json", "written"]))
        .unwrap();
    advance(&fake, &brain, 4000.0);
    let poses = cat(&fake, "pose");
    assert!(
        poses.ends_with(&["happy".to_string(), "sit".to_string()]),
        "it jumps for joy then sits: {poses:?}"
    );
    assert!(cat(&fake, "play").contains(&"hop".to_string()));
}

#[test]
fn a_pet_makes_it_purr() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 500.0);
    brain.send("gesture", json!(["pet"])).expect("pet");
    assert!(
        cat(&fake, "play").contains(&"purr".to_string()),
        "{:?}",
        fake.borrow().cat
    );
    advance(&fake, &brain, 3000.0);
    assert!(cat(&fake, "stop").contains(&"purr".to_string()));
}

#[test]
fn a_bubble_closed_by_the_user_lowers_the_paw() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 500.0);
    let watch = *fake
        .borrow()
        .watches
        .iter()
        .find(|(_, folder)| *folder == "/run/cat/events")
        .unwrap()
        .0;
    for (name, event) in [
        (
            "1.json",
            json!({"session_id": SESSION, "cwd": "/home/demo/Dev/shop", "hook_event_name": "UserPromptSubmit", "prompt": "x"}),
        ),
        (
            "2.json",
            json!({"session_id": SESSION, "cwd": "/home/demo/Dev/shop", "hook_event_name": "PermissionRequest",
                          "tool_name": "Bash", "tool_input": {"command": "npm run build"}}),
        ),
    ] {
        {
            let mut fake = fake.borrow_mut();
            let now = fake.now;
            fake.files
                .insert(format!("/run/cat/events/{name}"), (event.to_string(), now));
        }
        brain
            .send("watchEvent", json!([watch, name, "written"]))
            .unwrap();
        advance(&fake, &brain, 300.0);
    }
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(
        shown.last().expect("a bubble")["kind"],
        "permission",
        "{shown:?}"
    );
    assert_eq!(
        cat(&fake, "pose").last().map(String::as_str),
        Some("wave"),
        "paw raised: {:?}",
        cat(&fake, "pose")
    );

    let id = shown.last().unwrap()["id"].clone();
    fake.borrow_mut().cat.clear();
    brain
        .send("action", json!([{"type": "bubbleClosed", "id": id}]))
        .expect("closing");
    assert_eq!(
        cat(&fake, "pose"),
        ["alert"],
        "bubble closed, it lowers the paw but stays alert"
    );
    advance(&fake, &brain, 20_000.0);
    assert!(
        !cat(&fake, "play").contains(&"waving".to_string()),
        "it no longer calls: {:?}",
        cat(&fake, "play")
    );
}

#[test]
fn a_cat_that_cannot_watch_anything_does_not_pretend_to_work() {
    let (fake, brain) = fresh();
    fake.borrow_mut().deaf = true;
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 1500.0);
    let probe = brain.send("probe", json!([])).unwrap();
    assert_eq!(
        probe["alive"], false,
        "it stops instead of staying deaf: {probe}"
    );
    assert!(
        fake.borrow()
            .logs
            .iter()
            .any(|line| line.contains("cannot watch")),
        "and it says why: {:?}",
        fake.borrow().logs
    );
}

fn drop_event(fake: &Rc<RefCell<Fake>>, brain: &Brain, name: &str, content: &str) {
    let watch = {
        let mut fake = fake.borrow_mut();
        let now = fake.now;
        fake.files.insert(
            format!("/run/cat/events/{name}"),
            (content.to_string(), now),
        );
        *fake
            .watches
            .iter()
            .find(|(_, folder)| *folder == "/run/cat/events")
            .expect("events watch")
            .0
    };
    brain
        .send("watchEvent", json!([watch, name, "written"]))
        .expect("event");
}

fn started() -> (Rc<RefCell<Fake>>, Brain) {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 500.0);
    (fake, brain)
}

#[test]
fn a_command_cut_in_the_middle_of_an_emoji_is_still_shown() {
    let (fake, brain) = started();
    let command = format!("echo {}😀 and the rest", "a".repeat(394));
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/shop", "hook_event_name": "PermissionRequest",
                       "tool_name": "Bash", "tool_input": {"command": command}});
    drop_event(&fake, &brain, "1.json", &event.to_string());
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    assert_eq!(
        shown.last().expect("a bubble")["kind"],
        "permission",
        "{shown:?} {:?}",
        fake.borrow().logs
    );
    assert_eq!(
        brain.send("probe", json!([])).unwrap()["errors"],
        0,
        "{:?}",
        fake.borrow().logs
    );
}

#[test]
fn malformed_text_from_outside_does_not_silence_the_cat() {
    let (fake, brain) = started();
    let event = format!(
        r#"{{"session_id":"{SESSION}","cwd":"/home/demo/Dev/shop","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{{"command":"echo \ud83d end"}}}}"#
    );
    drop_event(&fake, &brain, "1.json", &event);
    advance(&fake, &brain, 1500.0);
    let shown = bubbles(&fake);
    let last = shown.last().expect("a bubble");
    assert_eq!(
        last["kind"],
        "permission",
        "{shown:?} {:?}",
        fake.borrow().logs
    );
    assert!(
        last["lines"].to_string().contains("echo \u{FFFD} end"),
        "{}",
        last["lines"]
    );
    assert_eq!(
        brain.send("probe", json!([])).unwrap()["errors"],
        0,
        "{:?}",
        fake.borrow().logs
    );
}

#[test]
fn a_pet_requested_from_the_command_line_counts_as_a_real_pet() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    drop_event(&fake, &brain, "1.json", r#"{"pacha":"pet"}"#);
    assert!(
        cat(&fake, "play").contains(&"purr".to_string()),
        "it purrs: {:?}",
        fake.borrow().cat
    );
    advance(&fake, &brain, 1500.0);
    assert!(
        bubbles(&fake).is_empty(),
        "no sweet word after a pet: {:?}",
        bubbles(&fake)
    );
}

#[test]
fn in_safe_mode_the_cat_takes_its_poses_without_moving() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/cat".into());
        fake.folders.insert("/state".into());
        fake.files
            .insert("/state/starting".into(), ("1".into(), 0.0));
    }
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    assert_eq!(brain.send("probe", json!([])).unwrap()["safe"], true);
    advance(&fake, &brain, 60_000.0);
    assert_eq!(cat(&fake, "pose"), ["loaf"]);
    assert!(
        cat(&fake, "play").is_empty(),
        "no movement: {:?}",
        cat(&fake, "play")
    );
}

fn moves(fake: &Rc<RefCell<Fake>>) -> Vec<Value> {
    fake.borrow()
        .cat
        .iter()
        .filter(|command| command["type"] == "move")
        .cloned()
        .collect()
}

#[test]
fn a_laser_game_plays_and_ends_without_a_word() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain
        .send(
            "play",
            json!([true, {"x": 1000, "min": 100, "max": 1200, "scale": 0.5}]),
        )
        .expect("game start");
    assert_eq!(
        cat(&fake, "pose").last().map(String::as_str),
        Some("stand"),
        "it stands up"
    );

    brain.send("pointer", json!([700])).expect("red dot");
    let first = moves(&fake);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(
        first[0]["x"], 750,
        "it runs to stop within paw reach of the dot"
    );
    assert!(cat(&fake, "play").contains(&"run".to_string()));

    advance(&fake, &brain, 6000.0);
    assert!(
        cat(&fake, "play").contains(&"pounce".to_string()),
        "it pounces: {:?}",
        cat(&fake, "play")
    );
    let leaps: Vec<Value> = fake
        .borrow()
        .cat
        .iter()
        .filter(|command| command["type"] == "leap")
        .cloned()
        .collect();
    assert_eq!(leaps.last().expect("a leap")["x"], 700, "on the dot");

    brain.send("play", json!([false])).expect("game end");
    let played: Vec<Value> = fake
        .borrow()
        .cat
        .iter()
        .filter(|command| command["type"] == "played")
        .cloned()
        .collect();
    assert_eq!(played.len(), 1, "{played:?}");
    assert_eq!(played[0]["catches"], 1);
    assert_eq!(played[0]["x"], 700);
    advance(&fake, &brain, 1500.0);
    assert!(bubbles(&fake).is_empty(), "no score: {:?}", bubbles(&fake));
}

#[test]
fn a_game_without_a_catch_ends_without_a_word() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain
        .send(
            "play",
            json!([true, {"x": 1000, "min": 100, "max": 1200, "scale": 0.5}]),
        )
        .unwrap();
    advance(&fake, &brain, 40_000.0);
    assert_eq!(
        fake.borrow()
            .cat
            .iter()
            .filter(|command| command["type"] == "played")
            .count(),
        1
    );
    assert!(bubbles(&fake).is_empty(), "{:?}", bubbles(&fake));
    fake.borrow_mut().cat.clear();
    brain.send("pointer", json!([300])).unwrap();
    assert_eq!(moves(&fake), [] as [serde_json::Value; 0]);
}

#[test]
fn a_yarn_game_reaches_the_director() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain.send("yarn", json!([true, {"x": 1000, "min": 100, "max": 1200, "scale": 0.5, "left": 0, "right": 1300}])).expect("yarn start");
    let kinds = |fake: &Rc<RefCell<Fake>>, kind: &str| {
        fake.borrow()
            .cat
            .iter()
            .filter(|command| command["type"] == kind)
            .count()
    };
    assert_eq!(kinds(&fake, "yarnPlaying"), 1, "{:?}", fake.borrow().cat);
    assert!(
        kinds(&fake, "ball") >= 1,
        "the ball rolls out: {:?}",
        fake.borrow().cat
    );
    advance(&fake, &brain, 4000.0);
    brain.send("yarn", json!([false])).expect("yarn end");
    assert_eq!(kinds(&fake, "yarnPlayed"), 1);
}

#[test]
fn the_yarn_command_asks_the_view_to_start() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    drop_event(&fake, &brain, "1.json", r#"{"pacha":"yarn"}"#);
    assert!(
        fake.borrow()
            .views
            .iter()
            .any(|(method, _)| method == "startYarn"),
        "{:?}",
        fake.borrow()
            .views
            .iter()
            .map(|(method, _)| method.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_play_command_asks_the_view_to_start() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    drop_event(&fake, &brain, "1.json", r#"{"pacha":"play"}"#);
    assert!(
        fake.borrow()
            .views
            .iter()
            .any(|(method, _)| method == "startPlay"),
        "{:?}",
        fake.borrow()
            .views
            .iter()
            .map(|(method, _)| method.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn choices_reach_the_native_view() {
    let (fake, brain) = started();
    {
        let fake = fake.borrow();
        let created = fake
            .views
            .iter()
            .find(|(method, _)| method == "create")
            .map(|(_, payload)| payload)
            .expect("view created");
        assert_eq!(
            created["prefs"],
            json!({"coat": null, "pattern": null, "sound": true, "volume": 50, "closeMs": 10000, "language": "en", "hooked": null, "outdated": false, "discreet": false,
                   "languageShown": "en", "languageSystem": "fr"})
        );
    }
    brain
        .send("action", json!([{"type": "volume", "value": 30}]))
        .expect("gesture");
    let fake = fake.borrow();
    let sent = fake
        .views
        .iter()
        .rev()
        .find(|(method, _)| method == "applyPrefs")
        .map(|(_, payload)| payload)
        .expect("applyPrefs");
    assert_eq!(sent["volume"], 30);
}

#[test]
fn a_pet_purrs_out_loud() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    brain.send("gesture", json!(["pet"])).expect("pet");
    let fake = fake.borrow();
    assert!(
        fake.cat
            .iter()
            .any(|command| command["type"] == "sound" && command["name"] == "purr"),
        "{:?}",
        fake.cat
    );
}

const HIGH_FIELD: &str =
    r#"{"x": 1000, "min": 100, "max": 1200, "top": 600, "left": 0, "right": 1300, "scale": 0.5}"#;

#[test]
fn a_high_point_within_reach_makes_it_jump_high() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    let field: Value = serde_json::from_str(HIGH_FIELD).unwrap();
    brain
        .send("play", json!([true, field]))
        .expect("game start");
    brain.send("pointer", json!([600, 250])).expect("high dot");
    advance(&fake, &brain, 9000.0);
    let leaps: Vec<Value> = fake
        .borrow()
        .cat
        .iter()
        .filter(|command| command["type"] == "leap")
        .cloned()
        .collect();
    assert!(
        leaps
            .iter()
            .any(|leap| (leap["peak"].as_f64().unwrap_or(0.0) - 250.0).abs() <= 10.0),
        "{leaps:?}"
    );
}

#[test]
fn a_high_point_near_the_edge_makes_it_climb() {
    let (fake, brain) = started();
    advance(&fake, &brain, 12_000.0);
    let field: Value = serde_json::from_str(HIGH_FIELD).unwrap();
    brain
        .send("play", json!([true, field]))
        .expect("game start");
    brain
        .send("pointer", json!([1270, 500]))
        .expect("high dot near the edge");
    advance(&fake, &brain, 9000.0);
    let cat = fake.borrow().cat.clone();
    assert!(
        cat.iter()
            .any(|command| command["type"] == "wall" && command["side"] == "right"),
        "{cat:?}"
    );
    assert!(
        cat.iter().any(|command| command["type"] == "climb"),
        "{cat:?}"
    );
}

#[test]
fn the_title_comes_from_the_end_of_the_transcript() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/cat".into());
        fake.folders.insert("/claude/sessions".into());
        let now = fake.now;
        let record = json!({"pid": 4242, "sessionId": SESSION, "cwd": "/home/demo/Dev/private", "name": "private-79",
            "nameSource": "derived", "status": "idle", "statusUpdatedAt": now, "procStart": "1", "kind": "interactive"});
        fake.files.insert(
            "/claude/sessions/4242.json".into(),
            (record.to_string(), now),
        );
        let journal = format!(
            "{{\"type\":\"user\"}}\n{{\"type\":\"ai-title\",\"aiTitle\":\"Invoice overhaul\",\"sessionId\":\"{SESSION}\"}}\n"
        );
        fake.files.insert(
            format!("/claude/projects/-home-demo-Dev-private/{SESSION}.jsonl"),
            (journal, now),
        );
    }
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 3000.0);
    let fake = fake.borrow();
    let state = fake
        .views
        .iter()
        .rev()
        .find(|(method, _)| method == "update")
        .map(|(_, payload)| payload)
        .expect("state");
    let names: Vec<&str> = state["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|line| line["name"].as_str())
        .collect();
    assert_eq!(names, ["Invoice overhaul"], "{state}");
}

#[test]
fn the_hookup_question_goes_through_the_host() {
    let (fake, brain) = fresh();
    {
        let mut fake = fake.borrow_mut();
        fake.folders.insert("/run/cat".into());
        fake.wiring = "unhooked";
    }
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 3000.0);
    {
        let fake = fake.borrow();
        let bubble = fake
            .views
            .iter()
            .find(|(method, data)| method == "showBubble" && data["kind"] == "hookup")
            .map(|(_, data)| data)
            .expect("the question");
        assert_eq!(bubble["choices"][0]["label"], "Brancher", "{bubble}");
        assert_eq!(bubble["choices"][0]["action"]["type"], "hookup");
    }
    brain
        .send("action", json!([{"type": "hookup"}]))
        .expect("gesture");
    advance(&fake, &brain, 3000.0);
    let fake = fake.borrow();
    assert_eq!(
        fake.hookups,
        [vec![json!("/claude/settings.json"), json!("/cfg")]],
        "the Claude Code settings and the cat's"
    );
    assert!(
        fake.views
            .iter()
            .any(|(method, data)| method == "showBubble" && data["kind"] == "hookupDone")
    );
    let prefs = fake
        .views
        .iter()
        .rev()
        .find(|(method, _)| method == "applyPrefs")
        .map(|(_, data)| data)
        .expect("preferences");
    assert_eq!(prefs["hooked"], true, "{prefs}");
}

#[test]
fn carrying_goes_through_the_brain() {
    let (fake, brain) = fresh();
    fake.borrow_mut().folders.insert("/run/cat".into());
    brain
        .send("start", json!([paths(), "test"]))
        .expect("start");
    advance(&fake, &brain, 500.0);
    brain.send("carry", json!([true])).expect("caught");
    assert!(
        cat(&fake, "pose").contains(&"held".to_string()),
        "{:?}",
        fake.borrow().cat
    );
    assert!(cat(&fake, "play").contains(&"dangle".to_string()));
    brain.send("carry", json!([false])).expect("released");
    advance(&fake, &brain, 600.0);
    let poses = cat(&fake, "pose");
    let held = poses.iter().position(|pose| pose == "held").unwrap();
    assert_eq!(
        poses[held + 1..],
        ["crouch".to_string(), "sit".to_string()],
        "{poses:?}"
    );
}
