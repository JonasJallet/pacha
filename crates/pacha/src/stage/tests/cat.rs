use crate::stage::cat::badge_square;
use crate::stage::window::{RIGHT, TOP};

#[test]
fn the_badge_takes_clicks_where_it_is_drawn() {
    let model =
        pacha_puppet::skin::Model::parse(pacha_puppet::builtin::RIG, pacha_puppet::builtin::MOVES)
            .unwrap();
    let values = model.pose("stand").unwrap();
    let head = model.part("head").unwrap();
    let (x, y) = pacha_puppet::paint::locate(&model, values, head, pacha_puppet::paint::BADGE_AT);
    for flip in [false, true] {
        let drawn = pacha_puppet::paint::View::framed(0.38, TOP, RIGHT, flip);
        let pixels = pacha_puppet::paint::View::framed(0.38 * 2.0, TOP, RIGHT, flip);
        let spot = (drawn.x(&model, x) * 2.0, (drawn.dy + y * drawn.scale) * 2.0);
        let (left, top, width, height) = badge_square(&model, values, &pixels, 20.0).unwrap();
        assert!(
            (left + width / 2.0 - spot.0).abs() < 1.0 && (top + height / 2.0 - spot.1).abs() < 1.0,
            "flipped {flip}: square at {:?}, badge drawn at {spot:?}",
            (left + width / 2.0, top + height / 2.0)
        );
    }
}
