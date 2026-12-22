#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use pacha_puppet::flags::flag;
use pacha_puppet::tiny_skia::Pixmap;

fn at(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let pixel = pixmap.pixel(x, y).unwrap().demultiply();
    (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha())
}

#[test]
fn flags_have_their_colors() {
    let blue = |(r, g, b, _): (u8, u8, u8, u8)| {
        b > 90 && b > r.saturating_add(60) && b > g.saturating_add(40)
    };
    let red = |(r, g, b, _): (u8, u8, u8, u8)| r > 150 && g < 90 && b < 90;
    let white = |(r, g, b, _): (u8, u8, u8, u8)| r > 230 && g > 230 && b > 230;
    let france = flag("fr", 60).unwrap();
    assert!(
        blue(at(&france, 8, 30)) && white(at(&france, 30, 30)) && red(at(&france, 52, 30)),
        "blue, white, red"
    );
    let japan = flag("ja", 60).unwrap();
    assert!(
        red(at(&japan, 30, 30)) && white(at(&japan, 6, 30)),
        "the red disc on white"
    );
    let union = flag("en", 60).unwrap();
    assert!(red(at(&union, 30, 30)), "the red cross in the center");
    assert!(blue(at(&union, 18, 8)), "the blue between the arms");
}
