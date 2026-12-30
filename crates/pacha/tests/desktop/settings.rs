use std::fs;
use std::time::Instant;

use serde_json::json;

use crate::cat::Cat;
use crate::clock::{need, pause, wait};
use crate::rect::{Point, corner_edge, window_size};
use crate::scene::{FIRST, SECOND, Scene};

const AWAY: Point = (40.0, 40.0);
const AT_LOGIN: &str = "Lancer à l'ouverture de session";

pub(crate) fn play(scene: &Scene) {
    follows_its_settings(scene);
    scene.settings(&json!({"life": "frozen"}));
    let cat = scene.launch("cat");
    pause(1500);
    meows(scene, &cat);
    shows_its_page(scene, &cat);
    dresses(scene, &cat);
    starts_at_login(scene, &cat);
    turns_its_sounds(scene, &cat);
    closes_by_itself(scene, &cat);
    stays_quiet(scene);
    leaves_no_player(scene, &cat);
    drop(cat);
    lives_without_a_player(scene);
}

fn follows_its_settings(scene: &Scene) {
    let screen = scene.desk.screens()[0];
    let write = |height: i32, right: i32, bottom: i32| {
        scene.settings(&json!({
            "height": height,
            "marginRight": right,
            "marginBottom": bottom,
            "life": "frozen",
        }));
    };
    write(220, 100, 30);
    let cat = scene.launch("cat-sizes");
    for (label, height, right, bottom) in [
        ("at startup", 220, 100, 30),
        ("smaller, live", 150, 100, 30),
        ("bigger, live", 260, 20, 0),
    ] {
        write(height, right, bottom);
        let size = window_size(height);
        let mut place = scene.cat_place();
        let sized = wait(8000, || {
            place = scene.cat_place();
            place.size() == size
        });
        let is = format!("{label}: the window has the size of the cat");
        scene.check(&is, sized, (place, size));
        let edge = corner_edge(screen.right(), right, height);
        let placed = wait(3000, || {
            place = scene.cat_place();
            place.right() == edge && place.bottom() == screen.bottom() - bottom
        });
        scene.check(&format!("{label}: it is in its place"), placed, place);
        let (width, tall) = (f64::from(size.0), f64::from(size.1));
        let drawn = wait(3000, || cat.last("render ") == Some(vec![width, tall]));
        let is = format!("{label}: the cat is redrawn at the size of the window");
        scene.check(&is, drawn, cat.last("render "));
        scene.picture(label);
    }
}

fn meows(scene: &Scene, cat: &Cat) {
    let _question = scene.ask(FIRST, "Bash", &json!({"command": "ls"}));
    let heard = || scene.sounds().contains(&"meow.wav 0.50".to_owned());
    let meowed = wait(6000, heard);
    scene.check("a permission meows", meowed, scene.sounds());
    need(4000, "the bubble", || scene.has_panel());
    pause(600);
    scene.click_on(cat, "Vu");
    wait(4000, || !scene.has_panel());
}

fn shows_its_page(scene: &Scene, cat: &Cat) {
    scene.open_settings(cat);
    let settings = cat.control("Réglages").unwrap();
    let quit = cat.control("Quitter").unwrap();
    let gap = quit.x - settings.right();
    scene.check(
        "in the board, \"Réglages\" is right before \"Quitter\"",
        (settings.y - quit.y).abs() <= 2 && (0..20).contains(&gap),
        (settings, quit),
    );
    let opened = wait(4000, || cat.control("Retour").is_some());
    scene.check("\"Réglages\" opens the page", opened, ());
    let version = cat.control(concat!("version ", env!("CARGO_PKG_VERSION")));
    let version = version.expect("the version on the page");
    let back = cat.control("Retour").unwrap();
    let close = cat.control("Fermer").unwrap();
    scene.check(
        "the version is at the bottom of the page",
        version.y > back.y + 100,
        (version, back),
    );
    let level = (back.middle().1 - close.middle().1).abs() <= 2.0;
    scene.check(
        "\"Retour\" is at the top left, on the line of the cross",
        back.x < 30 && level,
        (back, close),
    );
    scene.picture("page");
}

