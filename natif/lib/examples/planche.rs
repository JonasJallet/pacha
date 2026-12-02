//! Rend quelques poses côte à côte dans un PNG, pour comparer avec tools/dessine.py.
//! Usage : cargo run --example planche -- SORTIE.png [pose …]
use std::time::Instant;

use pacha_lib::anim::Player;
use pacha_lib::paint::{Painter, View};
use pacha_lib::skin::Model;
use resvg::tiny_skia::{Color, Pixmap};

fn main() {
    let mut arguments = std::env::args().skip(1);
    let target = arguments.next().expect("usage : planche SORTIE.png [pose …]");
    let model = std::sync::Arc::new(Model::parse(pacha_lib::builtin::RIG, pacha_lib::builtin::MOVES).expect("pantin"));
    let painter = Painter::new(pacha_lib::builtin::ART, &model).expect("dessin");
    let mut names: Vec<String> = arguments.collect();
    if names.is_empty() {
        names = model.pose_names().into_iter().map(String::from).collect();
    }
    let scale = 0.5f32;
    let cell = (model.canvas.0 * scale) as u32;
    let mut sheet = Pixmap::new(cell * names.len() as u32, (model.canvas.1 * scale) as u32).expect("planche");
    sheet.fill(Color::from_rgba8(0x22, 0x40, 0x6e, 0xff));
    let mut spent = std::time::Duration::ZERO;
    for (column, name) in names.iter().enumerate() {
        let mut player = Player::new(model.clone());
        assert!(player.set_pose(name, 0.0, 0.0, pacha_lib::skin::Ease::Lin), "pose inconnue : {name}");
        let view = View { scale, dx: (column as u32 * cell) as f32, dy: 0.0, flip: false, turn: 0.0 };
        let started = Instant::now();
        painter.paint(&model, &player.values(0.0), &view, &mut sheet);
        spent += started.elapsed();
    }
    sheet.save_png(&target).expect("écriture");
    println!("{target} : {} poses, {:.2} ms par pose", names.len(), spent.as_secs_f64() * 1000.0 / names.len() as f64);
}
