use super::{PATHS, act, advance, boot, deliver};
use pacha_core::brain::Action;
use pacha_core::host::Wiring;
use serde_json::json;

const GAME: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const SHOP: &str = "aaaaaaaa-0000-4000-8000-000000000002";

fn prompt(session_id: &str, cwd: &str) -> String {
    json!({
        "hook_event_name": "UserPromptSubmit", "session_id": session_id, "cwd": cwd,
        "prompt": "Fix it",
    })
    .to_string()
}

#[test]
fn a_stopped_brain_leaves_the_bytes_0_9_reads() {
    let mut brain = boot(|world| world.set_wiring(Ok(Wiring::Hooked)));
    let events = PATHS.events.clone();
    let files = [
        ("1.json", prompt(GAME, "/home/demo/Dev/game")),
        ("2.json", prompt(SHOP, "/home/demo/Dev/shop")),
    ];
    for (name, text) in &files {
        brain.host_mut().drop_file(&events, name, text);
    }
    deliver(&mut brain);
    advance(&mut brain, 0);
    advance(&mut brain, 5_000);
    let rename = Action::Rename {
        session_id: GAME.to_owned(),
        name: "Boutique".to_owned(),
    };
    act(&mut brain, rename);
    advance(&mut brain, 0);
    let coat = Action::Coat {
        value: "ginger".to_owned(),
    };
    act(&mut brain, coat);
    advance(&mut brain, 0);
    let later = brain.host().time();
    brain.stop(later);

    let host = brain.host();
    for (path, frozen) in [
        (
            &PATHS.snapshot,
            include_str!("../../data/read-by-0.9/state.json"),
        ),
        (
            &PATHS.names,
            include_str!("../../data/read-by-0.9/names.json"),
        ),
        (
            &PATHS.prefs,
            include_str!("../../data/read-by-0.9/prefs.json"),
        ),
    ] {
        let text = host.text(path).unwrap_or_default();
        assert!(text == frozen, "{path}: {text}");
    }
}
