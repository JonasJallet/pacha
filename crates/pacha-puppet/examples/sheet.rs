#![expect(clippy::expect_used, reason = "a failed step stops the example")]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "pixel geometry in f32"
)]
#![expect(clippy::print_stdout, reason = "the example reports its timing")]

use std::time::Instant;

use pacha_puppet::anim::Player;
use pacha_puppet::paint::{Painter, View};
use pacha_puppet::skin::Model;
use resvg::tiny_skia::{Color, Pixmap};

fn main() {
    let mut arguments = std::env::args().skip(1);
    let target = arguments.next().expect("usage: sheet OUTPUT.png [pose …]");
    let model = std::sync::Arc::new(
        Model::parse(pacha_puppet::builtin::RIG, pacha_puppet::builtin::MOVES).expect("rig"),
    );
    let painter = Painter::new(pacha_puppet::builtin::ART, &model).expect("drawing");
    let mut names: Vec<String> = arguments.collect();
    if names.is_empty() {
        names = model.pose_names().into_iter().map(String::from).collect();
    }
    let scale = 0.5f32;
    let cell = (model.canvas.0 * scale) as u32;
    let mut sheet =
        Pixmap::new(cell * names.len() as u32, (model.canvas.1 * scale) as u32).expect("sheet");
    sheet.fill(Color::from_rgba8(0x22, 0x40, 0x6e, 0xff));
    let mut spent = std::time::Duration::ZERO;
    for (column, name) in names.iter().enumerate() {
        let mut player = Player::new(model.clone());
        assert!(
            player.set_pose(name, 0.0, 0.0, pacha_puppet::skin::Ease::Lin),
            "unknown pose: {name}"
        );
        let view = View {
            scale,
            dx: (column as u32 * cell) as f32,
            dy: 0.0,
            flip: false,
            turn: 0.0,
        };
        let started = Instant::now();
        painter.paint(&model, &player.values(0.0), &view, &mut sheet);
        spent += started.elapsed();
    }
    sheet.save_png(&target).expect("write");
    println!(
        "{target}: {} poses, {:.2} ms per pose",
        names.len(),
        spent.as_secs_f64() * 1000.0 / names.len() as f64
    );
}
