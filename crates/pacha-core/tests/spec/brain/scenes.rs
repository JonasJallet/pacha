use super::{RUN_CAT, START, Scene, fresh, game_field, pointer};
use crate::conductor::{A as SESSION, B as OTHER};
use pacha_core::brain::{Action, Input};
use pacha_core::director::{Field, Gesture};
use pacha_core::host::{Level, Wiring};
use pacha_core::memory::Operation;
use pacha_core::time::Millis;
use serde_json::{Value, json};

fn high_field() -> Field {
    Field {
        top: Some(600.0),
        left: Some(0.0),
        right: Some(1300.0),
        ..game_field()
    }
}

#[test]
fn at_first_start_the_cat_introduces_itself() {
    let mut scene = Scene::start(fresh());
    assert_eq!(
        scene.methods().first().copied(),
        Some("create"),
        "{:?}",
        scene.world().logs()
    );
    assert!(scene.world().has("/run/cat/events") && scene.world().has("/cfg"));
    assert!(scene.world().watched().contains(&"/run/cat/events"));
    scene.advance(1500);
    let shown = scene.bubbles();
    assert_eq!(shown.len(), 1, "a single bubble: {shown:?}");
    assert_eq!(shown[0]["kind"], "hello");
    assert!(
        shown[0]["lines"][0]
            .as_str()
            .is_some_and(|line| !line.is_empty())
    );
    let probe = scene.probe();
    assert_eq!(probe["alive"], true);
    assert_eq!(probe["errors"], 0, "{:?}", scene.world().logs());
}

#[test]
fn an_end_of_turn_becomes_a_bubble_then_a_session_to_see() {
    let mut scene = Scene::booted();
    scene.advance(12_000);
    assert!(
        scene.bubbles().is_empty(),
        "nothing to say at start: {:?}",
        scene.bubbles()
    );

    let event = json!({
        "session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop",
        "last_assistant_message": "I fixed the shader.\n\nEverything compiles.",
    });
    scene.drop_event("42.json", &event.to_string());
    assert!(
        !scene.world().has("/run/cat/events/42.json"),
        "the read event is removed"
    );
    scene.advance(2000);

    let shown = scene.bubbles();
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
    let state = scene.last("update").expect("a state");
    assert_eq!(state["sessions"][0]["state"], "done");
    assert_eq!(state["sessions"][0]["folder"], "game");
    assert_eq!(state["badge"]["count"], 1);
    assert_eq!(state["mood"], "happy");
}

#[test]
fn a_user_gesture_reaches_the_engine() {
    let mut scene = Scene::booted();
    scene.advance(12_000);
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop", "last_assistant_message": "Done."});
    scene.drop_event("7.json", &event.to_string());
    scene.advance(2000);
    scene.send(Input::Action(Action::SeenAll));
    let state = scene.last("update").unwrap();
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
    let mut scene = Scene::start(fresh());
    scene.advance(1500);
    scene.stop();
    assert_eq!(scene.methods().last().copied(), Some("destroy"));
    assert_eq!(
        scene.brain.next_deadline(),
        None,
        "remaining alarms: {:?}",
        scene.brain.next_deadline()
    );
    assert!(
        scene.world().watched().is_empty(),
        "remaining watches: {:?}",
        scene.world().watched()
    );
    assert_eq!(scene.stopped, 1);
    assert!(
        scene.world().has("/run/cat/state.json"),
        "the state is saved on stop"
    );
}

#[test]
fn the_cat_sleeps_then_gets_up_to_announce_good_news() {
    let mut scene = Scene::booted();
    scene.advance(12_000);
    assert_eq!(
        scene.names("pose"),
        ["loaf"],
        "without a session, it sleeps"
    );
    assert!(
        scene.names("play").contains(&"snooze".to_owned()),
        "it breathes: {:?}",
        scene.names("play")
    );

    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop", "last_assistant_message": "Done."});
    scene.drop_event("9.json", &event.to_string());
    scene.advance(4000);
    let poses = scene.names("pose");
    assert!(
        poses.ends_with(&["happy".to_owned(), "sit".to_owned()]),
        "it jumps for joy then sits: {poses:?}"
    );
    assert!(scene.names("play").contains(&"hop".to_owned()));
}

