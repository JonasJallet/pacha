use std::path::Path;

use pacha_puppet::builtin;
use pacha_puppet::cat::{Pattern, icon};
use pacha_puppet::coat::{Coats, DEFAULT_COAT};
use pacha_puppet::tiny_skia::{Pixmap, PremultipliedColorU8};

#[test]
fn the_icon_of_the_package_is_the_head_the_program_draws() {
    let outfit = Coats::parse(builtin::COATS)
        .expect("the shipped coats parse")
        .outfit(DEFAULT_COAT, Pattern::Spots)
        .expect("the shipped coat");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/icons");
    for size in [48, 64, 128, 256, 512] {
        let drawn = icon(&outfit, size).expect("an icon");
        let shipped = Pixmap::load_png(folder.join(format!("pacha-{size}.png")));
        let shipped = shipped.expect("written by the draw example");
        assert_eq!((shipped.width(), shipped.height()), (size, size));
        let apart = drawn.data().iter().zip(shipped.data());
        let apart = apart.filter(|(one, other)| one.abs_diff(**other) > 6);
        let apart = apart.count();
        assert!(apart * 500 < drawn.data().len(), "{size}: {apart} apart");

        let filled = |across: &dyn Fn(u32) -> (u32, u32)| {
            (0..size).map(across).any(|(x, y)| {
                let dot = drawn.pixel(x, y).expect("a dot of the icon");
                dot.alpha() > 0
            })
        };
        let last = size - 1;
        let alpha = |x, y| drawn.pixel(x, y).map_or(0, PremultipliedColorU8::alpha);
        let dots = (0..size).flat_map(|y| (0..size / 2).map(move |x| (x, y)));
        let leaning = dots.filter(|&(x, y)| alpha(x, y).abs_diff(alpha(last - x, y)) > 128);
        assert_eq!(leaning.count(), 0, "{size}: it does not face the front");
        assert!(!filled(&|x| (x, 0)), "{size}: cut at the top");
        assert!(!filled(&|x| (x, last)), "{size}: cut at the bottom");
        assert!(!filled(&|y| (0, y)), "{size}: cut on the left");
        assert!(!filled(&|y| (last, y)), "{size}: cut on the right");
        assert!(filled(&|y| (size / 16, y)), "{size}: too small");
    }
}
