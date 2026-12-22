mod board;
mod bubble;
mod cat;
mod games;
mod input;
mod live;
mod motion;
mod obeys;
mod prefs;
mod renaming;
mod settings;
mod window;

use eframe::egui;

fn waiting() -> serde_json::Value {
    serde_json::json!([{"id": "s1", "name": "Billing API", "state": "permission", "seen": false, "label": "Permission", "sinceText": "12 s"}])
}

fn press(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        },
    ]
}
