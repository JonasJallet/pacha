use super::moves::{Class, Dropped, Move};
use super::play::play_rust;
use super::{RustSide, agree_at};
use pacha_core::brain::Action;
use pacha_core::memory::T0;
use pacha_core::time::Millis;
use pacha_oracle::brain::JsBrain;
use pacha_oracle::desk::{VERSION, default_world, paths};
use serde_json::json;

const GAME: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const SHOP: &str = "aaaaaaaa-0000-4000-8000-000000000002";

fn prompt(name: &str, session_id: &str, cwd: &str) -> Dropped {
    let text = json!({
        "hook_event_name": "UserPromptSubmit", "session_id": session_id, "cwd": cwd,
        "prompt": "Fix it",
    });
    Dropped {
        name: name.into(),
        text: text.to_string(),
        class: Class::Hook,
        request: None,
        full: None,
    }
}

#[test]
fn the_javascript_brain_reads_the_files_the_rust_brain_left() {
    let mut side = RustSide::start(default_world(T0), T0);
    let dropped = Move::Drop(vec![
        prompt("1.json", GAME, "/home/demo/Dev/game"),
        prompt("2.json", SHOP, "/home/demo/Dev/shop"),
    ]);
    let t = T0 + Millis(5_000);
    let moves = [
        (dropped, T0),
        (Move::Advance(t), t),
        (
            Move::Action(Action::Rename {
                session_id: GAME.into(),
                name: "Boutique".into(),
            }),
            t,
        ),
        (
            Move::Action(Action::Coat {
                value: "ginger".into(),
            }),
            t,
        ),
        (Move::Stop, t),
    ];
    for (mv, now) in &moves {
        assert!(!play_rust(&mut side, mv, *now), "stuck on {mv:?}");
    }

    let p = paths();
    let kept = [&p.snapshot, &p.names, &p.prefs];
    let left: Vec<(String, String)> = side
        .brain
        .host()
        .files()
        .into_iter()
        .filter(|(path, _)| kept.contains(&path))
        .collect();
    assert_eq!(left.len(), kept.len(), "{left:?}");
    let frozen = [
        (
            &p.snapshot,
            include_str!("../../../../core/tests/data/read-by-0.9/state.json"),
        ),
        (
            &p.names,
            include_str!("../../../../core/tests/data/read-by-0.9/names.json"),
        ),
        (
            &p.prefs,
            include_str!("../../../../core/tests/data/read-by-0.9/prefs.json"),
        ),
    ];
    for (path, text) in &left {
        let (_, expected) = frozen.iter().find(|(name, _)| **name == *path).unwrap();
        assert!(text == expected, "{path}: {text}");
    }
    let t1 = T0 + Millis(60_000);
    let (mut world_js, mut world_rust) = (default_world(t1), default_world(t1));
    for (path, text) in &left {
        world_js.put(path, text);
        world_rust.put(path, text);
    }

    let mut javascript = JsBrain::new(world_js);
    javascript.start(&paths(), VERSION, t1).unwrap();
    let mut rust = RustSide::start(world_rust, t1);
    let seen = agree_at(&mut javascript, &mut rust, "after a downgrade");
    let sessions = seen["board"]["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2, "{sessions:?}");
    let game = sessions.iter().find(|line| line["id"] == GAME).unwrap();
    assert_eq!(game["nickname"], "Boutique");
    assert_eq!(seen["views"][0][0], "create");
    assert_eq!(seen["views"][0][1]["prefs"]["coat"], "ginger");
}
