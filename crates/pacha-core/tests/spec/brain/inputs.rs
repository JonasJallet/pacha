use super::{RUN_CAT, START, Scene, fresh_at, game_field, json, pointer};
use crate::conductor::{A as SESSION, advance, outputs};
use pacha_core::brain::{Action, Brain, Input, Output};
use pacha_core::director::Field;
use pacha_core::memory::Memory;
use pacha_core::time::Millis;
use pacha_core::yarn::Floor;
use serde_json::{Value, json};

fn game(field: Field) -> Scene {
    let mut scene = Scene::started();
    scene.advance(12_000);
    scene.send(Input::Play(Some(field)));
    scene.cat.clear();
    scene
}

fn waiting_for_a_decision(until: Millis) -> Scene {
    let mut scene = Scene::started();
    scene.advance(12_000);
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/shop", "hook_event_name": "PermissionRequest",
                       "tool_name": "Bash", "tool_input": {"command": "git push"}, "pacha_request": "r1-1"});
    scene.drop_event("1.json", &event.to_string());
    scene.advance(2000);
    let rest = until - scene.now();
    scene.advance(rest.0);
    scene.views.clear();
    scene.cat.clear();
    scene
}

fn timeline(start: Millis) -> Vec<(i64, Value)> {
    let mut world = fresh_at(start);
    world.mkdir(&RUN_CAT.runtime);
    let mut brain = Brain::start(world, RUN_CAT.clone(), "test", start);
    let mut seen = Vec::new();
    let mut note = |brain: &mut Brain<Memory>, at: Millis| {
        for output in outputs(brain) {
            if let Output::Cat(command) = output {
                seen.push(((at - start).0, json(&command)));
            }
        }
    };
    note(&mut brain, start);
    let end = start + Millis(60_000);
    for _ in 0..2000 {
        let Some(due) = brain.next_deadline().filter(|due| *due <= end) else {
            break;
        };
        let step = (due - brain.host().time()).0.max(0);
        advance(&mut brain, step);
        let now = brain.host().time();
        note(&mut brain, now);
    }
    seen
}

#[test]
fn a_clock_that_goes_back_does_not_stop_the_cat() {
    let mut scene = Scene::started();
    scene.advance(12_000);
    let back = scene.now() - Millis(3_600_000);
    scene.brain.host_mut().set_time(back);
    scene.cat.clear();
    let event = json!({"session_id": SESSION, "cwd": "/home/demo/Dev/game", "hook_event_name": "Stop", "last_assistant_message": "Done."});
    scene.drop_event("9.json", &event.to_string());
    assert_eq!(scene.brain.next_deadline(), Some(back + Millis(250)));
    scene.advance(2000);
    let shown: Vec<&Value> = scene
        .bubbles()
        .into_iter()
        .map(|bubble| &bubble["kind"])
        .collect();
    assert_eq!(shown, ["done"]);
    assert_eq!(scene.names("pose"), ["sit", "happy"]);
    let probe = scene.probe();
    assert_eq!(probe["alive"], true, "{probe}");
    assert_eq!(probe["errors"], 0, "{probe}");
    assert!(
        scene
            .brain
            .next_deadline()
            .is_some_and(|due| due >= scene.now()),
        "{:?}",
        scene.brain.next_deadline()
    );
}

