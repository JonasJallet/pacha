use serde_json::json;

use crate::cat::Cat;
use crate::clock::{pause, wait};
use crate::scene::Scene;

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"life": "frozen"}));
    scene.write_prefs(&json!({"hookupAsked": true}));
    let cat = scene.launch_greeted("cat");
    pause(500);
    scene.open_settings(&cat);
    let flags = ["Français", "English", "日本語"];
    let shown = flags.map(|flag| cat.control(flag).is_some());
    scene.check(
        "the page has three flags, each named in its own language",
        shown == [true; 3] && !cat.says("control \"Automatique"),
        shown,
    );
    scene.picture("flags");
    for (flag, language, words) in [
        ("English", "en", ["Back", "Launch at login"]),
        ("日本語", "ja", ["戻る", "ログイン時に起動"]),
    ] {
        scene.click_on(&cat, flag);
        let spoken = reads(&cat, &words);
        let is = format!("\"{flag}\": the page changes its language");
        scene.check(&is, spoken, cat.lines("control ").pop());
        let kept = wait(2000, || scene.prefs()["language"] == language);
        let is = format!("\"{flag}\": the choice is kept");
        scene.check(&is, kept, scene.prefs());
        scene.picture(language);
    }
    scene.click_on(&cat, "戻る");
    let spoken = reads(&cat, &["終了", "設定"]);
    scene.check("the board is in Japanese too", spoken, ());
    pause(300);
    scene.picture("board-in-japanese");
    scene.click_on(&cat, "設定");
    let mark = cat.mark();
    scene.click_on(&cat, "Français");
    let back = wait(4000, || cat.since(mark).contains("control \"Retour\""));
    let kept = wait(2000, || scene.prefs()["language"] == "fr");
    scene.check("the French flag brings French back", back && kept, ());
    let mut taken = cat.lines("language: ");
    taken.retain(|line| !line.contains("shown"));
    let taken: Vec<&str> = taken.iter().filter_map(|line| line.rsplit(' ').next()).collect();
    scene.check(
        "the trace gives the languages taken",
        taken.ends_with(&["en", "ja", "fr"]),
        &taken,
    );
    cat.stop();
    speaks_english_once_installed(scene);
}

fn reads(cat: &Cat, words: &[&str]) -> bool {
    wait(4000, || {
        words.iter().all(|word| cat.control(word).is_some())
    })
}

fn speaks_english_once_installed(scene: &Scene) {
    scene.write_prefs(&json!({}));
    let mut program = scene.program();
    program.env_remove("PACHA_LANGUAGE");
    let cat = scene.launch_as("cat-installed", program);
    pause(1500);
    for _ in 0..4 {
        if cat.control("Quit").is_some() {
            break;
        }
        scene.hand.click(scene.cat_place().body());
        pause(700);
    }
    let spoken = ["Quit", "Settings"].map(|word| cat.control(word).is_some());
    let is = "once installed, the cat speaks English on a system in French";
    scene.check(is, spoken == [true; 2], cat.lines("control "));
}
