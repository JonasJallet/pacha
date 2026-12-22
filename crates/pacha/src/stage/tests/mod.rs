mod board;
mod bubble;
mod card;
mod cat;
mod games;
mod input;
mod live;
mod motion;
mod obeys;
mod page;
mod panel;
mod prefs;
mod renaming;
mod samples;
mod settings;
mod window;

use eframe::egui;

fn waiting() -> serde_json::Value {
    serde_json::json!([{"id": "s1", "name": "Billing API", "state": "permission", "seen": false, "label": "Permission", "sinceText": "12 s"}])
}

fn press(button: egui::PointerButton, pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::default(),
        },
    ]
}

fn wheel_at(spot: egui::Pos2, down: f32) -> Vec<egui::Event> {
    let turned = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, down),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::default(),
    };
    vec![egui::Event::PointerMoved(spot), turned]
}