fn dresses(scene: &Scene, cat: &Cat) {
    let wears = |look: &str| wait(4000, || cat.says(look));
    scene.click_on(cat, "Noir");
    let black = wears("coat black · pattern spots");
    let looks = cat.lines("coat ");
    let refused = looks.iter().any(|line| {
        let pattern = line.split_once("· pattern ");
        pattern.is_some_and(|(_, pattern)| pattern.contains(": "))
    });
    scene.check(
        "the coat changes while a session is waiting",
        black && !refused,
        looks,
    );
    scene.picture("coat-black");
    scene.click_on(cat, "Roux");
    scene.click_on(cat, "Tigré");
    let ginger = wears("coat ginger · pattern tabby");
    pause(300);
    let prefs = scene.prefs();
    scene.check(
        "choosing \"Roux\" then \"Tigré\" changes the cat and keeps it",
        ginger && prefs["coat"] == "ginger" && prefs["pattern"] == "tabby",
        prefs,
    );
    scene.picture("ginger-tabby");
    for (label, theme, told) in [
        ("Sombre", "dark", "theme: Dark"),
        ("Clair", "light", "theme: Light"),
    ] {
        let mark = cat.mark();
        scene.click_on(cat, label);
        let kept = wait(4000, || scene.prefs()["theme"] == theme);
        let shown = wait(2000, || cat.since(mark).contains(told));
        let is = format!("\"{label}\" changes the page and is kept");
        scene.check(&is, kept && shown, (kept, shown));
        pause(400);
        scene.picture(theme);
    }
}

fn starts_at_login(scene: &Scene, cat: &Cat) {
    let entry = scene.home.join(".config/autostart/pacha.desktop");
    let shows = |on: &str| {
        let shown = cat.lines("settings: autostart ").pop();
        shown.is_some_and(|line| line.ends_with(on))
    };
    scene.click_on(cat, AT_LOGIN);
    let written = wait(3000, || entry.exists() && shows("yes"));
    scene.check("ticking the start at login writes its file", written, ());
    scene.click_on(cat, AT_LOGIN);
    let removed = wait(3000, || !entry.exists() && shows("no"));
    scene.check("unticking it removes the file", removed, ());
    let spot = scene.need_spot(cat, AT_LOGIN);
    scene.hand.quick_click(spot);
    scene.hand.quick_click(spot);
    pause(800);
    scene.check(
        "after two quick clicks, the file follows the box",
        entry.exists() == shows("yes"),
        entry.exists(),
    );
    if entry.exists() {
        scene.click_on(cat, AT_LOGIN);
        wait(3000, || !entry.exists());
    }
}

fn turns_its_sounds(scene: &Scene, cat: &Cat) {
    let panel = scene.desk.panel().unwrap().place;
    let volume = cat.control("Volume").unwrap();
    let (x, y) = volume.at(0.3, 0.5);
    let spot = (x + f64::from(panel.x), y + f64::from(panel.y));
    scene.hand.click(spot);
    let trill = |line: &String| {
        let volume = line.strip_prefix("mrrp.wav ");
        let volume = volume.and_then(|volume| volume.parse::<f64>().ok());
        volume.is_some_and(|volume| (0.25..=0.35).contains(&volume))
    };
    let heard = wait(3000, || scene.sounds().iter().any(trill));
    let is = "letting the volume go plays a trill at the new volume";
    scene.check(is, heard, scene.sounds());

    scene.click_on(cat, "Sons");
    let off = wait(3000, || scene.prefs()["sound"] == false);
    let before = scene.sounds().len();
    scene.run(&["test"]);
    pause(2500);
    let after = scene.sounds().len();
    scene.check("sounds off: nothing", off && after == before, (before, after));
    scene.open_settings(cat);
    scene.click_on(cat, "Sons");
    let on = wait(3000, || scene.prefs()["sound"] == true);
    scene.check("sounds back on", on, ());
}

