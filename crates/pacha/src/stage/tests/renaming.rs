use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::Action;
use pacha_core::languages;
use serde_json::json;

use super::press;
use crate::stage::board::{Renaming, TableView, board_holds, bubble_waits, keep_renaming, table};
use crate::stage::input::quiet_keys;
use crate::stage::panel::PANEL_WIDTH;
use crate::stage::widgets::panel_icons;

pub(super) struct Frame {
    controls: Vec<(String, egui::Rect)>,
    pub(super) actions: Vec<Action>,
    focus: bool,
    height: f32,
}

fn two() -> serde_json::Value {
    json!({"sessions": [
        {"id": "s1", "name": "shop", "nickname": null, "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"},
        {"id": "s2", "name": "pacha", "nickname": null, "state": "busy", "seen": true, "label": "Travaille", "sinceText": "3 min"},
    ]})
}

thread_local! {
    #[expect(clippy::type_complexity, reason = "test cache")]
    static BOARDS: std::cell::RefCell<Vec<(String, egui::Context, Vec<egui::TextureHandle>, crate::stage::widgets::PanelIcons)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn drive(
    language: &str,
    state: &serde_json::Value,
    renaming: &mut Option<Renaming>,
    frames: Vec<Vec<egui::Event>>,
) -> Vec<Frame> {
    let texts = Texts::new(language);
    let (ctx, icons) = BOARDS.with(|boards| {
        let mut boards = boards.borrow_mut();
        if !boards.iter().any(|(known, ..)| known == language) {
            let ctx = egui::Context::default();
            let (handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
            boards.push((language.to_string(), ctx, handles, icons));
        }
        let (_, ctx, _, icons) = boards
            .iter()
            .find(|(known, ..)| known == language)
            .expect("board");
        (ctx.clone(), *icons)
    });
    let view = TableView {
        state,
        tail_x: 150.0,
        moved: true,
        yarn_allowed: true,
        texts: &texts,
        icons: &icons,
    };
    let mut runs = Vec::new();
    for events in std::iter::once(Vec::new()).chain(frames) {
        let mut frame = None;
        let focused = !events.contains(&egui::Event::WindowFocused(false));
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                focused,
                ..Default::default()
            },
            |ui| {
                quiet_keys(ui.ctx(), renaming.is_some());
                let outcome = table(ui, &view, renaming);
                frame = Some(Frame {
                    controls: outcome.controls,
                    actions: outcome.actions,
                    focus: outcome.focus,
                    height: outcome.height,
                });
            },
        );
        output.textures_delta.clear();
        runs.push(frame.expect("a frame"));
    }
    runs
}

fn at(frame: &Frame, label: &str) -> egui::Pos2 {
    frame
        .controls
        .iter()
        .find(|(known, _)| known == label)
        .unwrap_or_else(|| panic!("{label} in {:?}", frame.controls))
        .1
        .center()
}

fn has(frame: &Frame, start: &str) -> bool {
    frame
        .controls
        .iter()
        .any(|(label, _)| label.starts_with(start))
}

pub(super) fn key(key: egui::Key) -> Vec<egui::Event> {
    vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    }]
}

fn open_field(
    language: &str,
    state: &serde_json::Value,
    renaming: &mut Option<Renaming>,
) -> Vec<Frame> {
    let first = drive(language, state, renaming, Vec::new());
    let row = at(&first[0], "row shop");
    let hovered = drive(
        language,
        state,
        renaming,
        vec![vec![egui::Event::PointerMoved(row)]],
    );
    let pencil = at(
        &hovered[1],
        &format!("{} shop", Texts::new(language).get("table.rename")),
    );
    drive(
        language,
        state,
        renaming,
        vec![
            vec![egui::Event::PointerMoved(row)],
            press(egui::PointerButton::Primary, pencil, true),
            press(egui::PointerButton::Primary, pencil, false),
            Vec::new(),
        ],
    )
}

fn renames(frames: &[Frame]) -> Vec<Action> {
    frames
        .iter()
        .flat_map(|frame| {
            frame
                .actions
                .iter()
                .filter(|action| matches!(action, Action::Rename { .. }))
                .cloned()
        })
        .collect()
}

