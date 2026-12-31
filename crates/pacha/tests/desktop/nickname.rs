use std::env;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::cat::{Cat, labels};
use crate::clock::{need, pause, wait};
use crate::hand::{ENTER, SHIFT};
use crate::rect::Rect;
use crate::scene::{FIRST, Scene};

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    scene.write_prefs(&json!({"hookupAsked": true}));
    let runtime = env::var_os("XDG_RUNTIME_DIR").unwrap();
    fs::create_dir_all(Path::new(&runtime).join("pacha/events")).unwrap();
    scene.tell("SessionStart", FIRST, json!({"source": "startup"}));
    scene.tell("UserPromptSubmit", FIRST, json!({"prompt": "x"}));
    let done = json!({"last_assistant_message": "Fini."});
    scene.tell("Stop", FIRST, done);
    let cat = scene.launch("cat");
    pause(2500);
    scene.hand.press_key(SHIFT);
    scene.close_panel(&cat);
    renames_a_session(scene, &cat);
    gives_the_keyboard_back(scene, &cat);
    shows_the_nickname_again(scene, &cat);
    let mut errors = cat.errors();
    cat.kill();

    let cat = scene.launch("cat-again");
    pause(2500);
    scene.close_panel(&cat);
    scene.open_board(&cat);
    let kept = cat.control("row Boutique").is_some();
    scene.check("started again, it still knows the nickname", kept, ());
    keeps_what_was_typed(scene, &cat);
    errors.extend(cat.errors());
    scene.check("no error in the cat's trace", errors.is_empty(), errors);
}

fn nickname(scene: &Scene) -> Value {
    let file = scene.home.join(".local/state/pacha/names.json");
    let names: Value =
        serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default();
    names["names"][FIRST]["name"].clone()
}

fn open_the_field(scene: &Scene, cat: &Cat, name: &str) -> bool {
    scene.hand.move_to(scene.need_spot(cat, &format!("row {name}")), 500);
    let mark = cat.mark();
    scene.click_on(cat, &format!("Renommer {name}"));
    wait(3000, || cat.since(mark).contains("control \"Surnom\""))
}

fn board_has_the_keyboard(scene: &Scene) -> bool {
    let panel = scene.desk.panel();
    panel.is_some_and(|panel| scene.desk.has_keyboard(panel.window))
}

fn renames_a_session(scene: &Scene, cat: &Cat) {
    scene.open_board(cat);
    let row = scene.spot(cat, "row shop");
    let trace = cat.trace();
    scene.check("the board lists the session", row.is_some(), labels(&trace));
    let early = labels(&trace).iter().any(|label| label.starts_with("Renommer"));
    scene.check("no pencil before the mouse is on the row", !early, ());
    scene.hand.move_to(scene.need_spot(cat, "row shop"), 500);
    let pencil = wait(3000, || cat.control("Renommer shop").is_some());
    scene.check("the mouse on the row shows the pencil", pencil, ());
    scene.picture("1-pencil");

    let opened = open_the_field(scene, cat, "shop");
    scene.check("the pencil opens the field", opened, ());
    let asked = cat.says("panel: asks for the keyboard");
    scene.check("the board asks for the keyboard", asked, ());
    let given = wait(3000, || board_has_the_keyboard(scene));
    scene.check("the board gets the keyboard", given, ());
    pause(300);
    scene.hand.type_text("Boutique");
    pause(300);
    scene.picture("2-typed");
    scene.hand.press_key(ENTER);
    let renamed = wait(3000, || cat.control("row Boutique").is_some());
    scene.check("Enter renames the session in the board", renamed, ());
    pause(300);
    scene.picture("3-renamed");
    let kept = wait(3000, || nickname(scene) == "Boutique");
    scene.check("the nickname is kept", kept, nickname(scene));
}

fn gives_the_keyboard_back(scene: &Scene, cat: &Cat) {
    let desk = &scene.desk;
    let place = Rect {
        x: 40,
        y: 80,
        width: 260,
        height: 160,
    };
    let other = desk.open_window("Neighbour", place);
    need(8000, "the other window", || desk.stacking().contains(&other));
    pause(500);
    scene.hand.click(desk.place(other).unwrap().middle());
    let taken = wait(3000, || desk.has_keyboard(other));
    scene.check("the other window takes the keyboard", taken, ());
    scene.click_on(cat, "row Boutique");
    pause(500);
    let left = desk.has_keyboard(other);
    let is = "once the session is renamed, a click on the board leaves it there";
    scene.check(is, left, ());
    desk.close(other);
    pause(300);
}

fn shows_the_nickname_again(scene: &Scene, cat: &Cat) {
    scene.close_panel(cat);
    let mark = cat.mark();
    scene.open_board(cat);
    scene.hand.move_to(scene.need_spot(cat, "row Boutique"), 500);
    let pencil = wait(3000, || cat.since(mark).contains("\"Renommer Boutique\""));
    let field = cat.since(mark).contains("control \"Surnom\"");
    scene.check(
        "opened again, the board has the nickname and no field",
        pencil && !field,
        (pencil, field),
    );
    scene.close_panel(cat);
}

fn keeps_what_was_typed(scene: &Scene, cat: &Cat) {
    let desk = &scene.desk;
    let place = Rect {
        x: 40,
        y: 80,
        width: 260,
        height: 160,
    };
    let other = desk.open_window("Elsewhere", place);
    need(8000, "the other window", || desk.stacking().contains(&other));
    pause(500);
    scene.open_board(cat);
    let opened = open_the_field(scene, cat, "Boutique");
    scene.check("the pencil opens the field again", opened, ());
    wait(3000, || board_has_the_keyboard(scene));
    pause(300);
    scene.hand.type_text("Atelier");
    pause(300);
    let there = desk.place(other).unwrap();
    scene.hand.click(there.middle());
    let taken = wait(3000, || desk.has_keyboard(other));
    scene.check("another window takes the keyboard", taken, ());
    let kept = wait(3000, || nickname(scene) == "Atelier");
    let is = "leaving for another window keeps what was typed";
    scene.check(is, kept, nickname(scene));
    desk.close(other);
}
