use std::fmt::Write;

use serde_json::{Value, json};

use crate::cat::{Cat, Question};
use crate::clock::{need, pause, wait};
use crate::hand::Button;
use crate::scene::{FIRST, Scene};

const PROMPT: u64 = 4000;
const LONG: u32 = 130;

#[derive(Debug, Clone, Copy)]
struct Scroll {
    done: f64,
    room: f64,
}

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen", "settleMs": 200, "gapMs": 400}));
    scene.write_prefs(&json!({"closeMs": 10_000, "language": "fr"}));
    let cat = scene.launch("cat");
    pause(2000);
    scene.close_panel(&cat);
    allows(scene, &cat);
    ignores_an_early_press(scene, &cat);
    refuses(scene, &cat);
    answers_a_question(scene, &cat);
    scrolls_a_long_command(scene, &cat);
    hides_a_command(scene, &cat);
    switches_its_settings(scene, &cat);
}

fn asks(scene: &Scene, cat: &Cat, tool: &str, input: &Value, label: &str) -> Question {
    wait(8000, || !scene.has_panel());
    pause(1500);
    let mark = cat.mark();
    let question = scene.ask(FIRST, tool, input);
    let button = format!("control \"{label}\"");
    need(8000, label, || {
        let told = cat.since(mark);
        scene.has_panel() && told.contains(&button) && told.contains("panel: shown")
    });
    question
}

fn runs(scene: &Scene, cat: &Cat, command: &str) -> Question {
    asks(scene, cat, "Bash", &json!({"command": command}), "Valider")
}

fn says(answer: Option<&Value>, behaviour: &str) -> bool {
    answer.is_some_and(|answer| answer["behavior"] == behaviour)
}

fn allows(scene: &Scene, cat: &Cat) {
    let mut question = runs(scene, cat, "npm run build");
    let button = scene.spot(cat, "Valider").unwrap();
    scene.hand.quick_click(button);
    let early = question.answer(400);
    let is = "a click in the first half second is ignored";
    scene.check(is, early.is_none(), early);
    pause(700);
    scene.picture("command");
    scene.click_on(cat, "Valider");
    let answer = question.answer(PROMPT);
    let allowed = says(answer.as_ref(), "allow");
    scene.check("\"Valider\" allows the command", allowed, answer);
    pause(300);
    scene.picture("allowed");
}

fn ignores_an_early_press(scene: &Scene, cat: &Cat) {
    let mut question = runs(scene, cat, "make deploy");
    let button = scene.spot(cat, "Valider").unwrap();
    scene.hand.move_to(button, 20);
    scene.hand.tap(Button::Primary, 700);
    let late = question.answer(500);
    let is = "a press begun too early is ignored even when let go late";
    scene.check(is, late.is_none(), late);
    pause(300);
    scene.click_on(cat, "Refuser");
    question.answer(PROMPT);
}

fn refuses(scene: &Scene, cat: &Cat) {
    let mut question = runs(scene, cat, "rm -rf build");
    pause(900);
    scene.click_on(cat, "Refuser");
    let answer = question.answer(PROMPT).unwrap_or_default();
    let refused = answer["behavior"] == "deny"
        && answer["interrupt"] == true
        && answer["message"] == "Denied from the Pacha bubble.";
    let is = "\"Refuser\" denies the command and stops Claude Code";
    scene.check(is, refused, answer);
}

fn answers_a_question(scene: &Scene, cat: &Cat) {
    let asked = "Je crée salut.txt ?";
    let input = json!({"questions": [{
        "question": asked,
        "header": "Fichier",
        "options": [
            {"label": "Oui", "description": "Créer le fichier"},
            {"label": "Non", "description": "Ne rien créer"},
        ],
        "multiSelect": false,
    }]});
    let mut question = asks(scene, cat, "AskUserQuestion", &input, "Oui");
    pause(900);
    scene.picture("question");
    scene.click_on(cat, "Oui");
    let answer = question.answer(PROMPT).unwrap_or_default();
    let chosen = &answer["updatedInput"]["answers"][asked];
    let reached = answer["behavior"] == "allow" && chosen == "Oui";
    scene.check("a chosen answer reaches Claude Code", reached, answer);
}

