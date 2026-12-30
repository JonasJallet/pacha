use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use pacha_puppet::tiny_skia::{
    ColorU8, IntRect, Pixmap, PixmapPaint, PremultipliedColorU8, Transform,
};
use serde_json::{Value, json};

use crate::bus::{Bus, Place};
use crate::cat::Cat;
use crate::clock::{need, pause};
use crate::rect::Rect;
use crate::scene::{FIRST, SECOND, Scene};

const THIRD: &str = "cccccccc-0000-4000-8000-000000000003";
const TAKES: usize = 4;
const DENSITY: &str = "2";
const SHELL: Place = Place {
    name: "org.gnome.Shell",
    path: "/org/gnome/Shell",
    interface: "org.gnome.Shell",
};
const WINDOWS: &str = r#"
global.get_window_actors()
    .filter(actor => actor.meta_window.get_wm_class() === "pacha")
    .map((actor, index) => {
        const texture = actor.paint_to_content(null).get_texture();
        const [wide, high] = [texture.get_width(), texture.get_height()];
        const file = Gio.File.new_for_path(`FOLDER/window-${index}.png`);
        const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
        Shell.Screenshot.composite_to_stream(
            texture, 0, 0, wide, high, 1, null, 0, 0, 1, stream,
        ).then(() => stream.close(null));
        const { x, y } = actor.meta_window.get_buffer_rect();
        return [x, y, wide, high];
    })
"#;

pub(crate) fn play(scene: &Scene) {
    scene.settings(&json!({"dozeMs": 600_000}));
    let connected = scene.run(&["install", "--autostart"]);
    scene.check("it is connected", connected.code == Some(0), connected.said);
    for theme in ["light", "dark"] {
        scene.write_prefs(&json!({
            "hookupAsked": true,
            "language": "en",
            "theme": theme,
        }));
        let mut program = scene.program();
        program.env("WINIT_X11_SCALE_FACTOR", DENSITY);
        let cat = scene.launch_as(&format!("cat-{theme}"), program);
        pause(1500);
        asks(scene, theme);
        shows_its_board(scene, &cat, theme);
        cat.stop();
    }
}

fn asks(scene: &Scene, theme: &str) {
    let titled = |title: &str| json!({"prompt": "x", "session_title": title});
    scene.tell("UserPromptSubmit", THIRD, titled("Search page"));
    scene.tell("UserPromptSubmit", SECOND, titled("Release notes"));
    let message = "The notes are ready.";
    scene.tell("Stop", SECOND, json!({"last_assistant_message": message}));
    scene.tell("UserPromptSubmit", FIRST, titled("Invoice migration"));
    report(scene);
    let request = json!({"command": "npm run migrate -- --env staging"});
    let _question = scene.ask(FIRST, "Bash", &request);
    need(20_000, "the permission bubble", || scene.has_panel());
    pause(2600);
    photograph(scene, &format!("bubble-{theme}"));
}

fn shows_its_board(scene: &Scene, cat: &Cat, theme: &str) {
    scene.hand.click(scene.cat_place().body());
    need(6000, "the board", || cat.control("Quit").is_some());
    pause(900);
    photograph(scene, &format!("board-{theme}"));
    let panel = scene.desk.panel().expect("the board").place;
    let (across, down) = cat.control("Settings").expect("its button").middle();
    let density: f64 = DENSITY.parse().unwrap();
    let place = |start: i32, points: f64| f64::from(start) + points * density;
    scene.hand.click((place(panel.x, across), place(panel.y, down)));
    need(6000, "the settings", || cat.control("Back").is_some());
    scene.hand.move_to((200.0, 200.0), 100);
    pause(900);
    photograph(scene, &format!("settings-{theme}"));
}

fn report(scene: &Scene) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let resets = now.as_secs() + 7200;
    let status = json!({
        "session_id": FIRST,
        "context_window": {"used_percentage": 38},
        "rate_limits": {
            "five_hour": {"used_percentage": 24, "resets_at": resets},
            "seven_day": {"used_percentage": 41, "resets_at": resets + 200_000},
        },
    });
    let mut line = scene.program();
    line.arg("statusline").stdin(Stdio::piped()).stdout(Stdio::null());
    let mut line = line.spawn().unwrap();
    let mut input = line.stdin.take().unwrap();
    input.write_all(status.to_string().as_bytes()).unwrap();
    drop(input);
    line.wait().unwrap();
}