#[test]
fn a_pointer_coordinate_that_is_not_finite_reads_like_json() {
    let chase = [
        json!({"type": "face", "right": false}),
        json!({"type": "play", "name": "run"}),
        json!({"type": "move", "x": 750, "y": 0, "seconds": 0.833}),
    ];
    let halt = [
        json!({"type": "stop", "name": "run"}),
        json!({"type": "move", "x": 1000, "y": 0, "seconds": 0}),
    ];
    for y in [0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut scene = game(game_field());
        scene.send(pointer(700.0, y));
        assert_eq!(scene.cat, chase, "y {y}");
    }
    let floored = Field {
        floors: vec![Floor {
            left: 0.0,
            right: 2000.0,
            ground: -100.0,
            top: 300.0,
        }],
        ..game_field()
    };
    let leap = json!({"type": "leap", "x": 700, "y": -100, "seconds": 0.446, "peak": 100});
    for y in [0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut scene = game(floored.clone());
        scene.send(pointer(700.0, y));
        scene.advance(2000);
        assert_eq!(scene.commands("leap").last().copied(), Some(&leap), "y {y}");
    }
    let mut gone = game(game_field());
    gone.send(pointer(700.0, 0.0));
    gone.cat.clear();
    gone.send(Input::Pointer(None));
    assert_eq!(gone.cat, halt);
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut scene = game(game_field());
        scene.send(pointer(700.0, 0.0));
        scene.cat.clear();
        scene.send(pointer(x, 3.0));
        assert_eq!(scene.cat, halt, "x {x}");
    }
}

#[test]
fn a_decision_with_an_unknown_value_only_moves_the_engine_on() {
    let at = START + Millis(602_500);
    let mut decided = waiting_for_a_decision(at - Millis(1));
    let mut ticked = waiting_for_a_decision(at - Millis(1));
    assert_eq!(decided.brain.next_deadline(), Some(at));
    decided.brain.host_mut().set_time(at);
    ticked.brain.host_mut().set_time(at);
    decided.send(Input::Action(Action::Decide {
        request_id: "r1-1".to_owned(),
        value: "maybe".to_owned(),
    }));
    ticked.send(Input::Timer);
    assert_eq!(decided.views, ticked.views);
    assert_eq!(decided.cat, ticked.cat);
    assert_eq!(decided.methods(), ["hideBubble", "update"]);
    assert_eq!(decided.views[0].1, 1);
    assert_eq!(
        decided.cat,
        [
            json!({"type": "stop", "name": "talk"}),
            json!({"type": "stop", "name": "waving"}),
            json!({"type": "pose", "name": "alert", "seconds": 0.25, "ease": "back"}),
        ]
    );
    assert_eq!(decided.brain.next_deadline(), Some(at + Millis(2000)));
    assert_eq!(ticked.brain.next_deadline(), Some(at + Millis(2000)));
    for scene in [&decided, &ticked] {
        assert_eq!(
            scene.world().text("/run/cat/requests/r1-1.json"),
            Some(r#"{"decision":"gone"}"#)
        );
    }
    assert_eq!(decided.probe()["errors"], 0);
}

#[test]
fn a_close_that_names_no_shown_bubble_only_moves_the_engine_on() {
    let at = START + Millis(602_500);
    for id in [None, Some(99)] {
        let mut closed = waiting_for_a_decision(at - Millis(1));
        let mut ticked = waiting_for_a_decision(at - Millis(1));
        closed.brain.host_mut().set_time(at);
        ticked.brain.host_mut().set_time(at);
        closed.send(Input::Action(Action::BubbleClosed { id }));
        ticked.send(Input::Timer);
        assert_eq!(closed.methods(), ["hideBubble", "update"], "{id:?}");
        assert_eq!(closed.views, ticked.views, "{id:?}");
        assert_eq!(closed.cat, ticked.cat, "{id:?}");
    }
}

#[test]
fn two_starts_two_to_the_32_milliseconds_apart_move_the_cat_alike() {
    let snooze = json!({"type": "play", "name": "snooze"});
    let expected: Vec<(i64, Value)> = [7592, 17_836, 25_667, 35_696, 44_850, 54_443]
        .into_iter()
        .map(|at| (at, snooze.clone()))
        .collect();
    let first = timeline(START);
    assert_eq!(
        first[0],
        (
            0,
            json!({"type": "pose", "name": "loaf", "seconds": 0, "ease": "inout"})
        )
    );
    assert_eq!(first[1..], expected);
    assert_eq!(timeline(START + Millis(1 << 32)), first);
    let later = timeline(START + Millis(1));
    assert_ne!(later, first);
    assert_eq!(later[1], (8134, snooze));
}
