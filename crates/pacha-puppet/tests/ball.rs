#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]
#![expect(
    clippy::cast_precision_loss,
    reason = "the test values are small and whole"
)]

use pacha_puppet::builtin;
use pacha_puppet::paint::yarn_layers;
use pacha_puppet::tiny_skia::Pixmap;

fn rgba(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let color = pixmap.pixel(x, y).unwrap().demultiply();
    (color.red(), color.green(), color.blue(), color.alpha())
}

#[test]
fn the_ball_comes_in_three_layers_that_line_up() {
    let [under, strands, over] = yarn_layers(builtin::YARN, 1.0).expect("ball drawing");
    for layer in [&under, &strands, &over] {
        assert_eq!((layer.width(), layer.height()), (80, 80));
    }
    let red = rgba(&under, 40, 40);
    assert!(
        red.3 == 255 && red.0 > 200 && red.1 < 110,
        "red under the strands: {red:?}"
    );
    assert_eq!(
        rgba(&under, 73, 40),
        (255, 255, 255, 255),
        "white halo past the ball"
    );
    assert_eq!(rgba(&under, 1, 1).3, 0, "nothing in the corner");
    let ink = rgba(&over, 70, 40);
    assert!(ink.3 == 255 && ink.0 < 100, "ink outline: {ink:?}");
    assert_eq!(
        rgba(&over, 40, 40).3,
        0,
        "the shading leaves the middle clear"
    );
}

#[test]
fn the_strands_are_cut_to_the_ball() {
    let [_, strands, _] = yarn_layers(builtin::YARN, 1.0).expect("ball drawing");
    let (mut inside, mut covered) = (0, 0);
    for y in 0..80 {
        for x in 0..80 {
            let distance =
                ((x as f32 + 0.5 - 40.0).powi(2) + (y as f32 + 0.5 - 40.0).powi(2)).sqrt();
            let alpha = rgba(&strands, x, y).3;
            if distance > 31.0 {
                assert_eq!(alpha, 0, "strand outside the ball at {x}, {y}");
            }
            if distance < 28.0 {
                inside += 1;
                if alpha > 200 {
                    covered += 1;
                }
            }
        }
    }
    let share = covered as f32 / inside as f32;
    assert!(
        share > 0.3 && share < 0.95,
        "strands cover {share} of the ball"
    );
}