fn photograph(scene: &Scene, name: &str) {
    for take in 1..=TAKES {
        shoot(scene, &format!("{name}-{take}"));
        pause(350);
    }
}

fn shoot(scene: &Scene, name: &str) {
    let script = WINDOWS.replace("FOLDER", scene.out.to_str().unwrap());
    let answer = Bus::open().call(SHELL, "Eval", "s", &json!([script]));
    let answer = answer.expect("the Shell answers");
    let places: Value = serde_json::from_str(answer[1].as_str().unwrap()).unwrap();
    let mut windows = Vec::new();
    for (index, place) in places.as_array().unwrap().iter().enumerate() {
        let [x, y, width, height] = [0, 1, 2, 3].map(|part| place[part].as_i64().unwrap() as i32);
        let place = Rect { x, y, width, height };
        windows.push((place, read(&scene.out.join(format!("window-{index}.png")))));
    }
    let picture = together(&windows);
    let file = scene.out.join(format!("{name}.png"));
    picture.save_png(&file).unwrap();
    let is = format!("{name} is photographed with its {} windows", windows.len());
    scene.check(&is, windows.len() == 2, picture.width());
}

fn read(file: &Path) -> Pixmap {
    let mut picture = None;
    need(5000, "the picture of a window", || {
        picture = Pixmap::load_png(file).ok();
        picture.is_some()
    });
    std::fs::remove_file(file).unwrap();
    mended(&picture.unwrap())
}

fn mended(picture: &Pixmap) -> Pixmap {
    let (wide, dots) = (picture.width() as usize, picture.pixels());
    let is_white = |at: usize| {
        let dot = dots.get(at).map(PremultipliedColorU8::demultiply);
        dot.is_some_and(|dot| dot.alpha() == 255 && dot.green() > 240)
    };
    let mut mended = picture.clone();
    for (at, dot) in mended.pixels_mut().iter_mut().enumerate() {
        let straight = dot.demultiply();
        let alpha = straight.alpha();
        let around = || [at + 1, at + wide - 1, at + wide, at + wide + 1].into_iter();
        let near_white = || {
            let mirrored = around().filter_map(|next| (2 * at).checked_sub(next));
            around().chain(mirrored).any(is_white)
        };
        if (16..255).contains(&alpha) && near_white() {
            let [red, green, blue] = [straight.red(), straight.green(), straight.blue()]
                .map(|part| if part < 255 / alpha { 255 } else { part });
            *dot = ColorU8::from_rgba(red, green, blue, alpha).premultiply();
        }
    }
    mended
}

fn together(windows: &[(Rect, Pixmap)]) -> Pixmap {
    let places = || windows.iter().map(|(place, _)| place);
    let left = places().map(|place| place.x).min().unwrap();
    let top = places().map(|place| place.y).min().unwrap();
    let right = places().map(Rect::right).max().unwrap();
    let bottom = places().map(Rect::bottom).max().unwrap();
    let mut whole = Pixmap::new((right - left) as u32, (bottom - top) as u32).unwrap();
    for (place, picture) in windows {
        whole.draw_pixmap(
            place.x - left,
            place.y - top,
            picture.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    trimmed(&whole)
}

fn trimmed(picture: &Pixmap) -> Pixmap {
    let wide = picture.width() as usize;
    let drawn = picture.pixels().iter().enumerate();
    let drawn = drawn.filter(|(_, dot)| dot.alpha() > 0);
    let dots: Vec<(usize, usize)> = drawn.map(|(at, _)| (at % wide, at / wide)).collect();
    let left = dots.iter().map(|dot| dot.0).min().unwrap();
    let right = dots.iter().map(|dot| dot.0).max().unwrap();
    let top = dots.iter().map(|dot| dot.1).min().unwrap();
    let bottom = dots.iter().map(|dot| dot.1).max().unwrap();
    let (width, height) = ((right - left + 1) as u32, (bottom - top + 1) as u32);
    let area = IntRect::from_xywh(left as i32, top as i32, width, height).unwrap();
    picture.clone_rect(area).unwrap()
}