fn renamed(name: &str) -> Vec<Action> {
    vec![Action::Rename {
        session_id: "s1".into(),
        name: name.into(),
    }]
}

#[test]
fn the_pencil_only_shows_while_the_row_is_hovered() {
    let mut renaming = None;
    let first = drive("fr", &two(), &mut renaming, Vec::new());
    assert!(!has(&first[0], "Renommer"), "{:?}", first[0].controls);
    let row = at(&first[0], "row shop");
    let hovered = drive(
        "fr",
        &two(),
        &mut renaming,
        vec![vec![egui::Event::PointerMoved(row)]],
    );
    let pencil = hovered[1]
        .controls
        .iter()
        .find(|(label, _)| label == "Renommer shop")
        .expect("pencil")
        .1;
    assert!(!has(&hovered[1], "Renommer pacha"));
    assert!(
        pencil.center().x > row.x && pencil.right() <= PANEL_WIDTH,
        "{pencil:?}"
    );
}

#[test]
fn the_pencil_opens_the_field_and_asks_for_the_keyboard() {
    let mut renaming = None;
    let frames = open_field("fr", &two(), &mut renaming);
    assert_eq!(
        renaming
            .as_ref()
            .map(|open| (open.session.as_str(), open.draft.as_str())),
        Some(("s1", "shop"))
    );
    assert_eq!(frames.iter().filter(|frame| frame.focus).count(), 1);
    assert!(
        has(frames.last().unwrap(), "Surnom"),
        "{:?}",
        frames.last().unwrap().controls
    );
}

#[test]
fn enter_sends_the_nickname_and_escape_sends_nothing() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let typed = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    assert_eq!(renames(&typed), renamed("Boutique"));
    assert!(renaming.is_none());
    open_field("fr", &state, &mut renaming);
    let cancelled = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            key(egui::Key::Escape),
            Vec::new(),
        ],
    );
    assert!(renames(&cancelled).is_empty(), "{:?}", renames(&cancelled));
    assert!(renaming.is_none());
}

#[test]
fn a_click_elsewhere_in_the_board_keeps_what_was_typed() {
    let state = two();
    let mut renaming = None;
    let opened = open_field("fr", &state, &mut renaming);
    let elsewhere = at(opened.last().unwrap(), "row pacha");
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            press(egui::PointerButton::Primary, elsewhere, true),
            press(egui::PointerButton::Primary, elsewhere, false),
            Vec::new(),
        ],
    );
    assert_eq!(renames(&frames), renamed("Boutique"));
    assert!(renaming.is_none());
}

#[test]
fn validating_the_name_unchanged_sends_nothing() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![key(egui::Key::Enter), Vec::new()],
    );
    assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
    assert!(renaming.is_none());
}

#[test]
fn the_field_is_cut_at_thirty_two_characters() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("é".repeat(40))],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    assert_eq!(renames(&frames), renamed(&"é".repeat(32)));
}

#[test]
fn the_board_keeps_its_height_and_width_while_renaming() {
    for language in languages::ALL.map(|language| language.code) {
        let state = two();
        let mut renaming = None;
        let before = drive(language, &state, &mut renaming, Vec::new());
        let during = open_field(language, &state, &mut renaming);
        let last = during.last().unwrap();
        assert!(
            (before[0].height - last.height).abs() < 0.5,
            "{language}: {} then {}",
            before[0].height,
            last.height
        );
        for (label, rect) in &last.controls {
            assert!(
                rect.right() <= PANEL_WIDTH,
                "{language}: {label} ends at {}",
                rect.right()
            );
        }
    }
}

#[test]
fn in_discreet_mode_there_is_no_pencil() {
    let mut state = two();
    state["discreet"] = json!(true);
    let mut renaming = None;
    let first = drive("fr", &state, &mut renaming, Vec::new());
    let row = at(&first[0], "row shop");
    let hovered = drive(
        "fr",
        &state,
        &mut renaming,
        vec![vec![egui::Event::PointerMoved(row)]],
    );
    assert!(!has(&hovered[1], "Renommer"), "{:?}", hovered[1].controls);
}

