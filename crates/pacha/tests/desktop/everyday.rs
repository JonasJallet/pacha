use serde_json::json;

use crate::cat::Cat;
use crate::clock::{need, pause, wait};
use crate::measure::{japanese_font, private_memory, processor, spent_since, threads};
use crate::rect::{Rect, beside, usual_corner};
use crate::scene::{FIRST, SECOND, Scene};

const AWAY: (f64, f64) = (200.0, 200.0);
const REST: u64 = 20;

pub(crate) fn play(scene: &Scene) {
    let mut cat = scene.launch("cat");
    pause(800);
    let place = scene.cat_place();
    sits_in_its_corner(scene, place);
    welcomes(scene, &cat, place);
    follows_the_sessions(scene, &cat);
    opens_its_board(scene, &cat, place);
    changes_the_pointer(scene, &cat, place);
    lives_with_a_window(scene, &cat, place);
    is_petted(scene, place);
    rests(scene, &cat);
    scene.check("the cat is still running", cat.is_running(), ());
    let errors = cat.errors();
    scene.check("no error in the cat's trace", errors.is_empty(), errors);
}

fn sits_in_its_corner(scene: &Scene, place: Rect) {
    let desk = &scene.desk;
    let screen = desk.screens()[0];
    let window = desk.cat().unwrap().window;
    scene.check(
        "the cat sits on the bottom edge of the screen",
        place.bottom() == screen.bottom(),
        place,
    );
    scene.check(
        "on the right, with its margin",
        place.right() == usual_corner(screen.right()),
        place,
    );
    let kind = "_NET_WM_WINDOW_TYPE";
    let dock = desk.has(window, kind, "_NET_WM_WINDOW_TYPE_DOCK");
    scene.check("it is a dock for the desktop", dock, ());
    let skipped = !desk.is_managed(window);
    scene.check("it is not in the taskbar", skipped, ());
    let quiet = !desk.has_keyboard(window);
    scene.check("it did not take the keyboard", quiet, ());
}

fn welcomes(scene: &Scene, cat: &Cat, place: Rect) {
    let screen = scene.desk.screens()[0];
    need(8000, "the welcome bubble", || scene.has_panel());
    pause(900);
    let hello = scene.desk.panel().unwrap().place;
    scene.check(
        "the bubble is above the cat",
        hello.bottom() <= place.y + place.height / 2 && hello.y >= 0,
        hello,
    );
    scene.check(
        "it does not overflow the screen",
        hello.x >= 0 && hello.right() <= screen.right(),
        hello,
    );
    scene.picture("1-welcome");
    let cross = cat.control("Fermer");
    let in_the_corner = |cross: Rect| cross.right() > hello.width - 40 && cross.y < 30;
    scene.check(
        "the bubble has its cross at the top right",
        cross.is_some_and(in_the_corner),
        (cross, hello),
    );
    scene.click_on(cat, "Fermer");
    let closed = wait(4000, || !scene.has_panel());
    scene.check("the cross closes the bubble", closed, ());
    pause(1600);
}

fn follows_the_sessions(scene: &Scene, cat: &Cat) {
    let prompt = json!({"prompt": "x", "session_title": "Invoice migration"});
    scene.tell("UserPromptSubmit", FIRST, prompt);
    pause(400);
    scene.picture("2-at-work");
    let _question = scene.ask(FIRST, "Bash", &json!({"command": "npm run build"}));
    need(8000, "the permission bubble", || scene.has_panel());
    pause(1200);
    scene.picture("3-permission");
    let there = ["Vu", "Refuser", "Valider"].map(|label| cat.control(label).is_some());
    scene.check(
        "the permission bubble shows \"Vu\", \"Refuser\" and \"Valider\"",
        there == [true; 3],
        there,
    );
    scene.click_on(cat, "Vu");
    let closed = wait(4000, || !scene.has_panel());
    scene.check("\"Vu\" closes the permission bubble", closed, ());
    pause(1500);
    let message = "I fixed the shader.\n\nEverything compiles.";
    let facts = json!({"cwd": "/home/demo/Dev/game", "last_assistant_message": message});
    scene.tell("Stop", SECOND, facts);
    need(8000, "the end of turn bubble", || scene.has_panel());
    pause(700);
    scene.picture("4-joy");
    pause(1800);
    scene.picture("5-end-of-turn");
}

fn opens_its_board(scene: &Scene, cat: &Cat, place: Rect) {
    let hand = &scene.hand;
    let boards = || cat.count("control \"Quitter\"");
    hand.click(place.body());
    let opened = wait(3000, || boards() > 0);
    pause(600);
    scene.picture("6-board");
    let board = scene.desk.panel().map(|panel| panel.place);
    let high = board.is_some_and(|board| board.height > 120);
    scene.check("a click on the cat opens the board", opened && high, board);

    hand.click(place.body());
    pause(900);
    let badge = cat.lines("badge ").pop();
    let badge = badge.map(|line| crate::cat::numbers(line.split_once(" at ").unwrap().1));
    scene.check("the badge is shown next to the cat", badge.is_some(), ());
    if let Some(badge) = badge {
        let before = boards();
        hand.click(beside(place.at(0.0, 0.0), (badge[0], badge[1])));
        let opened = wait(3000, || boards() > before);
        scene.check("a click on the badge opens the board", opened, badge);
        scene.picture("6b-board-through-the-badge");
        hand.click(place.body());
        pause(600);
    }
}

