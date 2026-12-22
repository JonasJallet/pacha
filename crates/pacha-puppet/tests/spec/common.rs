#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a failed step fails the test"
)]

use std::sync::Arc;

use pacha_puppet::builtin;
use pacha_puppet::skin::Model;
use resvg::tiny_skia::Pixmap;

pub(crate) fn model() -> Arc<Model> {
    Arc::new(Model::parse(builtin::RIG, builtin::MOVES).expect("the shipped cat parses"))
}

pub(crate) fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let color = pixmap.pixel(x, y).unwrap();
    (color.red(), color.green(), color.blue(), color.alpha())
}