#[test]
fn a_pet_makes_it_purr() {
    let mut scene = Scene::booted();
    scene.advance(500);
    scene.send(Input::Gesture(Gesture::Pet));
    assert!(
        scene.names("play").contains(&"purr".to_owned()),
        "{:?}",
        scene.cat
    );
    scene.advance(3000);
    assert!(scene.names("stop").contains(&"purr".to_owned()));
}

#[test]
fn a_bubble_closed_by_the_user_lowers_the_paw() {
    let mut scene = Scene::booted();
    scene.advance(500);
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
        scene.drop_event(name, &event.to_string());
        scene.advance(300);
    }
    scene.advance(1500);
    let shown = scene.bubbles();
    assert_eq!(
        shown.last().expect("a bubble")["kind"],
        "permission",
        "{shown:?}"
    );
    assert_eq!(
        scene.names("pose").last().map(String::as_str),
        Some("wave"),
        "paw raised: {:?}",
        scene.names("pose")
    );

    let id = shown.last().unwrap()["id"].as_u64().unwrap();
    scene.cat.clear();
    scene.send(Input::Action(Action::BubbleClosed { id }));
    assert_eq!(
        scene.names("pose"),
        ["alert"],
        "bubble closed, it lowers the paw but stays alert"
    );
    scene.advance(20_000);
    assert!(
        !scene.names("play").contains(&"waving".to_owned()),
        "it no longer calls: {:?}",
        scene.names("play")
    );
}

#[test]
fn a_late_click_on_a_closed_bubble_leaves_the_next_one() {
    let mut scene = Scene::booted();
    scene.advance(500);
    for (name, session, request) in [("1.json", SESSION, "r1-1"), ("2.json", OTHER, "r2-1")] {
        let event = json!({"session_id": session, "cwd": "/home/demo/Dev/shop", "hook_event_name": "PermissionRequest",
                           "tool_name": "Bash", "tool_input": {"command": "npm run build"}, "pacha_request": request});
        scene.drop_event(name, &event.to_string());
    }
    scene.advance(1500);
    let first = scene.bubbles().last().expect("a bubble")["id"]
        .as_u64()
        .unwrap();
    scene.send(Input::Action(Action::BubbleClosed { id: first }));
    scene.advance(3000);
    let second = scene.bubbles().last().expect("a bubble")["id"]
        .as_u64()
        .unwrap();
    assert_ne!(first, second, "{:?}", scene.bubbles());
    scene.views.clear();
    scene.cat.clear();

    scene.send(Input::Action(Action::BubbleClosed { id: first }));
    assert!(
        !scene.methods().contains(&"hideBubble"),
        "{:?}",
        scene.views
    );
    assert!(
        scene.names("pose").is_empty(),
        "the paw stays raised: {:?}",
        scene.names("pose")
    );
    assert!(!scene.world().has("/run/cat/requests/r2-1.json"));
}

#[test]
fn a_cat_that_cannot_watch_anything_does_not_pretend_to_work() {
    let mut world = fresh();
    world.fail(Operation::Watch, "/");
    let mut scene = Scene::start(world);
    scene.advance(1500);
    let probe = scene.probe();
    assert_eq!(
        probe["alive"], false,
        "it stops instead of staying deaf: {probe}"
    );
    assert!(
        scene.world().logs().contains(&(
            Level::Error,
            "[pacha] cannot start: simulated failure: watch /run/cat/events".to_owned()
        )),
        "and it says why: {:?}",
        scene.world().logs()
    );
}

#[test]
fn a_command_cut_in_the_middle_of_an_emoji_is_still_shown() {
    let mut scene = Scene::started();
    let command = format!("echo {}😀 and the rest", "a".repeat(394));
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/shop", "hook_event_name": "PermissionRequest",
                       "tool_name": "Bash", "tool_input": {"command": command}});
    scene.drop_event("1.json", &event.to_string());
    scene.advance(1500);
    let shown = scene.bubbles();
    assert_eq!(
        shown.last().expect("a bubble")["kind"],
        "permission",
        "{shown:?} {:?}",
        scene.world().logs()
    );
    assert_eq!(scene.probe()["errors"], 0, "{:?}", scene.world().logs());
}

#[test]
fn malformed_text_from_outside_does_not_silence_the_cat() {
    let mut scene = Scene::started();
    let event = format!(
        r#"{{"session_id":"{SESSION}","cwd":"/home/demo/Dev/shop","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{{"command":"echo \ud83d end"}}}}"#
    );
    scene.drop_event("1.json", &event);
    scene.advance(1500);
    let shown = scene.bubbles();
    let last = shown.last().expect("a bubble");
    assert_eq!(
        last["kind"],
        "permission",
        "{shown:?} {:?}",
        scene.world().logs()
    );
    assert!(
        last["lines"].to_string().contains("echo \u{FFFD} end"),
        "{}",
        last["lines"]
    );
    assert_eq!(scene.probe()["errors"], 0, "{:?}", scene.world().logs());
}

