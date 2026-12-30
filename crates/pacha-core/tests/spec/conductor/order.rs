use super::{A, PATHS, advance, boot, deliver, hook, outputs, process, record, running};
use pacha_core::basics;
use pacha_core::brain::Output;
use pacha_core::engine::Mood;
use pacha_core::host::{ChangeKind, Wiring};
use pacha_core::memory::{Operation, T0};
use pacha_core::reader::ProcState;
use serde_json::{Value, json};

fn calls(outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::View(board) => {
                let sessions: Vec<Value> = board
                    .view
                    .sessions
                    .iter()
                    .map(|line| {
                        json!([
                            &line.id.as_str()[..1],
                            line.state,
                            line.context_pct.map_or(Value::Null, basics::number)
                        ])
                    })
                    .collect();
                let badge = json!(board.view.badge);
                Some(format!("update({}, badge={badge})", Value::from(sessions)))
            }
            Output::ShowBubble(bubble) => Some(format!(
                "showBubble({}, id={}, session={})",
                bubble.kind.name(),
                bubble.id,
                bubble
                    .session_id
                    .as_ref()
                    .map_or("undefined", |id| &id.as_str()[..1])
            )),
            Output::HideBubble(id) => Some(format!("hideBubble({id})")),
            Output::Create(_) => Some("create".to_owned()),
            Output::Prefs(prefs) => Some(format!(
                "applyPrefs(hooked={}, outdated={})",
                json!(prefs.hooked),
                prefs.outdated
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_dead_process_hides_a_bubble_shown_in_the_same_pump() {
    let mut brain = boot(|world| {
        world.put(&PATHS.user_settings, r#"{"settleMs":0}"#);
        world.set_process(101, Some(process(ProcState::Missing)));
    });
    outputs(&mut brain);
    brain.host_mut().put(
        &format!("{}/101.json", PATHS.registry),
        &record(
            A,
            101,
            json!({"status": "waiting", "waitingFor": "permission prompt", "statusUpdatedAt": T0.0}),
        ),
    );
    brain
        .host_mut()
        .emit(&PATHS.registry, "101.json", ChangeKind::Written);
    deliver(&mut brain);
    advance(&mut brain, 200);
    let seen = outputs(&mut brain);
    assert_eq!(
        calls(&seen),
        [
            "showBubble(permission, id=1, session=a)",
            r#"update([["a","permission",null]], badge={"count":1,"tone":"urgent"})"#,
            "hideBubble(1)",
            "update([], badge=null)",
        ]
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
    let report = brain.host().json(&PATHS.health).expect("health.json");
    assert_eq!(report["bubble"], json!(false), "the engine has no bubble");
    assert_eq!(report["registry"], json!(1));
}

#[test]
fn a_status_read_in_the_same_round_as_the_engine_reaches_it_after_the_tick() {
    let mut brain = boot(|world| {
        world.put(
            &format!("{}/{A}.json", PATHS.status),
            &json!({"session_id": A, "context_window": {"used_percentage": 60}}).to_string(),
        );
    });
    brain.host_mut().drop_file(
        &PATHS.events,
        "1.json",
        &hook(A, "UserPromptSubmit", json!({"prompt": "x"})),
    );
    deliver(&mut brain);
    advance(&mut brain, 500);
    brain.host_mut().drop_file(
        &PATHS.events,
        "2.json",
        &hook(
            A,
            "PermissionRequest",
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
        ),
    );
    deliver(&mut brain);
    outputs(&mut brain);
    advance(&mut brain, 700);
    let seen = outputs(&mut brain);
    assert_eq!(
        calls(&seen),
        [
            "showBubble(permission, id=1, session=a)",
            r#"update([["a","permission",null]], badge={"count":1,"tone":"urgent"})"#,
            r#"update([["a","permission",60]], badge={"count":1,"tone":"urgent"})"#,
        ]
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}

#[test]
fn a_fifth_write_error_makes_the_cat_sick_after_the_pump() {
    let mut brain = boot(|_| {});
    brain.host_mut().fail(Operation::WriteText, &PATHS.health);
    let dump = r#"{"pacha":"dump"}"#;
    for n in 1..=4 {
        brain
            .host_mut()
            .drop_file(&PATHS.events, &format!("{n}.json"), dump);
    }
    deliver(&mut brain);
    advance(&mut brain, 100);
    let (_, errors, _) = running(&brain);
    assert_eq!(errors, 4);
    outputs(&mut brain);
    brain.host_mut().drop_file(&PATHS.events, "5.json", dump);
    deliver(&mut brain);
    advance(&mut brain, 100);
    let seen = outputs(&mut brain);
    assert_eq!(
        calls(&seen),
        [
            "update([], badge=null)",
            "showBubble(sick, id=1, session=undefined)",
            "update([], badge=null)",
        ]
    );
    let moods: Vec<Mood> = seen
        .iter()
        .filter_map(|output| match output {
            Output::View(board) => Some(board.view.mood),
            _ => None,
        })
        .collect();
    assert_eq!(moods, [Mood::Calm, Mood::Sick]);
    let (alive, errors, last_error) = running(&brain);
    assert_eq!(errors, 5);
    assert_eq!(
        last_error.as_deref(),
        Some("simulated failure: writeText /run/pacha/health.json")
    );
    assert!(alive);
    brain.stop(brain.host().time());
}

#[test]
fn the_hookup_question_comes_before_the_process_check_at_start() {
    let mut brain = boot(|world| {
        world.put(&PATHS.user_settings, r#"{"settleMs":0}"#);
        world.put(
            &format!("{}/101.json", PATHS.registry),
            &record(A, 101, json!({})),
        );
        world.set_process(101, Some(process(ProcState::Missing)));
        world.set_wiring(Ok(Wiring::Unhooked));
    });
    let seen = outputs(&mut brain);
    assert_eq!(
        calls(&seen),
        [
            "create",
            r#"update([["a","idle",null]], badge=null)"#,
            "applyPrefs(hooked=false, outdated=false)",
            "showBubble(hookup, id=1, session=undefined)",
            r#"update([["a","idle",null]], badge=null)"#,
            "update([], badge=null)",
            "update([], badge=null)",
        ]
    );
    let (_, errors, last_error) = running(&brain);
    assert_eq!(errors, 0, "{last_error:?}");
    brain.stop(brain.host().time());
}
