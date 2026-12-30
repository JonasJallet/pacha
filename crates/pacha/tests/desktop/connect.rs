use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::cat::Cat;
use crate::clock::{pause, wait};
use crate::scene::Scene;

const EVENTS: [&str; 7] = [
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

pub(crate) fn play(scene: &Scene) {
    let settings = scene.home.join(".claude/settings.json");
    let before = json!({"model": "opus", "permissions": {"allow": ["Bash(ls:*)"]}});
    fs::write(&settings, before.to_string()).unwrap();
    scene.settings(&json!({"life": "frozen"}));
    let cat = scene.launch("cat");
    asks_to_be_connected(scene, &cat);
    connects(scene, &cat, &settings, &before);
    cat.stop();
    remembers_it(scene);
}

fn asks_to_be_connected(scene: &Scene, cat: &Cat) {
    let asked = wait(8000, || {
        let labels = ["Brancher", "Plus tard"];
        scene.has_panel() && labels.iter().all(|label| cat.control(label).is_some())
    });
    scene.check("not connected yet, it asks at startup", asked, ());
    pause(900);
    scene.picture("question");
}

fn read(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap_or_default()).unwrap_or_default()
}

fn connects(scene: &Scene, cat: &Cat, settings: &Path, before: &Value) {
    let installed = scene.home.join(".local/share/pacha/pacha");
    scene.click_on(cat, "Brancher");
    let hook = format!("{}' hook", installed.display());
    let is_wired = |event: &str| read(settings)["hooks"][event].to_string().contains(&hook);
    let wired = wait(5000, || EVENTS.iter().all(|event| is_wired(event)));
    scene.check(
        "\"Brancher\" writes the seven event scripts",
        wired,
        read(settings),
    );
    let mut rest = read(settings);
    let rest = rest.as_object_mut().unwrap();
    rest.remove("hooks");
    rest.remove("statusLine");
    let kept = Some(&*rest) == before.as_object();
    scene.check("the rest of the settings is kept", kept, &rest);
    let there = installed.exists();
    scene.check("the program is where the settings point", there, ());
    let files = fs::read_dir(settings.parent().unwrap()).unwrap().flatten();
    let copies = files.filter(|file| {
        let name = file.file_name();
        name.to_string_lossy().starts_with("settings.json.before-pacha-")
    });
    let copies = copies.count();
    scene.check("the settings are copied first", copies == 1, copies);
    let kept = wait(2000, || scene.prefs()["hookupAsked"] == true);
    scene.check("the answer is kept", kept, scene.prefs());
    pause(1500);
    scene.picture("connected");
}

fn remembers_it(scene: &Scene) {
    let cat = scene.launch("cat-again");
    pause(5000);
    let asked = cat.control("Brancher").is_some();
    scene.check("connected, it does not ask again", !asked, ());
    scene.open_settings(&cat);
    let done = cat.control("Branché sur Claude Code").is_some();
    let offered = cat.control("Brancher sur Claude Code").is_some();
    scene.check(
        "the settings page says so, without a button",
        done && !offered,
        (done, offered),
    );
    scene.picture("page");
}