fn changes_the_pointer(scene: &Scene, cat: &Cat, place: Rect) {
    scene.hand.move_to(AWAY, 400);
    let mark = cat.mark();
    scene.hand.move_to(place.body(), 600);
    let shown = cat.since(mark).contains("cursor: hand\n");
    scene.check("over the cat, the pointer is a hand", shown, ());
    scene.hand.move_to(AWAY, 600);
    let pointer = cat.lines("cursor: ").pop();
    let back = pointer.as_deref() == Some("[pacha] cursor: arrow");
    scene.check("away from the cat, the arrow comes back", back, pointer);
}

fn lives_with_a_window(scene: &Scene, cat: &Cat, place: Rect) {
    let desk = &scene.desk;
    let screen = desk.screens()[0];
    let window = desk.cat().unwrap().window;
    let behind = Rect {
        x: screen.right() - 560,
        y: screen.bottom() - 360,
        width: 500,
        height: 340,
    };
    let other = desk.open_window("Neighbour", behind);
    let is_there = || desk.stacking().contains(&other);
    need(8000, "the other window", is_there);
    pause(600);
    desk.put(other, behind);
    desk.activate(other);
    let focused = wait(3000, || desk.has_keyboard(other));
    scene.check("the other window has the keyboard", focused, ());
    let in_front = |ours| {
        let order = desk.stacking();
        let rank = |wanted| order.iter().position(|window| *window == wanted);
        rank(ours) > rank(other)
    };
    let stays = in_front(window);
    scene.check("the cat stays in front of an ordinary window", stays, ());
    scene.hand.click(place.body());
    pause(500);
    scene.check(
        "a click on the cat does not give it the keyboard",
        desk.has_keyboard(other),
        (),
    );
    let empty = (f64::from(place.x) + 6.0, f64::from(place.bottom()) - 60.0);
    let under = desk.receiver(empty);
    scene.check(
        "the empty space around the cat lets the mouse through",
        under == Some(other),
        (under, other),
    );
    let on_the_cat = desk.receiver(place.body());
    scene.check(
        "the cat itself receives it",
        on_the_cat == Some(window),
        (on_the_cat, window),
    );
    scene.picture("7-in-front-of-a-window");
    scene.close_panel(cat);
    desk.fill_the_screen(other, true);
    let filled = wait(3000, || desk.place(other) == Some(screen));
    pause(600);
    let stays = in_front(window);
    let is = "the cat stays in front of a fullscreen window";
    scene.check(is, filled && stays, (filled, stays));
    scene.open_board(cat);
    let board = desk.panel().unwrap();
    let shown = in_front(board.window);
    scene.check("its board too", shown, ());
    let stuck = desk.has(board.window, "_NET_WM_STATE", "_NET_WM_STATE_STICKY");
    scene.check("the board is on every workspace", stuck, ());
    scene.hand.click(board.place.at(0.5, 0.1));
    pause(500);
    scene.check(
        "a click on the board leaves the keyboard to the fullscreen window",
        desk.has_keyboard(other),
        (),
    );
    scene.picture("7b-in-front-of-a-fullscreen-window");
    scene.close_panel(cat);
    desk.fill_the_screen(other, false);
    pause(600);
    desk.close(other);
    pause(600);
}

fn is_petted(scene: &Scene, place: Rect) {
    let head = place.at(0.5, 0.55);
    for step in 0..14 {
        let side = if step % 2 == 0 { -22.0 } else { 22.0 };
        scene.hand.move_to(beside(head, (side, 0.0)), 70);
    }
    pause(500);
    scene.picture("8-petted");
    scene.hand.move_to(AWAY, 200);
}

fn rests(scene: &Scene, cat: &Cat) {
    pause(4000);
    let pid = cat.pid();
    let (before, by_thread) = (processor(pid), threads(pid));
    pause(REST * 1000);
    let spent = processor(pid) - before;
    let by_thread = spent_since(&by_thread, pid);
    scene.note("hundredths of a second spent, by thread", by_thread);
    scene.note("private memory (KB)", private_memory(pid));
    let font = japanese_font(pid);
    scene.check(
        "the Japanese font is mapped, not copied: less than 2 MB read",
        font.is_none_or(|read| read < 2048),
        font,
    );
    let share = spent as f64 / REST as f64;
    scene.note("share of a core at rest (%)", share);
    scene.check("at rest, the cat uses at most 14 % of a core", share <= 14.0, share);
    let drawn = cat.lines("drawing at ").into_iter().rev().take(3);
    let drawn: Vec<f64> = drawn
        .filter_map(|line| crate::cat::numbers(line.split_once("s: ")?.1).first().copied())
        .collect();
    scene.check(
        "at rest, it still breathes smoothly: 18 pictures a second at least",
        !drawn.is_empty() && drawn.iter().all(|drawn| *drawn >= 90.0),
        drawn,
    );
    let reads: Vec<f64> = cat
        .lines("work areas read ")
        .iter()
        .rev()
        .take(3)
        .filter_map(|line| crate::cat::numbers(line.split_once("read ")?.1).first().copied())
        .collect();
    scene.check(
        "at rest, the work areas are not read again on every frame",
        !reads.is_empty() && reads.iter().all(|reads| *reads <= 2.0),
        reads,
    );
    let player = scene.has_a_player();
    scene.check("at rest, no sound player is left", !player, ());
    scene.picture("9-at-rest");
}