fn closes_by_itself(scene: &Scene, cat: &Cat) {
    let hand = &scene.hand;
    scene.open_settings(cat);
    scene.click_on(cat, "Plus court");
    let short = wait(3000, || scene.prefs()["closeMs"] == 5000);
    scene.check("the bubbles close after 5 s", short, scene.prefs());
    let closes = |label: &str| {
        let start = Instant::now();
        let closed = wait(8500, || !scene.has_panel());
        let seconds = start.elapsed().as_secs_f64();
        let on_time = closed && (3.5..=8.0).contains(&seconds);
        scene.check(label, on_time, seconds);
    };
    hand.move_to(AWAY, 120);
    closes("the page closes by itself");
    scene.open_board(cat);
    let panel = scene.desk.panel().unwrap().place;
    hand.move_to(panel.at(0.5, 0.05), 120);
    pause(8000);
    scene.check("not under the mouse", scene.has_panel(), ());
    hand.move_to(AWAY, 120);
    closes("it closes once the mouse is gone");
    scene.run(&["test"]);
    wait(4000, || scene.has_panel());
    closes("a bubble closes by itself");

    let body = scene.cat_place().body();
    hand.click(body);
    wait(3000, || scene.has_panel());
    hand.click(body);
    wait(3000, || !scene.has_panel());
    pause(6500);
    hand.click(body);
    pause(1500);
    let is = "opened again right after a click closed it, the board stays";
    scene.check(is, scene.has_panel(), ());
    hand.move_to(AWAY, 120);
    wait(8500, || !scene.has_panel());
}

fn stays_quiet(scene: &Scene) {
    scene.run(&["quiet", "on"]);
    pause(5500);
    let before = scene.sounds().len();
    let _question = scene.ask(SECOND, "Bash", &json!({"command": "ls"}));
    pause(3000);
    let heard = scene.sounds().split_off(before);
    let meowed = heard.iter().any(|line| line.starts_with("meow"));
    scene.check("\"quiet\": no meow", !meowed, heard);
    scene.run(&["quiet", "off"]);
}

fn purrs(scene: &Scene) -> bool {
    let before = scene.sounds().len();
    scene.run(&["pet"]);
    wait(3000, || {
        let heard = scene.sounds().split_off(before);
        heard.iter().any(|line| line.starts_with("purr.wav"))
    })
}

fn leaves_no_player(scene: &Scene, cat: &Cat) {
    scene.check("petting purrs", purrs(scene), scene.sounds());
    scene.open_board(cat);
    purrs(scene);
    scene.open_board(cat);
    let quit = scene.need_spot(cat, "Quitter");
    scene.hand.quick_click(quit);
    let gone = wait(5000, || scene.desk.cat().is_none());
    let silent = wait(1000, || !scene.has_a_player());
    let is = "quitting during a purr leaves no player";
    scene.check(is, gone && silent, (gone, silent));
}

fn lives_without_a_player(scene: &Scene) {
    let _ = fs::remove_file(scene.config("prefs.json"));
    let mut program = scene.program();
    program.env("PACHA_SOUND_PLAYER", "/nonexistent/player");
    let _cat = scene.launch_as("cat-no-player", program);
    pause(800);
    let _question = scene.ask(FIRST, "Bash", &json!({"command": "ls"}));
    pause(800);
    let start = Instant::now();
    let status = scene.run(&["status"]);
    let seconds = start.elapsed().as_secs_f64();
    scene.check(
        "without a player, the cat answers",
        status.code == Some(0) && seconds < 2.0 && scene.desk.cat().is_some(),
        (status.said, seconds),
    );
}