#[test]
fn the_field_follows_its_session_not_its_row() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let swapped = json!({"sessions": [state["sessions"][1].clone(), state["sessions"][0].clone()]});
    let frames = drive("fr", &swapped, &mut renaming, vec![Vec::new()]);
    let field = at(frames.last().unwrap(), "Surnom");
    let other = at(frames.last().unwrap(), "row pacha");
    assert!(
        field.y > other.y,
        "the field stays on the row of s1, now second: {field:?} {other:?}"
    );
    let gone = json!({"sessions": [state["sessions"][1].clone()]});
    let frames = drive("fr", &gone, &mut renaming, vec![Vec::new()]);
    assert!(renaming.is_none());
    assert_eq!(renames(&frames), [] as [Action; 0]);
}

#[test]
fn leaving_for_another_window_keeps_what_was_typed() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            vec![egui::Event::WindowFocused(false)],
            Vec::new(),
        ],
    );
    assert_eq!(renames(&frames), renamed("Boutique"));
    assert!(renaming.is_none());
}

#[test]
fn the_field_waits_for_the_keyboard_before_leaving_counts() {
    let state = two();
    let mut renaming = Some(Renaming {
        session: "s1".into(),
        draft: "shop".into(),
        fresh: true,
        held: false,
    });
    let texts = Texts::new("fr");
    let ctx = egui::Context::default();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let view = TableView {
        state: &state,
        tail_x: 150.0,
        moved: true,
        yarn_allowed: true,
        texts: &texts,
        icons: &icons,
    };
    let mut actions = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                focused: false,
                ..Default::default()
            },
            |ui| {
                actions.extend(table(ui, &view, &mut renaming).actions);
            },
        );
        output.textures_delta.clear();
    }
    assert!(actions.is_empty(), "{actions:?}");
    assert!(renaming.as_ref().is_some_and(|open| !open.held));
}

#[test]
fn the_keyboard_stays_harmless_after_enter() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            key(egui::Key::Enter),
        ],
    );
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("ls -la".into())],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    assert!(
        frames.iter().all(|frame| frame.actions.is_empty()),
        "{:?}",
        frames
            .iter()
            .map(|frame| &frame.actions)
            .collect::<Vec<_>>()
    );
    assert!(renaming.is_none());
}

#[test]
fn the_cross_cancels_what_was_typed() {
    let state = two();
    let mut renaming = None;
    let opened = open_field("fr", &state, &mut renaming);
    let cross = at(opened.last().unwrap(), "Fermer");
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            press(egui::PointerButton::Primary, cross, true),
            press(egui::PointerButton::Primary, cross, false),
            Vec::new(),
        ],
    );
    assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
}

#[test]
fn tab_and_enter_after_renaming_click_nothing() {
    let mut state = two();
    state["sessions"][1]["state"] = json!("permission");
    state["sessions"][1]["seen"] = json!(false);
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    let mut keys = Vec::new();
    for _ in 0..12 {
        keys.extend([
            key(egui::Key::Tab),
            key(egui::Key::Enter),
            key(egui::Key::Space),
        ]);
    }
    let frames = drive("fr", &state, &mut renaming, keys);
    assert!(
        frames.iter().all(|frame| frame.actions.is_empty()),
        "{:?}",
        frames
            .iter()
            .map(|frame| &frame.actions)
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_bubble_waits_while_a_nickname_is_typed() {
    assert!(bubble_waits(Some(&Renaming::default())));
    assert!(!bubble_waits(None));
}

#[test]
fn a_renamed_session_offers_its_nickname_to_edit() {
    let state = json!({"sessions": [{"id": "s1", "name": "Boutique", "nickname": "Boutique", "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"},
            {"id": "s2", "name": "pacha", "nickname": null, "state": "busy", "seen": true, "label": "Travaille", "sinceText": "3 min"}]});
    let mut renaming = None;
    let first = drive("fr", &state, &mut renaming, Vec::new());
    let row = at(&first[0], "row Boutique");
    let hovered = drive(
        "fr",
        &state,
        &mut renaming,
        vec![vec![egui::Event::PointerMoved(row)]],
    );
    let pencil = at(&hovered[1], "Renommer Boutique");
    drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::PointerMoved(row)],
            press(egui::PointerButton::Primary, pencil, true),
            press(egui::PointerButton::Primary, pencil, false),
        ],
    );
    assert_eq!(
        renaming.as_ref().map(|open| open.draft.as_str()),
        Some("Boutique")
    );
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![key(egui::Key::Enter), Vec::new()],
    );
    assert_eq!(renames(&frames), [] as [Action; 0]);
}