fn scroll(cat: &Cat) -> Scroll {
    let line = cat.lines(" scrolled ").pop().expect("a card that scrolls");
    let found = crate::cat::numbers(line.split_once(" scrolled ").unwrap().1);
    Scroll {
        done: found[0],
        room: found[1],
    }
}

fn turn_the_wheel(scene: &Scene, cat: &Cat, turns: u32) -> Scroll {
    let panel = scene.desk.panel().unwrap().place;
    let line = cat.lines(" scrolled ").pop().unwrap();
    let card = crate::cat::numbers(line.split_once("card ").unwrap().1);
    let middle = (
        f64::from(panel.x) + card[0] + card[2] / 2.0,
        f64::from(panel.y) + card[1] + card[3] / 2.0,
    );
    scene.hand.move_to(middle, 150);
    scene.hand.wheel(turns);
    pause(400);
    scroll(cat)
}

fn scrolls_a_long_command(scene: &Scene, cat: &Cat) {
    let mut long = String::new();
    for step in 1..=LONG {
        writeln!(long, "echo \"step {step} of a long deployment script\"").unwrap();
    }
    let input = json!({"command": long.trim_end()});
    let mut question = asks(scene, cat, "Bash", &input, "Tout voir");
    pause(900);
    scene.picture("long");
    let height = || scene.desk.panel().unwrap().place.height;
    let closed = height();
    let before = scroll(cat);
    let after = turn_the_wheel(scene, cat, 3);
    scene.check(
        "the wheel scrolls the closed card",
        before.done == 0.0 && after.done > 0.0 && after.done < after.room,
        (before, after),
    );
    scene.picture("long-scrolled");
    scene.click_on(cat, "Tout voir");
    pause(600);
    scene.picture("long-open");
    let open = height();
    let is = "the long card opens and stays bounded";
    scene.check(is, open > closed && open < 460, (closed, open));
    let mut now = scroll(cat);
    for _ in 0..12 {
        if now.done >= now.room {
            break;
        }
        now = turn_the_wheel(scene, cat, 30);
    }
    scene.check(
        "the open card scrolls to the end of the command",
        now.room > 0.0 && now.done == now.room,
        now,
    );
    scene.picture("long-end");
    scene.click_on(cat, "Refuser");
    question.answer(PROMPT);
}

fn hides_a_command(scene: &Scene, cat: &Cat) {
    wait(8000, || !scene.has_panel());
    scene.run(&["discreet", "on"]);
    pause(500);
    let input = json!({"command": "docker compose down --volumes"});
    let mut question = asks(scene, cat, "Bash", &input, "Afficher");
    pause(900);
    scene.picture("hidden");
    scene.click_on(cat, "Valider");
    let blind = question.answer(600);
    let is = "\"Valider\" does nothing while the command is hidden";
    scene.check(is, blind.is_none(), blind);
    scene.click_on(cat, "Afficher");
    pause(900);
    scene.picture("shown");
    scene.click_on(cat, "Valider");
    let answer = question.answer(PROMPT);
    let allowed = says(answer.as_ref(), "allow");
    scene.check("once shown, \"Valider\" allows it", allowed, answer);
    scene.run(&["discreet", "off"]);
}

fn switches_its_settings(scene: &Scene, cat: &Cat) {
    wait(8000, || !scene.has_panel());
    pause(1500);
    scene.open_settings(cat);
    scene.click_on(cat, "Mode discret");
    let on = wait(4000, || scene.prefs()["discreet"] == true);
    scene.check("the page turns the discreet mode on", on, scene.prefs());
    pause(600);
    scene.picture("page");
    scene.click_on(cat, "Plus long");
    let longer = wait(4000, || scene.prefs()["closeMs"] == 20_000);
    scene.check("the page lengthens the closing", longer, scene.prefs());
}
