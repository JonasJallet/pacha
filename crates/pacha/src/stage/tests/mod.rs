mod actor;
mod board;
mod bubble;
mod card;
mod card_accents;
mod card_cuts;
mod card_ground;
mod card_marks;
mod card_rows;
mod cat;
mod climb;
mod games;
mod input;
mod letters;
mod live;
mod look_alikes;
#[cfg(all(unix, not(target_os = "macos")))]
mod messages;
mod motion;
mod obeys;
mod page;
mod panel;
mod place;
mod prefs;
mod raster;
mod renaming;
mod samples;
mod settings;
mod step;
mod tempo;
mod theme;
mod window;

use eframe::egui;
use eframe::egui::epaint::ClippedShape;
use eframe::egui::epaint::text::ByteRangeExt;
use pacha_core::engine::{SessionLine, SessionState};

use super::theme::{LIGHT, dress};
use super::widgets::{PanelIcons, panel_icons};

const PAPER: egui::Color32 = LIGHT.paper;
const TEXT: egui::Color32 = LIGHT.field;
const INK: egui::Color32 = LIGHT.ink;
const MUTED: egui::Color32 = LIGHT.muted;
const SOFT: egui::Color32 = LIGHT.soft;
const URGENT: egui::Color32 = LIGHT.urgent;
const INFO: egui::Color32 = LIGHT.info;
const CALM: egui::Color32 = LIGHT.calm;

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    dress(&ctx);
    ctx
}

fn waiting() -> Vec<SessionLine> {
    vec![SessionLine {
        label: "Permission".into(),
        ..samples::line("s1", "Billing API", SessionState::Permission, false)
    }]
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

#[derive(Debug, Clone, PartialEq)]
struct Written {
    text: String,
    size: f32,
    color: egui::Color32,
}

fn written(text: &str, size: f32, color: egui::Color32) -> Written {
    let text = text.into();
    Written { text, size, color }
}

fn texts_in(shapes: &[egui::Shape]) -> Vec<Written> {
    let mut read = Vec::new();
    for shape in shapes {
        if let egui::Shape::Text(shape) = shape {
            let job = &shape.galley.job;
            read.extend(job.sections.iter().map(|section| {
                let text = section.byte_range.slice(&job.text).trim_end();
                written(text, section.format.font_id.size, section.format.color)
            }));
        }
    }
    read
}

fn without_clips(clipped: Vec<ClippedShape>) -> Vec<egui::Shape> {
    clipped.into_iter().map(|clipped| clipped.shape).collect()
}

fn shapes_of(
    run: impl FnMut(&mut egui::Ui, &PanelIcons) -> Vec<(String, egui::Rect)>,
) -> (Vec<(String, egui::Rect)>, Vec<egui::Shape>, PanelIcons) {
    let (controls, clipped, icons) = clipped_shapes_of(run);
    (controls, without_clips(clipped), icons)
}

fn clipped_shapes_of(
    mut run: impl FnMut(&mut egui::Ui, &PanelIcons) -> Vec<(String, egui::Rect)>,
) -> (Vec<(String, egui::Rect)>, Vec<ClippedShape>, PanelIcons) {
    let ctx = context();
    let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
    let mut controls = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls = run(ui, &icons);
    });
    output.textures_delta.clear();
    (controls, output.shapes, icons)
}