#[test]
fn an_emptied_field_takes_the_nickname_away() {
    let mut state = two();
    for (nickname, wanted) in [(None, Vec::new()), (Some("shop"), renamed(""))] {
        state["sessions"][0]["nickname"] = json!(nickname);
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        renaming.as_mut().unwrap().draft.clear();
        let frames = vec![key(egui::Key::Enter), Vec::new()];
        let frames = drive("fr", &state, &mut renaming, frames);
        assert_eq!(renames(&frames), wanted, "emptied, nickname {nickname:?}");
        assert!(renaming.is_none(), "closed, nickname {nickname:?}");
    }
}

#[test]
fn the_board_stays_open_while_renaming() {
    let typing = Some(Renaming {
        held: true,
        ..Renaming::default()
    });
    let waiting = Some(Renaming {
        held: false,
        ..Renaming::default()
    });
    assert!(board_holds(true, None));
    assert!(board_holds(false, typing.as_ref()));
    assert!(!board_holds(false, None));
    assert!(
        !board_holds(false, waiting.as_ref()),
        "without the keyboard, the board closes as usual"
    );
}

#[test]
fn no_other_pencil_shows_while_a_name_is_typed() {
    let state = two();
    let mut renaming = None;
    let opened = open_field("fr", &state, &mut renaming);
    let other = at(opened.last().unwrap(), "row pacha");
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![vec![egui::Event::PointerMoved(other)], Vec::new()],
    );
    assert!(
        !has(frames.last().unwrap(), "Renommer"),
        "{:?}",
        frames.last().unwrap().controls
    );
}

#[test]
fn a_cut_claude_name_is_offered_without_its_ellipsis() {
    let state = json!({"sessions": [{"id": "s1", "name": "Corriger la connexion du…", "nickname": null, "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"}]});
    let mut renaming = None;
    let first = drive("fr", &state, &mut renaming, Vec::new());
    let row = at(&first[0], "row Corriger la connexion du…");
    let hovered = drive(
        "fr",
        &state,
        &mut renaming,
        vec![vec![egui::Event::PointerMoved(row)]],
    );
    let pencil = at(&hovered[1], "Renommer Corriger la connexion du…");
    drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::PointerMoved(row)],
            press(egui::PointerButton::Primary, pencil, true),
            press(egui::PointerButton::Primary, pencil, false),
        ],
    );
    assert_eq!(
        renaming.as_ref().map(|open| open.draft.as_str()),
        Some("Corriger la connexion du")
    );
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![key(egui::Key::Enter), Vec::new()],
    );
    assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
}

#[test]
fn a_pasted_tab_becomes_a_space() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let frames = drive(
        "fr",
        &state,
        &mut renaming,
        vec![
            vec![egui::Event::Paste("Bou\ttique".into())],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    assert_eq!(renames(&frames), renamed("Bou tique"));
}

#[test]
fn discreet_mode_closes_the_field() {
    let state = two();
    let mut renaming = None;
    open_field("fr", &state, &mut renaming);
    let mut discreet = state.clone();
    discreet["discreet"] = json!(true);
    let frames = drive(
        "fr",
        &discreet,
        &mut renaming,
        vec![
            vec![egui::Event::Text("Boutique".into())],
            key(egui::Key::Enter),
            Vec::new(),
        ],
    );
    assert!(renaming.is_none());
    assert!(!has(frames.last().unwrap(), "Surnom"));
    assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
}

#[test]
fn closing_the_board_cancels_the_renaming() {
    let open = || {
        Some(Renaming {
            session: "s1".into(),
            draft: "Bout".into(),
            fresh: false,
            held: true,
        })
    };
    for (menu, page, kept) in [
        (true, false, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut renaming = open();
        keep_renaming(&mut renaming, menu, page);
        assert_eq!(renaming.is_some(), kept, "menu {menu}, page {page}");
    }
}
