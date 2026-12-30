use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, spawn};
use std::time::Instant;

use pacha_puppet::tiny_skia::Pixmap;

use crate::bus::Bus;
use crate::clock::pause;
use crate::desktop::{Desktop, shoot};
use crate::rect::Rect;
use crate::scene::Scene;

const CELL: usize = 8;
const LEAST_DOTS: u32 = 6;
const LEAST_CELLS: usize = 4;
const GAP: usize = 6;
const DIFFERENT: u32 = 40;
const TOP_BAR: i32 = 40;

pub(crate) struct Recorder<T> {
    over: Arc<AtomicBool>,
    thread: JoinHandle<Vec<T>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Frame {
    pub(crate) file: PathBuf,
    pub(crate) at: u128,
    pub(crate) window: Option<Rect>,
}

impl<T: Send + 'static> Recorder<T> {
    pub(crate) fn start(rest: u64, mut look: impl FnMut() -> T + Send + 'static) -> Recorder<T> {
        let over = Arc::new(AtomicBool::new(false));
        let is_over = Arc::clone(&over);
        let thread = spawn(move || {
            let mut seen = Vec::new();
            while !is_over.load(Ordering::Relaxed) {
                seen.push(look());
                pause(rest);
            }
            seen
        });
        Recorder { over, thread }
    }

    pub(crate) fn stop(self) -> Vec<T> {
        self.over.store(true, Ordering::Relaxed);
        self.thread.join().expect("the recording")
    }
}

pub(crate) fn film(scene: &Scene, name: &str, area: Option<Rect>, rest: u64) -> Recorder<Frame> {
    let desk = Desktop::open(&scene.display);
    let mut bus = Bus::open();
    let (out, name) = (scene.out.clone(), name.to_owned());
    let start = Instant::now();
    let mut index = 0;
    Recorder::start(rest, move || {
        let file = out.join(format!("{name}-{index:04}.png"));
        index += 1;
        let at = start.elapsed().as_millis();
        shoot(&mut bus, area, &file);
        let window = desk.cat().map(|cat| cat.place);
        Frame { file, at, window }
    })
}

fn is_different(one: &[u8], other: &[u8]) -> bool {
    let [red, green, blue] = [0, 1, 2].map(|part| u32::from(one[part].abs_diff(other[part])));
    299 * red + 587 * green + 114 * blue > DIFFERENT * 1000
}

pub(crate) fn dots_apart(one: &Pixmap, other: &Pixmap) -> usize {
    let (one, other) = (
        one.data().as_chunks::<4>().0,
        other.data().as_chunks::<4>().0,
    );
    let pairs = one.iter().zip(other);
    pairs
        .filter(|(one, other)| is_different(*one, *other))
        .count()
}

pub(crate) fn drawn(file: &Path, background: &Pixmap) -> Vec<Rect> {
    let picture = Pixmap::load_png(file).expect("a frame");
    let width = picture.width() as usize;
    let columns = width.div_ceil(CELL);
    let rows = (picture.height() as usize).div_ceil(CELL);
    let mut dots = vec![0; columns * rows];
    let pairs = picture.data().as_chunks::<4>().0.iter();
    for (index, (one, other)) in pairs.zip(background.data().as_chunks::<4>().0).enumerate() {
        if is_different(one, other) {
            dots[index / width / CELL * columns + index % width / CELL] += 1;
        }
    }
    let mut hot: Vec<bool> = dots.iter().map(|dots| *dots >= LEAST_DOTS).collect();
    let mut found = Vec::new();
    while let Some(seed) = hot.iter().position(|hot| *hot) {
        hot[seed] = false;
        let mut group = vec![seed];
        let mut done = 0;
        while let Some(cell) = group.get(done).copied() {
            done += 1;
            let (x, y) = (cell % columns, cell / columns);
            for row in y.saturating_sub(GAP)..(y + GAP + 1).min(rows) {
                for column in x.saturating_sub(GAP)..(x + GAP + 1).min(columns) {
                    if std::mem::take(&mut hot[row * columns + column]) {
                        group.push(row * columns + column);
                    }
                }
            }
        }
        if group.len() >= LEAST_CELLS {
            found.push(around(&group, columns));
        }
    }
    found.retain(|shape| shape.bottom() > TOP_BAR);
    found
}

fn around(cells: &[usize], columns: usize) -> Rect {
    let across = || cells.iter().map(|cell| cell % columns);
    let down = || cells.iter().map(|cell| cell / columns);
    let (left, right) = (across().min().unwrap(), across().max().unwrap());
    let (top, bottom) = (down().min().unwrap(), down().max().unwrap());
    let pixels = |cells: usize| (cells * CELL) as i32;
    Rect {
        x: pixels(left),
        y: pixels(top),
        width: pixels(right - left + 1),
        height: pixels(bottom - top + 1),
    }
}

pub(crate) fn never_doubled(
    scene: &Scene,
    label: &str,
    frames: &[Frame],
    is_cat: impl Fn(&Rect) -> bool,
) {
    let background = Pixmap::load_png(scene.out.join("background.png")).unwrap();
    let mut doubled = Vec::new();
    let mut last_seen = None;
    let mut longest = 0;
    for frame in frames {
        let mut shapes = drawn(&frame.file, &background);
        shapes.retain(&is_cat);
        if shapes.len() > 1 {
            doubled.push((frame.file.clone(), frame.window, shapes));
        } else if shapes.is_empty() {
            continue;
        }
        let since = frame.at - last_seen.replace(frame.at).unwrap_or(frame.at);
        longest = longest.max(since);
    }
    let name = format!("{label}: never two cats on the {} frames", frames.len());
    let passed = frames.len() >= 5 && last_seen.is_some() && doubled.is_empty();
    scene.check(&name, passed, &doubled);
    scene.note(
        &format!("{label}: longest time between two frames with the cat (ms)"),
        longest,
    );
}