#[test]
fn a_pet_requested_from_the_command_line_counts_as_a_real_pet() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.drop_event("1.json", r#"{"pacha":"pet"}"#);
    assert!(
        scene.names("play").contains(&"purr".to_owned()),
        "it purrs: {:?}",
        scene.cat
    );
    scene.advance(1500);
    assert!(
        scene.bubbles().is_empty(),
        "no sweet word after a pet: {:?}",
        scene.bubbles()
    );
}

#[test]
fn in_safe_mode_the_cat_takes_its_poses_without_moving() {
    let mut world = fresh();
    world.mkdir(&RUN_CAT.runtime);
    world.mkdir(&RUN_CAT.state);
    world.put_at(&RUN_CAT.marker, "1", Millis(0));
    let mut scene = Scene::start(world);
    assert_eq!(scene.probe()["safe"], true);
    scene.advance(60_000);
    assert_eq!(scene.names("pose"), ["loaf"]);
    assert!(
        scene.names("play").is_empty(),
        "no movement: {:?}",
        scene.names("play")
    );
}

#[test]
fn a_laser_game_plays_and_ends_without_a_word() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Play(Some(game_field())));
    assert_eq!(
        scene.names("pose").last().map(String::as_str),
        Some("stand"),
        "it stands up"
    );

    scene.send(pointer(700.0, 0.0));
    let first = scene.commands("move");
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(
        first[0]["x"], 750,
        "it runs to stop within paw reach of the dot"
    );
    assert!(scene.names("play").contains(&"run".to_owned()));

    scene.advance(6000);
    assert!(
        scene.names("play").contains(&"pounce".to_owned()),
        "it pounces: {:?}",
        scene.names("play")
    );
    let leaps = scene.commands("leap");
    assert_eq!(leaps.last().expect("a leap")["x"], 700, "on the dot");

    scene.send(Input::Play(None));
    let played = scene.commands("played");
    assert_eq!(played.len(), 1, "{played:?}");
    assert_eq!(played[0]["catches"], 1);
    assert_eq!(played[0]["x"], 700);
    scene.advance(1500);
    assert!(
        scene.bubbles().is_empty(),
        "no score: {:?}",
        scene.bubbles()
    );
}

#[test]
fn a_game_without_a_catch_ends_without_a_word() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Play(Some(game_field())));
    scene.advance(40_000);
    assert_eq!(scene.commands("played").len(), 1);
    assert!(scene.bubbles().is_empty(), "{:?}", scene.bubbles());
    scene.cat.clear();
    scene.send(pointer(300.0, 0.0));
    assert_eq!(scene.commands("move"), [] as [&Value; 0]);
}

#[test]
fn a_yarn_game_reaches_the_director() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    let yarn_field = Field {
        left: Some(0.0),
        right: Some(1300.0),
        ..game_field()
    };
    scene.send(Input::Yarn(Some(yarn_field)));
    assert_eq!(scene.commands("yarnPlaying").len(), 1, "{:?}", scene.cat);
    assert!(
        !scene.commands("ball").is_empty(),
        "the ball rolls out: {:?}",
        scene.cat
    );
    scene.advance(4000);
    scene.send(Input::Yarn(None));
    assert_eq!(scene.commands("yarnPlayed").len(), 1);
}

#[test]
fn the_yarn_command_asks_the_view_to_start() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.drop_event("1.json", r#"{"pacha":"yarn"}"#);
    assert!(
        scene.methods().contains(&"startYarn"),
        "{:?}",
        scene.methods()
    );
}

#[test]
fn the_play_command_asks_the_view_to_start() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.drop_event("1.json", r#"{"pacha":"play"}"#);
    assert!(
        scene.methods().contains(&"startPlay"),
        "{:?}",
        scene.methods()
    );
}

