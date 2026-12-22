use pacha_puppet::builtin;
use pacha_puppet::paint::{ICON_IDS, render_groups};

#[test]
fn every_board_icon_is_drawn_in_its_cell() {
    let icons = render_groups(builtin::ICONS, &ICON_IDS, 2.0).expect("icons");
    assert_eq!(icons.len(), 9);
    for (id, icon) in ICON_IDS.iter().zip(&icons) {
        assert_eq!((icon.width(), icon.height()), (48, 48), "{id}");
        let solid = icon
            .pixels()
            .iter()
            .filter(|pixel| pixel.alpha() > 200)
            .count();
        assert!(solid > 30, "{id}: {solid} solid pixels");
        for (x, y) in [(0, 0), (47, 0), (0, 47), (47, 47)] {
            assert_eq!(icon.pixel(x, y).unwrap().alpha(), 0, "{id}: corner {x},{y}");
        }
    }
}

#[test]
fn the_plain_icons_are_white_so_they_can_be_tinted() {
    let icons = render_groups(builtin::ICONS, &ICON_IDS, 2.0).expect("icons");
    for index in 3..9 {
        for pixel in icons[index]
            .pixels()
            .iter()
            .filter(|pixel| pixel.alpha() > 200)
        {
            let color = pixel.demultiply();
            assert!(
                color.red() > 240 && color.green() > 240 && color.blue() > 240,
                "{}: {color:?}",
                ICON_IDS[index]
            );
        }
    }
}

#[test]
fn the_laser_icon_is_red() {
    let icons = render_groups(builtin::ICONS, &ICON_IDS, 2.0).expect("icons");
    let center = icons[0].pixel(24, 24).unwrap().demultiply();
    assert!(center.red() > 220 && center.green() < 90, "{center:?}");
}
