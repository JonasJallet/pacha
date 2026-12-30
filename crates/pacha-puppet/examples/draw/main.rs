#![expect(clippy::expect_used, reason = "a failed step stops the example")]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "pixel geometry"
)]

mod props;
mod scenes;

use pacha_puppet::builtin;
use pacha_puppet::cat::{Act, Cat, Outfit, Pattern, View, draw, icon};
use pacha_puppet::coat::{Coats, DEFAULT_COAT};
use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

const USAGE: &str = "usage: draw COMMAND TARGET
  film TARGET.png ACT [COUNT [EVERY]]   an act image by image, every EVERY seconds
  coats TARGET.png                      every coat with every pattern
  icon FOLDER                           the application icon, one PNG per size
  scene NAME FOLDER                     an animation of the README, one PNG per image";

const WIDE: f64 = 512.0;
const TALL: f64 = 412.0;
const GROUND: f64 = 392.0;
const ICON_SIZES: [u32; 5] = [48, 64, 128, 256, 512];

fn cell(cat: &Cat, outfit: &Outfit, scale: f64) -> Pixmap {
    let (width, height) = ((WIDE * scale) as u32, ((TALL + 60.0) * scale) as u32);
    let mut cell = Pixmap::new(width, height).expect("a cell");
    let view = View {
        x: WIDE * scale / 2.0,
        y: GROUND * scale,
        scale,
    };
    draw(&mut cell, cat, outfit, view);
    cell
}

fn sheet(cells: &[Pixmap], columns: usize, back: Option<Color>) -> Pixmap {
    let (wide, tall) = cells
        .first()
        .map_or((1, 1), |cell| (cell.width(), cell.height()));
    let rows = cells.len().div_ceil(columns);
    let mut sheet =
        Pixmap::new(wide * columns.min(cells.len()) as u32, tall * rows as u32).expect("a sheet");
    if let Some(back) = back {
        sheet.fill(back);
    }
    for (index, cell) in cells.iter().enumerate() {
        let (x, y) = (
            (index % columns) as u32 * wide,
            (index / columns) as u32 * tall,
        );
        sheet.draw_pixmap(
            x as i32,
            y as i32,
            cell.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    sheet
}

fn act(name: &str) -> Act {
    let mut acts = Act::ALL.iter();
    let found = acts.find(|act| act.name().eq_ignore_ascii_case(name));
    *found.expect("the name of an act")
}

fn film(target: &str, act: Act, count: usize, every: f64, outfit: &Outfit) {
    let mut cat = Cat::new(Act::Sit, 9);
    cat.pin(true);
    cat.dash(act);
    let cells: Vec<Pixmap> = (0..count)
        .map(|_| {
            let cell = cell(&cat, outfit, 0.5);
            cat.advance(every);
            cell
        })
        .collect();
    let back = Color::from_rgba8(0x7d, 0x8f, 0xa8, 0xff);
    sheet(&cells, 6, Some(back))
        .save_png(target)
        .expect("written");
}

fn coat_sheet(target: &str, coats: &Coats) {
    let mut cells = Vec::new();
    for pattern in Pattern::ALL {
        for coat in coats.names() {
            let outfit = coats.outfit(coat, pattern).expect("a shipped coat");
            let mut cat = Cat::new(Act::Sit, 9);
            cat.portray(Act::Sit, 0.0);
            let (wide, tall, scale) = (176_u32, 190_u32, 0.56);
            let mut cell = Pixmap::new(wide, tall).expect("a cell");
            let view = View {
                x: f64::from(wide) / 2.0 - 12.0,
                y: f64::from(tall) - 10.0,
                scale,
            };
            draw(&mut cell, &cat, &outfit, view);
            cells.push(cell);
        }
    }
    sheet(&cells, coats.names().len(), None)
        .save_png(target)
        .expect("written");
}

fn icons(folder: &str, outfit: &Outfit) {
    std::fs::create_dir_all(folder).expect("a folder");
    for size in ICON_SIZES {
        let icon = icon(outfit, size).expect("an icon");
        icon.save_png(format!("{folder}/pacha-{size}.png"))
            .expect("written");
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let coats = Coats::parse(builtin::COATS).expect("the coats");
    let outfit = coats
        .outfit(DEFAULT_COAT, Pattern::Spots)
        .expect("the usual coat");
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words[..] {
        ["film", target, name] => film(target, act(name), 12, act(name).lasts() / 12.0, &outfit),
        ["film", target, name, count] => {
            let count: usize = count.parse().expect("a count");
            film(
                target,
                act(name),
                count,
                act(name).lasts() / count as f64,
                &outfit,
            );
        }
        ["film", target, name, count, every] => film(
            target,
            act(name),
            count.parse().expect("a count"),
            every.parse().expect("seconds"),
            &outfit,
        ),
        ["coats", target] => coat_sheet(target, &coats),
        ["icon", folder] => icons(folder, &outfit),
        ["scene", name, folder] => scenes::film(name, folder, &outfit),
        _ => {
            use std::io::Write;
            writeln!(std::io::stderr(), "{USAGE}").expect("a terminal");
            std::process::exit(2);
        }
    }
}