#[test]
fn choices_reach_the_native_view() {
    let mut scene = Scene::started();
    let created = scene.last("create").expect("view created");
    assert_eq!(
        created["prefs"],
        json!({"coat": null, "pattern": null, "sound": true, "volume": 50, "closeMs": 10000, "language": "en", "hooked": null, "outdated": false, "discreet": false,
               "languageShown": "en", "languageSystem": "fr"})
    );
    scene.send(Input::Action(Action::Volume { value: 30.0 }));
    let sent = scene.last("applyPrefs").expect("applyPrefs");
    assert_eq!(sent["volume"], 30);
}

#[test]
fn a_pet_purrs_out_loud() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Gesture(Gesture::Pet));
    assert!(
        scene
            .commands("sound")
            .iter()
            .any(|command| command["name"] == "purr"),
        "{:?}",
        scene.cat
    );
}

#[test]
fn a_high_point_within_reach_makes_it_jump_high() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Play(Some(high_field())));
    scene.send(pointer(600.0, 250.0));
    scene.advance(9000);
    let leaps = scene.commands("leap");
    assert!(
        leaps
            .iter()
            .any(|leap| (leap["peak"].as_f64().unwrap_or(0.0) - 250.0).abs() <= 10.0),
        "{leaps:?}"
    );
}

#[test]
fn a_high_point_near_the_edge_makes_it_climb() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Play(Some(high_field())));
    scene.send(pointer(1270.0, 500.0));
    scene.advance(9000);
    assert!(
        scene
            .commands("wall")
            .iter()
            .any(|command| command["side"] == "right"),
        "{:?}",
        scene.cat
    );
    assert!(!scene.commands("climb").is_empty(), "{:?}", scene.cat);
}

#[test]
fn the_title_comes_from_the_end_of_the_transcript() {
    let mut world = fresh();
    world.mkdir(&RUN_CAT.runtime);
    world.mkdir(&RUN_CAT.registry);
    let record = json!({"pid": 4242, "sessionId": SESSION, "cwd": "/home/demo/Dev/private", "name": "private-79",
        "nameSource": "derived", "status": "idle", "statusUpdatedAt": START.0, "procStart": "1", "kind": "interactive"});
    world.put("/claude/sessions/4242.json", &record.to_string());
    let journal = format!(
        "{{\"type\":\"user\"}}\n{{\"type\":\"ai-title\",\"aiTitle\":\"Invoice overhaul\",\"sessionId\":\"{SESSION}\"}}\n"
    );
    world.put(
        &format!("/claude/projects/-home-demo-Dev-private/{SESSION}.jsonl"),
        &journal,
    );
    world.set_process(4242, None);
    let mut scene = Scene::start(world);
    scene.advance(3000);
    let state = scene.last("update").expect("state");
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
    let mut world = fresh();
    world.mkdir(&RUN_CAT.runtime);
    world.set_wiring(Ok(Wiring::Unhooked));
    let mut scene = Scene::start(world);
    scene.advance(3000);
    {
        let bubble = scene
            .bubbles()
            .into_iter()
            .find(|data| data["kind"] == "hookup")
            .expect("the question");
        assert_eq!(bubble["choices"][0]["label"], "Brancher", "{bubble}");
        assert_eq!(bubble["choices"][0]["action"]["type"], "hookup");
    }
    scene.send(Input::Action(Action::Hookup));
    scene.advance(3000);
    assert_eq!(
        scene.world().hookups(),
        [("/claude/settings.json".to_owned(), "/cfg".to_owned())],
        "the Claude Code settings and the cat's"
    );
    let checks = scene.world().setup_checks();
    assert!(
        !checks.is_empty() && checks.iter().all(|path| path == "/claude/settings.json"),
        "{checks:?}"
    );
    assert!(
        scene
            .bubbles()
            .iter()
            .any(|data| data["kind"] == "hookupDone")
    );
    let prefs = scene.last("applyPrefs").expect("preferences");
    assert_eq!(prefs["hooked"], true, "{prefs}");
}

#[test]
fn carrying_goes_through_the_brain() {
    let mut scene = Scene::booted();
    scene.advance(500);
    scene.send(Input::Carry(true));
    assert!(
        scene.names("pose").contains(&"held".to_owned()),
        "{:?}",
        scene.cat
    );
    assert!(scene.names("play").contains(&"dangle".to_owned()));
    scene.send(Input::Carry(false));
    scene.advance(600);
    let poses = scene.names("pose");
    let held = poses.iter().position(|pose| pose == "held").unwrap();
    assert_eq!(
        poses[held + 1..],
        ["crouch".to_owned(), "sit".to_owned()],
        "{poses:?}"
    );
}
