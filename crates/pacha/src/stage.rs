use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pacha_core::brain::{Action, Point};
use pacha_core::director::{Field, Gesture};
use pacha_desk::cat::Cat;
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::startup::Startup;
use pacha_puppet::anim::Player;
use pacha_puppet::builtin;
use pacha_puppet::coat::{Coats, DEFAULT_COAT, DEFAULT_PATTERN};
use pacha_puppet::flags;
use pacha_puppet::paint::{
    BADGE_AT, ICON_IDS, Painter, Sprites, View, assemble, gaze, locate, render_groups, yarn_layers,
};
use pacha_puppet::skin::{Ease, Model};
use pacha_puppet::sound;
use pacha_puppet::texts::{Texts, languages};
use pacha_puppet::tiny_skia::{Color, Pixmap};

use crate::floor::{Area, Home, Terrain, floor_at, game_field_of, home_after, home_area, terrain};
use eframe::egui;
use serde_json::{Value, json};

use crate::veil::{After, Veil};
use crate::voice::Voice;
use crate::yarn::{
    BALL_RADIUS, Ball, BallView, ball_rect, ball_view, capped_turn, cat_window, on_screens,
    paint_ball, spin, yarn_field, yarn_points,
};

const TOP: f32 = 70.0;
const RIGHT: f32 = 40.0;
const BELOW: f32 = 14.0;
const EARS: f32 = 30.0;

const MIDDLE: f32 = 200.0;
const CLING_SIDE: f32 = 420.0;
const GRIP_SECONDS: f64 = 0.3;
const GRIP_DISTANCE: f32 = 6.0;
const GRAVITY: f64 = 2500.0;
const HELD_EXTRA: f32 = 130.0;

fn offer_refused(offered: bool, commands: &[Value], accepted: &str) -> bool {
    offered && !commands.iter().any(|command| command["type"] == accepted)
}

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn badge_square(
    model: &Model,
    values: &[pacha_puppet::skin::Values],
    view: &View,
    reach: f32,
) -> Option<(f32, f32, f32, f32)> {
    let head = model.part("head")?;
    let (x, y) = locate(model, values, head, BADGE_AT);
    let (cx, cy) = (view.x(model, x), view.dy + y * view.scale);
    let (left, top) = ((cx - reach).max(0.0), (cy - reach).max(0.0));
    Some((left, top, cx + reach - left, cy + reach - top))
}

fn ends_the_yarn_game(clicked: bool, on_cat: bool, shaped: bool) -> bool {
    clicked && (on_cat || !shaped)
}

fn yarn_look(ball: egui::Pos2, anchor: egui::Pos2, window: egui::Pos2) -> egui::Pos2 {
    window + (ball - anchor)
}

fn grip_after(pressed_at: f64, now: f64, moved: f32) -> bool {
    now - pressed_at >= GRIP_SECONDS - 1e-9 || moved >= GRIP_DISTANCE
}

fn fall(from: (f32, f32), ground: f32, start: f64) -> Motion {
    let height = from.1 - ground;
    if height <= 0.5 {
        return Motion {
            from: (from.0, ground),
            to: (from.0, ground),
            peak: 0.0,
            start,
            seconds: 0.0,
            fall: false,
        };
    }
    Motion {
        from,
        to: (from.0, ground),
        peak: 0.0,
        start,
        seconds: (2.0 * f64::from(height) / GRAVITY).sqrt(),
        fall: true,
    }
}
const CLING_UP: f32 = 160.0;
const CLING_PAD: f32 = 6.0;
const CLING_HEAD: f32 = 80.0;
const CLING_LIFT: f32 = 220.0;

fn cling_support(y: f32, scale: f32) -> f32 {
    (y - CLING_HEAD * scale).max(CLING_LIFT * scale)
}

const TILT_UP: f64 = 0.2;
const TILT_DOWN: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tilt {
    right: bool,
    from: f32,
    to: f32,
    start: f64,
    seconds: f64,
}

impl Tilt {
    fn weight(&self, at: f64) -> f32 {
        if self.seconds <= 0.0 || at >= self.start + self.seconds {
            return self.to;
        }
        let t = ((at - self.start) / self.seconds).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * t * t * (3.0 - 2.0 * t)
    }

    fn done(&self, at: f64) -> bool {
        at >= self.start + self.seconds
    }
}

fn tilt_toward(
    previous: Option<&Tilt>,
    was: Option<bool>,
    wall: Option<bool>,
    at: f64,
) -> Option<Tilt> {
    if was == wall {
        return previous.copied();
    }
    let right = wall.or(was)?;
    let from = previous
        .filter(|tilt| !tilt.done(at))
        .map_or(if was.is_some() { 1.0 } else { 0.0 }, |tilt| {
            tilt.weight(at)
        });
    let to = if wall.is_some() { 1.0 } else { 0.0 };
    let full = if wall.is_some() { TILT_UP } else { TILT_DOWN };
    Some(Tilt {
        right,
        from,
        to,
        start: at,
        seconds: full * f64::from((to - from).abs()),
    })
}

fn wall_placement(pivot: egui::Pos2, right: bool, scale: f32, ground: f32) -> (View, egui::Rect) {
    let support = (
        if right {
            CLING_SIDE - CLING_PAD
        } else {
            CLING_PAD
        },
        CLING_UP,
    );
    let view = View {
        scale,
        dx: (support.0 - MIDDLE) * scale,
        dy: (support.1 - ground) * scale,
        flip: right,
        turn: if right { -90.0 } else { 90.0 },
    };
    let side = CLING_SIDE * scale;
    (
        view,
        egui::Rect::from_min_size(
            pivot - egui::vec2(support.0, support.1) * scale,
            egui::vec2(side, side),
        ),
    )
}

fn leaning(
    stand: egui::Pos2,
    wall: egui::Pos2,
    right: bool,
    weight: f32,
    scale: f32,
    ground: f32,
) -> (View, egui::Rect) {
    if weight >= 1.0 {
        return wall_placement(wall, right, scale, ground);
    }
    let (mut view, rect) = wall_placement(stand.lerp(wall, weight), right, scale, ground);
    view.turn = weight * if right { -90.0 } else { 90.0 };
    (view, rect)
}
const POINTER_GAP: f64 = 0.09;

const PANEL_WIDTH: f32 = 300.0;
const TAIL: f32 = 12.0;
const LASER: egui::Color32 = egui::Color32::from_rgb(0xff, 0x2d, 0x2d);
const INK: egui::Color32 = egui::Color32::from_rgb(0x4a, 0x3a, 0x3f);
const PAPER: egui::Color32 = egui::Color32::from_rgb(0xfe, 0xfa, 0xf6);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x7d, 0x6c, 0x70);
const URGENT: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x55, 0x4f);
const INFO: egui::Color32 = egui::Color32::from_rgb(0x3b, 0x82, 0xc4);
const CALM: egui::Color32 = egui::Color32::from_rgb(0x5a, 0xa8, 0x72);
const QUIT: egui::Color32 = egui::Color32::from_rgb(0xb4, 0x37, 0x4a);
const QUIT_FILL: egui::Color32 = egui::Color32::from_rgb(0xfb, 0xe8, 0xea);
const WIRED: egui::Color32 = egui::Color32::from_rgb(0x2f, 0x7a, 0x4b);
const WIRED_FILL: egui::Color32 = egui::Color32::from_rgb(0xe4, 0xf3, 0xe8);

const GAZE_REACH: (f32, f32) = (11.0, 7.0);

#[cfg(test)]
thread_local! {
    static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn note(text: &str) {
    #[cfg(test)]
    NOTES.with_borrow_mut(|notes| notes.push(text.to_string()));
    let _ = writeln!(std::io::stderr(), "[pacha] {text}");
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    height: f32,
    margin_right: f32,
    margin_bottom: f32,
}

impl Look {
    fn from(settings: &Value) -> Look {
        let number = |key: &str, default: f32| {
            settings
                .get(key)
                .and_then(Value::as_f64)
                .map_or(default, |value| value as f32)
        };
        Look {
            height: number("height", 130.0).clamp(80.0, 600.0),
            margin_right: number("marginRight", 48.0).max(0.0),
            margin_bottom: number("marginBottom", 0.0).max(0.0),
        }
    }

    fn scale(&self, model: &Model) -> f32 {
        self.height / (model.ground - EARS)
    }

    fn window(&self, model: &Model) -> egui::Vec2 {
        let scale = self.scale(model);
        egui::vec2(
            ((model.canvas.0 + RIGHT) * scale).round(),
            ((model.ground + BELOW + TOP) * scale).round(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Insets {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn work_screen(origin: (i32, i32), area: (u32, u32), insets: Insets, scale: f64) -> Screen {
    let points = |pixels: i32| (f64::from(pixels) / scale) as f32;
    Screen {
        left: points(origin.0 + insets.left),
        top: points(origin.1 + insets.top),
        width: points((area.0 as i32 - insets.left - insets.right).max(1)),
        height: points((area.1 as i32 - insets.top - insets.bottom).max(1)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    from: (f32, f32),
    to: (f32, f32),
    peak: f32,
    start: f64,
    seconds: f64,
    fall: bool,
}

impl Motion {
    fn still(at: (f32, f32)) -> Motion {
        Motion {
            from: at,
            to: at,
            peak: 0.0,
            start: 0.0,
            seconds: 0.0,
            fall: false,
        }
    }

    fn at(&self, at: f64) -> (f32, f32) {
        if self.seconds <= 0.0 || at >= self.start + self.seconds {
            return self.to;
        }
        if at <= self.start {
            return self.from;
        }
        let t = ((at - self.start) / self.seconds) as f32;
        let x = self.from.0 + (self.to.0 - self.from.0) * t;
        if self.fall {
            return (x, self.from.1 - (self.from.1 - self.to.1) * t * t);
        }
        let lift = self.from.1.max(self.to.1) + self.peak - f32::midpoint(self.from.1, self.to.1);
        let y = self.from.1
            + (self.to.1 - self.from.1) * t
            + if self.peak > 0.0 {
                4.0 * lift * t * (1.0 - t)
            } else {
                0.0
            };
        (x, y)
    }

    fn gliding(&self, at: f64) -> bool {
        at < self.start + self.seconds
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "split when the stage is reshaped"
)]
struct Game {
    terrain: Terrain,
    areas: Vec<Area>,
    origin: f32,
    motion: Motion,
    wall: Option<bool>,
    tilt: Option<Tilt>,
    right: bool,
    dot: Option<egui::Pos2>,
    sent: f64,
    #[expect(
        clippy::option_option,
        reason = "None: nothing to send, Some(None): the dot is gone, Some(Some(at)): it moved"
    )]
    unsent: Option<Option<(f32, f32)>>,
    over: bool,
    carried: Option<(f32, f32)>,
    falling: bool,
    hand: egui::Pos2,
    abandoned: bool,
}

struct Yarn {
    terrain: Terrain,
    areas: Vec<Area>,
    origin: f32,
    motion: Motion,
    right: bool,
    ball: Option<Ball>,
}

impl Yarn {
    fn offered(terrain: Terrain, areas: Vec<Area>, here: f32, ground: f32) -> Yarn {
        Yarn {
            terrain,
            areas,
            origin: here,
            motion: Motion::still((here, ground)),
            right: false,
            ball: None,
        }
    }

    fn roll(&mut self, at: f64, path: Vec<(f64, f32, f32)>) {
        match &mut self.ball {
            Some(ball) => ball.follow(at, path),
            None => self.ball = Ball::thrown(at, path),
        }
    }

    fn ball_center(&self, shown: Option<BallView>, at: f64, scale: f32) -> Option<egui::Pos2> {
        let ball = self.ball.as_ref()?;
        let radius = BALL_RADIUS * scale;
        let view = shown
            .unwrap_or_else(|| ball_view(None, &self.terrain, ball, at, radius, BELOW * scale));
        Some(ball_rect(view, radius, &self.areas).1)
    }
}

const BALL_TURN: f32 = std::f32::consts::FRAC_PI_6;

fn stalled(playing: bool, wide: bool, veiled: bool) -> bool {
    playing && !wide && !veiled
}

impl Game {
    fn fills(&self, width: f32, height: f32) -> bool {
        (width - self.terrain.width).abs() < 8.0 && (height - self.terrain.height).abs() < 8.0
    }

    fn x(&self, at: f64) -> f32 {
        self.motion.at(at).0
    }

    fn gliding(&self, at: f64) -> bool {
        self.motion.gliding(at) || self.tilt.is_some_and(|tilt| !tilt.done(at))
    }

    fn lean(&self, at: f64) -> Option<(bool, f32)> {
        if let Some(tilt) = self.tilt.filter(|tilt| !tilt.done(at)) {
            return Some((tilt.right, tilt.weight(at)));
        }
        self.wall.map(|right| (right, 1.0))
    }
}

#[derive(Debug, Clone)]
struct Bubble {
    id: u64,
    session: Option<String>,
    lines: Vec<String>,
    actions: bool,
    choices: Vec<(String, Action)>,
    decision: Option<Decision>,
    armed_since: Option<f64>,
    pressed_at: Option<f64>,
    open: bool,
    revealed: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Decision {
    request_id: String,
    kind: String,
    tool: String,
    name: String,
    lines: Vec<CardLine>,
    choices: Vec<String>,
    masked: bool,
    truncated: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct CardLine {
    text: String,
    tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    Plain,
    Muted,
    Removed,
    Added,
}

const CARD_CLOSED: usize = 3;
const CARD_OPEN: usize = 8;
const ARM_SECONDS: f64 = 0.5;
const CARD_FILL: egui::Color32 = egui::Color32::from_rgb(0xf4, 0xed, 0xe7);
const CARD_EDGE: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xda, 0xd1);
const PILL: egui::Color32 = egui::Color32::from_rgb(0xef, 0xe6, 0xdf);
const PILL_HOVER: egui::Color32 = egui::Color32::from_rgb(0xe6, 0xdb, 0xd3);
const SOFT: egui::Color32 = egui::Color32::from_rgb(0xa3, 0x94, 0x9a);
const INK_DEEP: egui::Color32 = egui::Color32::from_rgb(0x3a, 0x2d, 0x31);

fn decision(data: &Value) -> Option<Decision> {
    let value = data.get("decision").filter(|value| value.is_object())?;
    let text = |key: &str| value[key].as_str().unwrap_or("").to_string();
    let request_id = value["requestId"]
        .as_str()
        .filter(|id| !id.is_empty())?
        .to_string();
    let lines = value["lines"].as_array().map_or_default(|lines| {
        lines
            .iter()
            .filter_map(|line| {
                let tone = match line["tone"].as_str() {
                    Some("muted") => Tone::Muted,
                    Some("removed") => Tone::Removed,
                    Some("added") => Tone::Added,
                    _ => Tone::Plain,
                };
                Some(CardLine {
                    text: line["text"].as_str()?.to_string(),
                    tone,
                })
            })
            .collect()
    });
    let choices = value["choices"].as_array().map_or_default(|labels| {
        labels
            .iter()
            .filter_map(|label| label.as_str().map(String::from))
            .collect()
    });
    Some(Decision {
        request_id,
        kind: text("kind"),
        tool: text("tool"),
        name: text("name"),
        lines,
        choices,
        masked: value["masked"].as_bool().unwrap_or(false),
        truncated: value["truncated"].as_bool().unwrap_or(false),
    })
}

fn card_view(rows: usize, open: bool) -> (usize, bool) {
    (
        rows.min(if open { CARD_OPEN } else { CARD_CLOSED }),
        rows > CARD_CLOSED,
    )
}

fn card_scrolls(rows: usize, open: bool) -> bool {
    rows > if open { CARD_OPEN } else { CARD_CLOSED }
}

fn more_below(content: f32, offset: f32, height: f32) -> bool {
    content - offset - height > 1.0
}

fn armed(since: Option<f64>, now: f64) -> bool {
    since.is_some_and(|since| now - since >= ARM_SECONDS)
}

fn accepts(press_start: Option<f64>, since: Option<f64>) -> bool {
    matches!((press_start, since), (Some(press), Some(since)) if press - since >= ARM_SECONDS)
}

fn header_widths(available: f32, name: f32, tool: f32) -> (f32, f32) {
    let tool = tool.min(available * 0.45);
    (name.min(available - tool - 7.0).max(0.0), tool)
}

fn allow_enabled(masked: bool, revealed: bool, armed: bool) -> bool {
    armed && (!masked || revealed)
}

fn wide(letter: char) -> bool {
    matches!(letter as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6)
}

fn answer_fits(labels: &[String]) -> bool {
    (2..=3).contains(&labels.len())
        && labels.iter().all(|label| {
            label
                .chars()
                .map(|letter| if wide(letter) { 2 } else { 1 })
                .sum::<usize>()
                <= 14
        })
}

fn choices(data: &Value) -> Vec<(String, Action)> {
    data["choices"].as_array().map_or_default(|list| {
        list.iter()
            .filter_map(|choice| {
                let action = match choice["action"]["type"].as_str()? {
                    "hookup" => Action::Hookup,
                    "hookupLater" => Action::HookupLater,
                    _ => return None,
                };
                Some((choice["label"].as_str()?.to_string(), action))
            })
            .collect()
    })
}

fn read_bubble(data: &Value) -> Bubble {
    Bubble {
        id: data["id"].as_u64().unwrap_or(0),
        session: data["sessionId"].as_str().map(String::from),
        lines: data["lines"].as_array().map_or_default(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(String::from))
                .collect()
        }),
        actions: data["actions"].as_bool().unwrap_or(false),
        choices: choices(data),
        decision: decision(data),
        armed_since: None,
        pressed_at: None,
        open: false,
        revealed: false,
    }
}

fn close_action(bubble: &Bubble) -> Action {
    match &bubble.session {
        Some(session) => Action::Seen {
            session_id: session.clone(),
        },
        None => Action::BubbleClosed {
            id: Some(bubble.id),
        },
    }
}

fn home_action(home: &Home) -> Action {
    Action::Home {
        screen: home.screen.clone(),
        fraction: f64::from(home.fraction),
    }
}

#[derive(Default)]
struct Rub {
    last_x: Option<f32>,
    direction: f32,
    turns: u32,
    travel: f32,
    since: f64,
    last_pet: f64,
}

impl Rub {
    #[expect(
        clippy::float_cmp,
        reason = "a direction is -1, 0 or 1, as signum gives it"
    )]
    fn track(&mut self, x: Option<f32>, at: f64) -> bool {
        let Some(x) = x else {
            self.last_x = None;
            self.turns = 0;
            self.travel = 0.0;
            return false;
        };
        if at - self.since > 1.5 {
            self.since = at;
            self.turns = 0;
            self.travel = 0.0;
        }
        if let Some(last) = self.last_x {
            let step = x - last;
            if step.abs() > 0.5 {
                if self.direction != 0.0 && step.signum() != self.direction {
                    self.turns += 1;
                }
                self.direction = step.signum();
                self.travel += step.abs();
            }
        }
        self.last_x = Some(x);
        if self.turns >= 3 && self.travel >= 50.0 && at - self.last_pet > 0.4 {
            self.last_pet = at;
            self.turns = 1;
            self.travel = 0.0;
            self.since = at;
            return true;
        }
        false
    }
}

pub(crate) fn run(paths: Paths, version: &'static str) -> Result<(), String> {
    if paths.config.join("stop").exists() {
        note("the cat is stopped: \"pacha start\" to restart it");
        return Ok(());
    }
    std::fs::create_dir_all(&paths.state)
        .map_err(|error| format!("{}: {error}", paths.state.display()))?;
    let instance =
        std::fs::File::create(paths.state.join(LOCK)).map_err(|error| error.to_string())?;
    let mut held = instance.try_lock().is_ok();
    for _ in 0..10 {
        if held {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
        held = instance.try_lock().is_ok();
    }
    if !held {
        return Err("the cat is already running (only one at a time)".into());
    }

    let model = Arc::new(Model::parse(builtin::RIG, builtin::MOVES)?);
    let look = Look::from(&Value::Null);
    let reader = sound::pick(
        std::env::var_os("PACHA_SOUND_PLAYER").map(std::path::PathBuf::from),
        sound::on_path,
    );
    let voice = Voice::new(paths.state.join("sounds"), reader);
    let options = eframe::NativeOptions {
        viewport: overlay("Pacha").with_inner_size(look.window(&model)),
        renderer: eframe::Renderer::Glow,
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(all(unix, not(target_os = "macos")))]
            if std::env::var_os("DISPLAY").is_some() && std::env::var_os("PACHA_WAYLAND").is_none()
            {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            }
            #[cfg(target_os = "macos")]
            {
                use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
                builder.with_activation_policy(ActivationPolicy::Accessory);
                builder.with_default_menu(false);
                builder.with_activate_ignoring_other_apps(false);
            }
            let _ = builder;
        })),
        ..Default::default()
    };
    eframe::run_native(
        "pacha",
        options,
        Box::new(move |creation| {
            creation.egui_ctx.set_visuals(egui::Visuals::light());
            let japanese = crate::fonts::install(&creation.egui_ctx);
            if std::env::var_os("PACHA_TRACE").is_some() {
                note(&format!(
                    "Japanese font: {}",
                    japanese.map_or("none".into(), |path| path.display().to_string())
                ));
            }
            let mut stage =
                Stage::new(&creation.egui_ctx, &paths, version, instance, model, voice)?;
            stage.trace = std::env::var_os("PACHA_TRACE").is_some();
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                stage.shaper = crate::shape::Shaper::new();
                let waker = creation.egui_ctx.clone();
                stage.monitors = (std::env::var_os("DISPLAY").is_some()
                    && std::env::var_os("PACHA_WAYLAND").is_none())
                .then(|| crate::monitors::Monitors::new(move || waker.request_repaint()))
                .flatten();
            }
            Ok(Box::new(stage))
        }),
    )
    .map_err(|error| error.to_string())
}

fn overlay(title: &str) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id("pacha")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_has_shadow(false)
        .with_always_on_top()
        .with_window_type(egui::X11WindowType::Dock);
    if cfg!(windows) {
        builder
            .with_minimize_button(false)
            .with_maximize_button(false)
    } else {
        builder
    }
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(unused_variables, reason = "only macOS converts points with the scale")
)]
#[cfg_attr(
    windows,
    expect(
        unsafe_code,
        reason = "Windows gives its work area through its C interface"
    )
)]
fn reserved(
    origin: (i32, i32),
    area: (u32, u32),
    scale: f64,
    announced: &[(i32, i32, u32, u32)],
) -> Insets {
    let (right, bottom) = (origin.0 + area.0 as i32, origin.1 + area.1 as i32);
    let inside = |(x, y, width, height): (i32, i32, i32, i32)| {
        (width > 0
            && height > 0
            && x >= origin.0
            && y >= origin.1
            && x + width <= right
            && y + height <= bottom)
            .then(|| Insets {
                left: x - origin.0,
                top: y - origin.1,
                right: right - (x + width),
                bottom: bottom - (y + height),
            })
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
        let mut work = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: work is a live RECT that the call fills, as SPI_GETWORKAREA expects.
        let known =
            unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } != 0;
        if let Some(insets) = known
            .then(|| {
                inside((
                    work.left,
                    work.top,
                    work.right - work.left,
                    work.bottom - work.top,
                ))
            })
            .flatten()
        {
            return insets;
        }
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSScreen;
        use objc2_foundation::MainThreadMarker;
        if let Some(screen) = MainThreadMarker::new().and_then(|main| {
            NSScreen::screens(main)
                .iter()
                .next()
                .map(|screen| (screen.frame(), screen.visibleFrame()))
        }) {
            let (frame, visible) = screen;
            let pixels = |points: f64| (points.max(0.0) * scale).round() as i32;
            return Insets {
                left: pixels(visible.origin.x - frame.origin.x),
                top: pixels(
                    (frame.origin.y + frame.size.height) - (visible.origin.y + visible.size.height),
                ),
                right: pixels(
                    (frame.origin.x + frame.size.width) - (visible.origin.x + visible.size.width),
                ),
                bottom: pixels(visible.origin.y - frame.origin.y),
            };
        }
    }
    let clipped = |(x, y, width, height): (i32, i32, i32, i32)| {
        (x < right && y < bottom && x + width > origin.0 && y + height > origin.1).then(|| Insets {
            left: (x - origin.0).max(0),
            top: (y - origin.1).max(0),
            right: (right - (x + width)).max(0),
            bottom: (bottom - (y + height)).max(0),
        })
    };
    let rect = |&(x, y, width, height): &(i32, i32, u32, u32)| (x, y, width as i32, height as i32);
    announced
        .iter()
        .find_map(|quad| inside(rect(quad)))
        .or_else(|| announced.last().and_then(|quad| clipped(rect(quad))))
        .unwrap_or_default()
}

#[cfg_attr(
    not(any(windows, target_os = "macos")),
    expect(unused_variables, reason = "Linux needs nothing more from the window")
)]
#[cfg_attr(
    target_os = "macos",
    expect(
        unsafe_code,
        reason = "AppKit is reached through the raw view winit hands out"
    )
)]
fn settle(window: &winit::window::Window) {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows;
        window.set_undecorated_shadow(false);
        window.set_skip_taskbar(true);
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSView, NSWindowCollectionBehavior};
        use objc2_foundation::MainThreadMarker;
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let (Some(_main), Ok(RawWindowHandle::AppKit(handle))) = (
            MainThreadMarker::new(),
            window.window_handle().map(|handle| handle.as_raw()),
        ) {
            // SAFETY: winit gives the NSView of this live window, which outlives the borrow
            // of window for the whole call, and the marker proves this is the main thread.
            let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            if let Some(native) = view.window() {
                let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary;
                // SAFETY: the marker proves this is the main thread, as AppKit requires,
                // and the mask holds two valid behaviors.
                unsafe { native.setCollectionBehavior(everywhere) };
            }
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "split when the stage is reshaped"
)]
struct Stage {
    _lock: std::fs::File,
    version: &'static str,
    cat: Cat,
    model: Arc<Model>,
    painter: Painter,
    player: Player,
    coats: Coats,
    prefs: Prefs,
    texts: Texts,
    flag_textures: Vec<(&'static str, String, egui::TextureHandle)>,
    mascot: Option<(f32, egui::TextureHandle)>,
    panel_icons: Option<(f32, Vec<egui::TextureHandle>, PanelIcons)>,
    voice: Voice,
    page: bool,
    startup: Startup,
    startup_on: bool,
    startup_note: Option<String>,
    volume_draft: Option<u8>,
    noted: Vec<(String, [i32; 4])>,
    scroll_noted: Option<[i32; 6]>,
    panel_deadline: Option<Instant>,
    bubble_hover: bool,
    wakes: u32,
    wakes_since: f64,
    drawn: (u32, Duration),
    framed: (u32, Duration),
    area_reads: u32,
    #[expect(clippy::type_complexity, reason = "split when the stage is reshaped")]
    work_cache: Option<(String, f64, Vec<(i32, i32, u32, u32)>)>,
    asked: [u32; 3],
    look: Look,
    pixmap: Option<Pixmap>,
    sprites: Option<Sprites>,
    layer_textures: Vec<egui::TextureHandle>,
    dirty: bool,
    was_moving: bool,
    epoch: Instant,
    #[cfg(all(unix, not(target_os = "macos")))]
    shape_at: f64,
    rendered: Option<(u32, u32)>,
    drawn_at: f64,
    safe: bool,
    placed_for: Option<String>,
    anchor: Option<egui::Rect>,
    screen: Option<Screen>,
    screen_name: Option<String>,
    areas: Vec<Area>,
    home: Option<Home>,
    game: Option<Game>,
    offered: Option<Game>,
    play_wanted: bool,
    state: Value,
    bubble: Option<Bubble>,
    menu: bool,
    renaming: Option<Renaming>,
    panel_height: f32,
    panel_veil: Option<Veil>,
    panel_seen: Option<u64>,
    panel_kind: Option<(bool, bool, Option<u64>)>,
    over: bool,
    hand: bool,
    rub: Rub,
    badge_noted: Option<(u64, i32, i32)>,
    pressed: Option<(f64, egui::Pos2)>,
    quit: bool,
    trace: bool,
    #[cfg(all(unix, not(target_os = "macos")))]
    shaper: Option<crate::shape::Shaper>,
    #[cfg(all(unix, not(target_os = "macos")))]
    monitors: Option<crate::monitors::Monitors>,
    #[cfg(all(unix, not(target_os = "macos")))]
    monitor_list: Option<(Vec<crate::monitors::Monitor>, f64)>,
    #[cfg(all(unix, not(target_os = "macos")))]
    clear_tries: u8,
    shaped: bool,
    was_wide: bool,
    veil: Option<Veil>,
    placed_at: Option<(i32, i32)>,
    yarn: Option<Yarn>,
    yarn_offered: Option<Yarn>,
    yarn_wanted: bool,
    yarn_shown: bool,
    ball_angle: f32,
    ball_mark: Option<f32>,
    ball_layers: Option<(f32, [egui::TextureHandle; 3])>,
    ball_view: Option<BallView>,
}

const CLOSE_CHOICES: [Option<u32>; 8] = [
    Some(5000),
    Some(10_000),
    Some(20_000),
    Some(30_000),
    Some(60_000),
    Some(120_000),
    Some(180_000),
    None,
];

fn close_label(texts: &Texts, close_ms: Option<u32>) -> String {
    match close_ms {
        Some(ms) if ms < 60000 => {
            texts.fill("settings.seconds", &[("n", &(ms / 1000).to_string())])
        }
        Some(ms) => texts.fill("settings.minutes", &[("n", &(ms / 60000).to_string())]),
        None => texts.get("settings.never"),
    }
}

const LANGUAGE_VALUES: [&str; 4] = ["auto", "fr", "en", "ja"];

fn close_index(close_ms: Option<u32>) -> usize {
    CLOSE_CHOICES
        .iter()
        .position(|ms| *ms == close_ms)
        .unwrap_or(1)
}

#[derive(Debug, Clone, PartialEq)]
struct Prefs {
    coat: String,
    pattern: String,
    sound: bool,
    volume: u8,
    close_ms: Option<u32>,
    hooked: Option<bool>,
    outdated: bool,
    discreet: bool,
    language: String,
    language_shown: String,
    language_system: String,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            coat: DEFAULT_COAT.into(),
            pattern: DEFAULT_PATTERN.into(),
            sound: true,
            volume: 50,
            close_ms: Some(10_000),
            hooked: None,
            outdated: false,
            discreet: false,
            language: "en".into(),
            language_shown: "en".into(),
            language_system: "en".into(),
        }
    }
}

impl Prefs {
    fn from(value: &Value, coats: &Coats) -> Prefs {
        let defaults = Prefs::default();
        let coat = value["coat"]
            .as_str()
            .filter(|coat| coats.label(coat).is_some());
        let pattern = value["pattern"]
            .as_str()
            .filter(|pattern| builtin::pattern(pattern).is_some());
        Prefs {
            coat: coat.map_or(defaults.coat, String::from),
            pattern: pattern.map_or(defaults.pattern, String::from),
            sound: value["sound"].as_bool().unwrap_or(defaults.sound),
            volume: value["volume"]
                .as_u64()
                .filter(|volume| *volume <= 100)
                .map_or(defaults.volume, |volume| volume as u8),
            close_ms: match value.get("closeMs") {
                Some(Value::Null) => None,
                Some(ms) => ms
                    .as_u64()
                    .and_then(|ms| u32::try_from(ms).ok())
                    .filter(|ms| CLOSE_CHOICES.contains(&Some(*ms)))
                    .or(defaults.close_ms),
                None => defaults.close_ms,
            },
            hooked: value["hooked"].as_bool(),
            outdated: value["outdated"].as_bool().unwrap_or(false),
            discreet: value["discreet"].as_bool().unwrap_or(false),
            language: value["language"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES.contains(code))
                .map_or(defaults.language, String::from),
            language_shown: value["languageShown"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES[1..].contains(code))
                .map_or(defaults.language_shown, String::from),
            language_system: value["languageSystem"]
                .as_str()
                .filter(|code| LANGUAGE_VALUES[1..].contains(code))
                .map_or(defaults.language_system, String::from),
        }
    }
}

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "split when the stage is reshaped"
)]
struct Outcome {
    actions: Vec<Action>,
    close_menu: bool,
    quit: bool,
    height: f32,
    controls: Vec<(String, egui::Rect)>,
    settings: bool,
    back: bool,
    startup: Option<bool>,
    volume_draft: Option<u8>,
    try_volume: Option<u8>,
    hovered: bool,
    hidden: bool,
    bubble_open: Option<bool>,
    bubble_revealed: Option<bool>,
    bubble_pressed: Option<f64>,
    card_scroll: Option<CardScroll>,
    focus: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CardScroll {
    area: egui::Rect,
    offset: f32,
    room: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Renaming {
    session: String,
    draft: String,
    fresh: bool,
    held: bool,
}

fn keep_renaming(renaming: &mut Option<Renaming>, menu: bool, page: bool) {
    if !menu || page {
        *renaming = None;
    }
}

fn board_holds(hovered: bool, renaming: Option<&Renaming>) -> bool {
    hovered || renaming.is_some_and(|open| open.held)
}

struct PageView {
    coats: Vec<(String, String, [u8; 3], [u8; 3])>,
    prefs: Prefs,
    volume: u8,
    startup_on: bool,
    startup_note: Option<String>,
    version: &'static str,
    flags: Vec<(&'static str, String, egui::TextureId)>,
    mascot: Option<(egui::TextureId, egui::Vec2)>,
}

fn view_trace(method: &str, data: &Value) -> Option<String> {
    if method == "update" {
        return None;
    }
    Some(format!(
        "view: {method} {}",
        data.to_string().chars().take(160).collect::<String>()
    ))
}

impl Stage {
    fn new(
        ctx: &egui::Context,
        paths: &Paths,
        version: &'static str,
        instance: std::fs::File,
        model: Arc<Model>,
        voice: Voice,
    ) -> Result<Stage, String> {
        let coats = Coats::parse(builtin::COATS)?;
        let waker = ctx.clone();
        let cat = Cat::start(move || waker.request_repaint(), paths, version);
        let painter = Painter::new(builtin::ART, &model)?;
        Ok(Stage {
            _lock: instance,
            version,
            cat,
            player: Player::new(model.clone()),
            model,
            painter,
            coats,
            prefs: Prefs::default(),
            texts: Texts::new("en"),
            flag_textures: Vec::new(),
            mascot: None,
            panel_icons: None,
            voice,
            page: false,
            startup: Startup::from_env(),
            startup_on: false,
            startup_note: None,
            volume_draft: None,
            noted: Vec::new(),
            scroll_noted: None,
            panel_deadline: None,
            bubble_hover: false,
            wakes: 0,
            wakes_since: 0.0,
            drawn: (0, Duration::ZERO),
            framed: (0, Duration::ZERO),
            area_reads: 0,
            work_cache: None,
            asked: [0; 3],
            look: Look::from(&Value::Null),
            pixmap: None,
            sprites: None,
            layer_textures: Vec::new(),
            dirty: true,
            was_moving: false,
            epoch: Instant::now(),
            #[cfg(all(unix, not(target_os = "macos")))]
            shape_at: 0.0,
            rendered: None,
            drawn_at: f64::NEG_INFINITY,
            safe: false,
            placed_for: None,
            anchor: None,
            screen: None,
            screen_name: None,
            areas: Vec::new(),
            home: None,
            game: None,
            offered: None,
            play_wanted: false,
            state: Value::Null,
            bubble: None,
            menu: false,
            renaming: None,
            panel_height: 120.0,
            panel_veil: None,
            panel_seen: None,
            panel_kind: None,
            over: false,
            hand: false,
            rub: Rub::default(),
            badge_noted: None,
            pressed: None,
            quit: false,
            trace: false,
            #[cfg(all(unix, not(target_os = "macos")))]
            shaper: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            monitors: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            monitor_list: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            clear_tries: 3,
            shaped: false,
            was_wide: false,
            veil: None,
            placed_at: None,
            yarn: None,
            yarn_offered: None,
            yarn_wanted: false,
            yarn_shown: false,
            ball_angle: 0.0,
            ball_mark: None,
            ball_layers: None,
            ball_view: None,
        })
    }

    fn time(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    fn apply_view(&mut self, method: &str, data: &Value, ctx: &egui::Context) {
        if let Some(line) = self.trace.then(|| view_trace(method, data)).flatten() {
            note(&line);
        }
        match method {
            "create" | "applySettings" => {
                let settings = if method == "create" {
                    &data["settings"]
                } else {
                    data
                };
                if method == "create" {
                    self.safe = data["safe"].as_bool().unwrap_or(false);
                    self.home = Home::from(&data["home"]);
                    self.apply_prefs(&data["prefs"]);
                }
                let look = Look::from(settings);
                if look != self.look {
                    self.look = look;
                    self.placed_for = None;
                    self.dirty = true;
                    let running = self.game.as_ref().is_some_and(|game| !game.over);
                    if running || self.offered.is_some() {
                        self.cat.play(None);
                    }
                    if self.yarn.is_some() || self.yarn_offered.is_some() {
                        self.cat.yarn(None);
                    }
                    if !running {
                        self.resize(ctx, look.window(&self.model));
                    }
                }
            }
            "update" => {
                self.state = data.clone();
                self.dirty = true;
            }
            "showBubble" => {
                self.bubble = Some(read_bubble(data));
                self.bubble_hover = false;
                if !bubble_waits(self.renaming.as_ref()) {
                    self.menu = false;
                }
            }
            "hideBubble" => {
                if self
                    .bubble
                    .as_ref()
                    .is_some_and(|bubble| Some(bubble.id) == data.as_u64())
                {
                    self.bubble = None;
                }
            }
            "startPlay" => {
                self.play_wanted = !self.safe;
                self.menu = false;
                if self.trace {
                    note(&format!(
                        "game: requested{}",
                        if self.safe {
                            " (safe mode: refused)"
                        } else {
                            ""
                        }
                    ));
                }
            }
            "startYarn" => {
                self.yarn_wanted = !self.safe;
                self.menu = false;
                if self.trace {
                    note(&format!(
                        "yarn: requested{}",
                        if self.safe {
                            " (safe mode: refused)"
                        } else {
                            ""
                        }
                    ));
                }
            }
            "resetHome" => {
                self.home = None;
                self.placed_for = None;
            }
            "applyPrefs" => self.apply_prefs(data),
            "destroy" => self.quit = true,
            _ => {}
        }
    }

    fn apply_prefs(&mut self, value: &Value) {
        let prefs = Prefs::from(value, &self.coats);
        if prefs.coat != self.prefs.coat || prefs.pattern != self.prefs.pattern {
            let dressed = builtin::pattern(&prefs.pattern)
                .ok_or_else(|| format!("unknown pattern: {}", prefs.pattern))
                .and_then(|template| self.coats.dress(template, &prefs.coat))
                .and_then(|svg| Painter::new(&svg, &self.model));
            match dressed {
                Ok(painter) => {
                    self.painter = painter;
                    self.sprites = None;
                    self.dirty = true;
                    if self.trace {
                        note(&format!("coat {} · pattern {}", prefs.coat, prefs.pattern));
                    }
                }
                Err(error) => note(&format!(
                    "coat {} · pattern {}: {error}",
                    prefs.coat, prefs.pattern
                )),
            }
        }
        self.voice.set(prefs.sound, prefs.volume);
        if prefs.language_shown != self.texts.code() {
            self.texts = Texts::new(&prefs.language_shown);
            self.dirty = true;
            if self.trace {
                note(&format!("language: {}", prefs.language_shown));
            }
        }
        self.prefs = prefs;
    }

    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    fn apply_command(&mut self, command: &Value, at: f64, ctx: &egui::Context) {
        let name = command["name"].as_str().unwrap_or_default();
        if self.trace && matches!(command["type"].as_str(), Some("pose" | "play" | "stop")) {
            note(&format!(
                "cat: {} {name} at {at:.1} s",
                command["type"].as_str().unwrap_or_default()
            ));
        }
        match command["type"].as_str() {
            Some("playing") => {
                if let Some(game) = self.offered.take() {
                    let size = egui::vec2(game.terrain.width, game.terrain.height);
                    self.game = Some(game);
                    self.resize(ctx, size);
                    self.menu = false;
                    if self.trace {
                        note("game: started");
                    }
                }
            }
            Some("yarnPlaying") => {
                if let Some(yarn) = self.yarn_offered.take() {
                    self.yarn = Some(yarn);
                    self.ball_angle = 0.0;
                    self.ball_mark = None;
                    self.ball_view = None;
                    self.menu = false;
                    if self.trace {
                        note("yarn: started");
                    }
                }
            }
            Some("ball") => {
                let trace = self.trace;
                if let Some(yarn) = self.yarn.as_mut()
                    && let Some(points) = command["path"].as_array()
                {
                    let path: Vec<(f64, f32, f32)> = points
                        .iter()
                        .filter_map(|point| {
                            Some((
                                point[0].as_f64()?,
                                point[1].as_f64()? as f32,
                                point[2].as_f64()? as f32,
                            ))
                        })
                        .collect();
                    let seconds = path.last().map_or(0.0, |point| point.0 / 1000.0);
                    yarn.roll(at, path);
                    if trace {
                        note(&format!("ball: rolls for {seconds:.2} s"));
                    }
                }
            }
            Some("yarnPlayed") => {
                self.yarn_offered = None;
                if let Some(yarn) = self.yarn.take() {
                    let size = self.look.window(&self.model);
                    let scale = self.look.scale(&self.model);
                    let here = yarn.motion.at(at).0;
                    if self.trace {
                        note(&format!("yarn: over, cat at {here:.0}"));
                    }
                    let moved = (here - yarn.origin).abs() >= 1.0;
                    if let Some(home) = moved
                        .then(|| {
                            home_after(&yarn.terrain, &yarn.areas, here, MIDDLE * scale, size.x)
                        })
                        .flatten()
                    {
                        self.cat.action(home_action(&home));
                        self.home = Some(home);
                    }
                    self.placed_for = None;
                }
            }
            Some(kind @ ("move" | "leap" | "climb")) if self.yarn.is_some() => {
                let trace = self.trace;
                if let Some(yarn) = self.yarn.as_mut() {
                    let from = yarn.motion.at(at);
                    let number = |key: &str, default: f32| {
                        command[key].as_f64().map_or(default, |value| value as f32)
                    };
                    let to = if kind == "climb" {
                        (from.0, number("y", from.1).max(0.0))
                    } else {
                        (number("x", from.0), number("y", 0.0).max(0.0))
                    };
                    let peak = if kind == "leap" {
                        number("peak", 0.0).max(0.0)
                    } else {
                        0.0
                    };
                    let seconds = command["seconds"].as_f64().unwrap_or(0.0).max(0.0);
                    yarn.motion = Motion {
                        from,
                        to,
                        peak,
                        start: at,
                        seconds,
                        fall: false,
                    };
                    if trace {
                        let verb = match kind {
                            "move" => "runs",
                            "leap" => "leaps",
                            _ => "climbs",
                        };
                        note(&format!(
                            "yarn: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                            from.0, from.1, to.0, to.1
                        ));
                    }
                }
            }
            Some(kind @ ("move" | "leap" | "climb")) => {
                let trace = self.trace;
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let from = game.motion.at(at);
                    let number = |key: &str, default: f32| {
                        command[key].as_f64().map_or(default, |value| value as f32)
                    };
                    let to = match kind {
                        "move" | "leap" => (number("x", from.0), number("y", 0.0).max(0.0)),
                        _ => (from.0, number("y", from.1).max(0.0)),
                    };
                    let peak = if kind == "leap" {
                        number("peak", 0.0).max(0.0)
                    } else {
                        0.0
                    };
                    let seconds = command["seconds"].as_f64().unwrap_or(0.0).max(0.0);
                    game.motion = Motion {
                        from,
                        to,
                        peak,
                        start: at,
                        seconds,
                        fall: false,
                    };
                    if trace {
                        let verb = match kind {
                            "move" => "runs",
                            "leap" => "leaps",
                            _ => "climbs",
                        };
                        note(&format!(
                            "game: {verb} from ({:.0}, {:.0}) to ({:.0}, {:.0}) in {seconds:.2} s",
                            from.0, from.1, to.0, to.1
                        ));
                    }
                }
            }
            Some("wall") => {
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let wall = command["side"].as_str().map(|side| side == "right");
                    let tilt = tilt_toward(game.tilt.as_ref(), game.wall, wall, at);
                    let turned = tilt != game.tilt;
                    game.tilt = tilt;
                    game.wall = wall;
                    self.dirty = true;
                    if self.trace {
                        note(&format!("game: wall {}", command["side"]));
                        if let Some(tilt) = tilt.filter(|_| turned) {
                            note(&format!(
                                "game: turns {} in {:.2} s",
                                if tilt.to > 0.5 {
                                    "against the wall"
                                } else {
                                    "onto its feet"
                                },
                                tilt.seconds
                            ));
                        }
                    }
                }
            }
            Some("face") => {
                let right = command["right"].as_bool().unwrap_or(false);
                if let Some(yarn) = self.yarn.as_mut() {
                    yarn.right = right;
                    #[cfg(all(unix, not(target_os = "macos")))]
                    {
                        self.shape_at = f64::NEG_INFINITY;
                    }
                    if self.trace {
                        note(&format!(
                            "yarn: faces {} at {at:.3} s",
                            if right { "right" } else { "left" }
                        ));
                    }
                } else if let Some(game) = self.game.as_mut() {
                    game.right = right;
                }
            }
            Some("played") => {
                self.offered = None;
                let size = self.look.window(&self.model);
                let scale = self.look.scale(&self.model);
                if let Some(game) = self.game.as_mut().filter(|game| !game.over) {
                    let here = game.x(at);
                    let ground =
                        floor_at(&game.terrain.floors, here).map_or(0.0, |floor| floor.ground);
                    game.motion = Motion::still((here, ground));
                    game.wall = None;
                    game.tilt = None;
                    game.over = true;
                    game.dot = None;
                    let moved = (here - game.origin).abs() >= 1.0;
                    if self.trace {
                        note(&format!(
                            "game: over, {} catch(es), cat at {here:.0}{}",
                            command["catches"],
                            if moved { "" } else { " (it did not move)" }
                        ));
                    }
                    if let Some(home) = moved
                        .then(|| {
                            home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x)
                        })
                        .flatten()
                    {
                        self.cat.action(home_action(&home));
                        self.home = Some(home);
                    }
                    self.resize(ctx, size);
                }
            }
            Some("pose") => {
                #[cfg(all(unix, not(target_os = "macos")))]
                if self.yarn.is_some() {
                    self.shape_at = f64::NEG_INFINITY;
                }
                let ease = command["ease"]
                    .as_str()
                    .and_then(Ease::parse)
                    .unwrap_or(Ease::InOut);
                let seconds = if self.safe {
                    0.0
                } else {
                    command["seconds"].as_f64().unwrap_or(0.25)
                };
                self.player.set_pose(name, at, seconds, ease);
            }
            Some("play") if !self.safe => {
                self.player.play(name, at);
            }
            Some("stop") => self.player.stop(name, at),
            Some("sound") => {
                let result = if name == "purr" {
                    self.voice.purr();
                    Ok(())
                } else {
                    self.voice.play(name)
                };
                if self.trace {
                    note(&format!(
                        "sound: {name}{}",
                        result.err().map_or_default(|error| format!(" ({error})"))
                    ));
                }
            }
            Some("hush") => self.voice.hush(),
            _ => {}
        }
        let carried_by_the_window = self.yarn.is_some()
            && matches!(
                command["type"].as_str(),
                Some("move" | "leap" | "climb" | "ball")
            );
        if !carried_by_the_window {
            self.dirty = true;
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[expect(clippy::type_complexity, reason = "split when the stage is reshaped")]
    fn read_monitors(&mut self, now: f64) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        let monitors = self.monitors.as_ref()?;
        if monitors.changed()
            || self
                .monitor_list
                .as_ref()
                .is_none_or(|(_, at)| now - at > 5.0)
        {
            match monitors.read() {
                Some(list) if !list.is_empty() => self.monitor_list = Some((list, now)),
                _ => {
                    if let Some((_, at)) = self.monitor_list.as_mut() {
                        *at = now;
                    }
                }
            }
        }
        let (list, _) = self.monitor_list.as_ref()?;
        Some(
            list.iter()
                .map(|monitor| {
                    (
                        monitor.name.clone(),
                        monitor.x,
                        monitor.y,
                        monitor.width,
                        monitor.height,
                        monitor.primary,
                    )
                })
                .collect(),
        )
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    #[expect(
        clippy::unused_self,
        clippy::type_complexity,
        reason = "only Linux reads the screens itself"
    )]
    fn read_monitors(&mut self, _now: f64) -> Option<Vec<(String, i32, i32, u32, u32, bool)>> {
        None
    }

    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    fn place(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 {
            return;
        }
        let scale = window.scale_factor();
        let now = self.time();
        let monitors: Vec<(
            String,
            winit::dpi::PhysicalPosition<i32>,
            winit::dpi::PhysicalSize<u32>,
            bool,
        )> = if let Some(list) = self.read_monitors(now) {
            list.into_iter()
                .map(|(name, x, y, width, height, primary)| {
                    (
                        name,
                        winit::dpi::PhysicalPosition::new(x, y),
                        winit::dpi::PhysicalSize::new(width, height),
                        primary,
                    )
                })
                .collect()
        } else {
            let primary = window
                .primary_monitor()
                .or_else(|| window.current_monitor());
            let handles: Vec<winit::monitor::MonitorHandle> = if cfg!(target_os = "linux") {
                window.available_monitors().collect()
            } else {
                primary.clone().into_iter().collect()
            };
            handles
                .iter()
                .map(|monitor| {
                    let (origin, area) = (monitor.position(), monitor.size());
                    let name = monitor
                        .name()
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| {
                            format!("{}x{}+{}+{}", area.width, area.height, origin.x, origin.y)
                        });
                    (name, origin, area, primary.as_ref() == Some(monitor))
                })
                .collect()
        };
        let geometry = format!(
            "{scale} {}",
            monitors
                .iter()
                .map(|monitor| format!("{monitor:?}"))
                .collect::<Vec<_>>()
                .join(";")
        );
        if self
            .work_cache
            .as_ref()
            .is_none_or(|(known, at, _)| *known != geometry || now - at > 5.0)
        {
            #[cfg(all(unix, not(target_os = "macos")))]
            let read = self
                .shaper
                .as_ref()
                .map_or_default(super::shape::Shaper::work_areas);
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let read: Vec<(i32, i32, u32, u32)> = Vec::new();
            self.work_cache = Some((geometry, now, read));
            self.area_reads += 1;
        }
        let announced = self
            .work_cache
            .as_ref()
            .map_or_default(|(_, _, areas)| areas.clone());
        let mut found = Vec::new();
        for (name, origin, area, primary) in monitors {
            let insets = reserved(
                (origin.x, origin.y),
                (area.width, area.height),
                scale,
                &announced,
            );
            let screen = work_screen(
                (origin.x, origin.y),
                (area.width, area.height),
                insets,
                scale,
            );
            found.push((
                Area {
                    name,
                    left: screen.left,
                    top: screen.top,
                    width: screen.width,
                    height: screen.height,
                    primary,
                },
                origin,
                area,
                insets,
            ));
        }
        let areas: Vec<Area> = found.iter().map(|(area, ..)| area.clone()).collect();
        if areas != self.areas {
            if self.trace {
                for (area, origin, size, _) in &found {
                    note(&format!(
                        "screen {} {}x{}+{}+{}{}",
                        area.name,
                        size.width,
                        size.height,
                        origin.x,
                        origin.y,
                        if area.primary { " (primary)" } else { "" }
                    ));
                }
            }
            self.areas = areas;
        }
        let key = format!(
            "{}x{} {:?} {:?} {}",
            size.width,
            size.height,
            self.areas,
            self.home,
            (scale * 1000.0) as i64
        );
        if self.placed_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let Some((area, fraction)) = home_area(&self.areas, self.home.as_ref()) else {
            return;
        };
        let Some((_, origin, monitor_size, insets)) =
            found.iter().find(|(known, ..)| known.name == area.name)
        else {
            return;
        };
        let (origin, monitor_size, insets) = (*origin, *monitor_size, *insets);
        let usable = (monitor_size.width as i32 - insets.left - insets.right).max(1);
        let screen = work_screen(
            (origin.x, origin.y),
            (monitor_size.width, monitor_size.height),
            insets,
            scale,
        );
        self.screen_name = Some(area.name.clone());
        self.screen = Some(screen);
        if self
            .yarn
            .as_ref()
            .is_some_and(|yarn| yarn.areas != self.areas)
        {
            self.cat.yarn(None);
            self.yarn = None;
            self.yarn_offered = None;
            if self.trace {
                note("yarn: the screens changed, the game stops");
            }
        }
        if self
            .game
            .as_ref()
            .is_some_and(|game| !game.over && game.areas != self.areas)
        {
            self.cat.play(None);
            if let Some(game) = self
                .game
                .as_mut()
                .filter(|game| game.carried.is_some() || game.falling)
            {
                let x = game.motion.to.0;
                let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
                game.carried = None;
                game.falling = true;
                game.motion = Motion::still((x, ground));
            }
        }
        let strip = self.game.as_ref().filter(|game| {
            game.fills(
                (f64::from(size.width) / scale) as f32,
                (f64::from(size.height) / scale) as f32,
            )
        });
        let left = origin.x + insets.left;
        let (x, y) = if let Some(game) = strip {
            (
                (f64::from(game.terrain.left) * scale).round() as i32,
                (f64::from(game.terrain.top) * scale).round() as i32,
            )
        } else {
            let x = if let Some(fraction) = fraction {
                left + (f64::from(fraction) * f64::from((usable - size.width as i32).max(0)))
                    .round() as i32
            } else {
                left + usable
                    - size.width as i32
                    - (f64::from(self.look.margin_right) * scale) as i32
            };
            (
                x,
                origin.y + monitor_size.height as i32
                    - insets.bottom
                    - size.height as i32
                    - (f64::from(self.look.margin_bottom) * scale) as i32,
            )
        };
        window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        self.placed_at = Some((x, y));
        settle(window);
        let scale = scale as f32;
        self.anchor = Some(egui::Rect::from_min_size(
            egui::pos2(x as f32 / scale, y as f32 / scale),
            egui::vec2(size.width as f32 / scale, size.height as f32 / scale),
        ));
        self.placed_for = Some(key);
        if self.trace {
            note(&format!(
                "window {}x{} placed at {x},{y} (screen {} {}x{})",
                size.width, size.height, area.name, monitor_size.width, monitor_size.height
            ));
        }
    }

    fn cat_rect(&self, rect: egui::Rect, at: f64) -> egui::Rect {
        let (Some(game), Some(anchor)) = (&self.game, self.anchor) else {
            return rect;
        };
        let scale = self.look.scale(&self.model);
        let (x, y) = game.motion.at(at);
        let base = rect.top() + game.terrain.top + game.terrain.base - anchor.top();
        let size = self.look.window(&self.model);
        if let Some((right, weight)) = game.lean(at) {
            let terrain = &game.terrain;
            let wall = if right {
                rect.left() + terrain.left + terrain.width - anchor.left()
            } else {
                rect.left() + terrain.left - anchor.left()
            };
            let ground = floor_at(&terrain.floors, if right { terrain.width } else { 0.0 })
                .map_or(0.0, |floor| floor.ground);
            let support = egui::pos2(wall, base - ground - cling_support(y - ground, scale));
            let stand = egui::pos2(
                rect.left() + terrain.left + x - anchor.left(),
                base - size.y - y + (TOP + self.model.ground) * scale,
            );
            return leaning(stand, support, right, weight, scale, self.model.ground).1;
        }
        let left =
            game.terrain.left + x - self.view(1.0, at).x(&self.model, MIDDLE) - anchor.left();
        let extra = if game.carried.is_some() || game.falling {
            HELD_EXTRA * scale
        } else {
            0.0
        };
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + left.round(), (base - size.y - y).round()),
            size + egui::vec2(0.0, extra.round()),
        )
    }

    fn game_field(&self) -> Result<(Terrain, f32, f32, Field), &'static str> {
        let anchor = self.anchor.ok_or("no place yet")?;
        let terrain = terrain(&self.areas).ok_or("no screen")?;
        let scale = self.look.scale(&self.model);
        let window = self.look.window(&self.model);
        let here = anchor.left() - terrain.left + MIDDLE * scale;
        let (low, high) = (
            MIDDLE * scale,
            terrain.width - (self.model.canvas.0 - MIDDLE + RIGHT) * scale,
        );
        if high - low < window.x {
            return Err("no room to run");
        }
        let ground = floor_at(&terrain.floors, here).map_or(0.0, |floor| floor.ground);
        let field = game_field_of(&terrain, here, (low, high), scale, window.y);
        Ok((terrain, here, ground, field))
    }

    fn offer_yarn(&mut self) {
        let busy = if self.yarn.is_some() || self.game.is_some() {
            Some("a game is already there")
        } else if self.yarn_offered.is_some() || self.offered.is_some() {
            Some("an offer is already waiting for its answer")
        } else {
            None
        };
        let prepared = match busy {
            Some(why) => Err(why),
            None => self.game_field(),
        };
        let (terrain, here, ground, mut field) = match prepared {
            Ok(prepared) => prepared,
            Err(why) => {
                if self.trace {
                    note(&format!("yarn: request dropped, {why}"));
                }
                return;
            }
        };
        if let Some(points) = yarn_points(&self.model) {
            field.yarn_points = Some(yarn_field(&points, self.look.scale(&self.model)));
        }
        self.yarn_offered = Some(Yarn::offered(terrain, self.areas.clone(), here, ground));
        self.cat.yarn(Some(field));
        if self.trace {
            note("yarn: offered to the brain");
        }
    }

    fn offer_game(&mut self) {
        if self.anchor.is_some()
            && terrain(&self.areas).is_some()
            && (self.game.is_some() || self.offered.is_some())
        {
            self.note_play(if self.game.is_some() {
                "a game is already there"
            } else {
                "an offer is already waiting for its answer"
            });
            return;
        }
        let (terrain, here, ground, field) = match self.game_field() {
            Ok(prepared) => prepared,
            Err(why) => {
                self.note_play(why);
                return;
            }
        };
        self.offered = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: here,
            motion: Motion::still((here, ground)),
            wall: None,
            tilt: None,
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: None,
            falling: false,
            hand: egui::Pos2::ZERO,
            abandoned: false,
        });
        self.cat.play(Some(field));
        if self.trace {
            note("game: offered to the brain");
        }
    }

    #[cfg_attr(
        not(all(unix, not(target_os = "macos"))),
        expect(clippy::unused_self, reason = "only Linux shapes the input")
    )]
    fn input_shaped(&self) -> bool {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            self.shaper.is_some()
        }
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        {
            false
        }
    }

    fn ball_center(&self, at: f64) -> Option<egui::Pos2> {
        self.yarn
            .as_ref()?
            .ball_center(self.ball_view, at, self.look.scale(&self.model))
    }

    fn ensure_ball_layers(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale(&self.model) * ctx.pixels_per_point() * 2.0;
        if self
            .ball_layers
            .as_ref()
            .is_some_and(|(done, _)| (done - scale).abs() < 1e-4)
        {
            return;
        }
        let started = Instant::now();
        match yarn_layers(builtin::YARN, scale) {
            Ok(layers) => {
                let [under, strands, over] = layers.map(|pixmap| {
                    let size = [pixmap.width() as usize, pixmap.height() as usize];
                    egui::ColorImage::from_rgba_premultiplied(size, pixmap.data())
                });
                let load =
                    |name: &str, image| ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
                self.ball_layers = Some((
                    scale,
                    [
                        load("ball-under", under),
                        load("ball-strands", strands),
                        load("ball-over", over),
                    ],
                ));
                if self.trace {
                    note(&format!(
                        "ball layers: 3 images at {scale:.2} pixels per unit, painted in {:.1} ms",
                        started.elapsed().as_secs_f64() * 1000.0
                    ));
                }
            }
            Err(error) => note(&format!("ball layers: {error}")),
        }
    }

    fn yarn_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame, at: f64) {
        let size = self.look.window(&self.model);
        let middle = self.view(1.0, at).x(&self.model, MIDDLE);
        let Some(yarn) = self.yarn.as_ref() else {
            self.yarn_shown = false;
            return;
        };
        let (x, y) = yarn.motion.at(at);
        let corner = on_screens(
            egui::Rect::from_min_size(cat_window(&yarn.terrain, x, y, middle, size), size),
            &yarn.areas,
        )
        .min;
        if let Some(window) = frame.winit_window() {
            let pixels = window.scale_factor();
            let physical = (
                (f64::from(corner.x) * pixels).round() as i32,
                (f64::from(corner.y) * pixels).round() as i32,
            );
            if self.placed_at != Some(physical) {
                window
                    .set_outer_position(winit::dpi::PhysicalPosition::new(physical.0, physical.1));
                self.placed_at = Some(physical);
            }
        }
        self.anchor = Some(egui::Rect::from_min_size(corner, size));
        let Some(ball) = yarn.ball.as_ref() else {
            return;
        };
        let scale = self.look.scale(&self.model);
        let radius = BALL_RADIUS * scale;
        let view = ball_view(
            self.ball_view,
            &yarn.terrain,
            ball,
            at,
            radius,
            BELOW * scale,
        );
        let (rect, center) = ball_rect(view, radius, &yarn.areas);
        self.ball_view = Some(view);
        let target = spin(ball.travel(at), radius);
        self.ball_angle = capped_turn(self.ball_angle, self.ball_mark, target, BALL_TURN);
        self.ball_mark = Some(target);
        let angle = self.ball_angle;
        self.ensure_ball_layers(ctx);
        let Some(layers) = self
            .ball_layers
            .as_ref()
            .map(|(_, layers)| layers.each_ref().map(eframe::egui::TextureHandle::id))
        else {
            return;
        };
        if !self.yarn_shown {
            self.yarn_shown = true;
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                self.clear_tries = 3;
            }
        }
        let builder = overlay("Pacha")
            .with_inner_size(rect.size())
            .with_position(rect.min)
            .with_mouse_passthrough(true);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("pacha-yarn"),
            builder,
            |ui, _class| {
                paint_ball(
                    ui.painter(),
                    ui.max_rect().min + (center - rect.min),
                    radius,
                    angle,
                    layers,
                );
            },
        );
    }

    fn note_play(&self, why: &str) {
        if self.trace {
            note(&format!("game: request dropped, {why}"));
        }
    }

    fn view(&self, density: f32, at: f64) -> View {
        let scale = self.look.scale(&self.model) * density;
        if let Some((right, weight)) = self.game.as_ref().and_then(|game| game.lean(at)) {
            return leaning(
                egui::Pos2::ZERO,
                egui::Pos2::ZERO,
                right,
                weight,
                scale,
                self.model.ground,
            )
            .0;
        }
        View::framed(
            scale,
            TOP,
            RIGHT,
            self.game.as_ref().is_some_and(|game| game.right)
                || self.yarn.as_ref().is_some_and(|yarn| yarn.right),
        )
    }

    fn render(&mut self, ctx: &egui::Context, rect: egui::Rect, at: f64) {
        let density = ctx.pixels_per_point();
        let (width, height) = (
            (rect.width() * density).round() as u32,
            (rect.height() * density).round() as u32,
        );
        if width == 0 || height == 0 {
            return;
        }
        if self
            .pixmap
            .as_ref()
            .is_none_or(|pixmap| pixmap.width() != width || pixmap.height() != height)
        {
            self.pixmap = Pixmap::new(width, height);
        }
        if self.trace && self.rendered != Some((width, height)) {
            note(&format!("render {width}x{height}"));
            self.rendered = Some((width, height));
        }
        let view = self.view(density, at);
        let Some(pixmap) = self.pixmap.as_mut() else {
            return;
        };
        let started = Instant::now();
        pixmap.fill(Color::TRANSPARENT);
        self.painter
            .paint(&self.model, &self.player.values(at), &view, pixmap);
        self.drawn.0 += 1;
        self.drawn.1 += started.elapsed();
    }

    fn ensure_layers(&mut self, ctx: &egui::Context) {
        let scale = self.look.scale(&self.model) * ctx.pixels_per_point() * 2.0;
        if self
            .sprites
            .as_ref()
            .is_some_and(|sprites| (sprites.scale - scale).abs() < 1e-4)
        {
            return;
        }
        let started = Instant::now();
        let sprites = self.painter.sprites(&self.model, scale);
        self.layer_textures = sprites
            .items
            .iter()
            .enumerate()
            .map(|(index, sprite)| {
                let size = [
                    sprite.pixmap.width() as usize,
                    sprite.pixmap.height() as usize,
                ];
                let image = egui::ColorImage::from_rgba_premultiplied(size, sprite.pixmap.data());
                ctx.load_texture(
                    format!("cat-layer-{index}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            })
            .collect();
        if self.trace {
            note(&format!(
                "cat layers: {} images at {scale:.2} pixels per unit, painted in {:.1} ms",
                sprites.items.len(),
                started.elapsed().as_secs_f64() * 1000.0
            ));
        }
        self.sprites = Some(sprites);
    }

    fn paint_layers(&self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some(sprites) = &self.sprites else { return };
        let view = self.view(1.0, at);
        let mut values = self.player.values(at);
        let dot = self
            .game
            .as_ref()
            .filter(|game| !game.over && game.carried.is_none())
            .and_then(|game| game.dot);
        let dot = dot.or_else(|| {
            self.ball_center(at)
                .zip(self.anchor)
                .map(|(ball, anchor)| yarn_look(ball, anchor.min, rect.min))
        });
        if let (Some(dot), Some(eyes)) = (dot, self.model.part("eyes")) {
            let eye = locate(&self.model, &values, eyes, self.model.parts[eyes].pivot);
            let (dx, dy) = gaze(
                &self.model,
                &view,
                eye,
                (dot.x - rect.min.x, dot.y - rect.min.y),
                GAZE_REACH,
            );
            values[eyes].x += dx;
            values[eyes].y += dy;
        }
        let painter = ui.painter();
        for quad in assemble(&self.model, &values, &view, sprites) {
            let Some(texture) = self.layer_textures.get(quad.sprite) else {
                continue;
            };
            let color = egui::Color32::from_white_alpha((quad.alpha * 255.0).round() as u8);
            let mut mesh = egui::Mesh::with_texture(texture.id());
            let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            for ((x, y), (u, v)) in quad.corners(sprites).into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: rect.min + egui::vec2(x, y),
                    uv: egui::pos2(u, v),
                    color,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    fn shape(&mut self, frame: &eframe::Frame, density: f32, at: f64) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let mut extra = Vec::new();
        if self.state["badge"]["count"]
            .as_u64()
            .is_some_and(|count| count > 0)
        {
            let reach = (16.0 * density * (self.look.height / 170.0)).max(12.0);
            if let Some((left, top, width, height)) = badge_square(
                &self.model,
                &self.player.values(at),
                &self.view(density, at),
                reach,
            ) {
                extra.push(x11rb::protocol::xproto::Rectangle {
                    x: left as i16,
                    y: top as i16,
                    width: width as u16,
                    height: height as u16,
                });
            }
        }
        let (Some(shaper), Some(pixmap), Some(window)) = (
            self.shaper.as_mut(),
            self.pixmap.as_ref(),
            frame.winit_window(),
        ) else {
            return;
        };
        let id = match window.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Xlib(handle)) => handle.window as u32,
            Ok(RawWindowHandle::Xcb(handle)) => handle.window.get(),
            _ => return,
        };
        let size = window.inner_size();
        let size = (size.width, size.height);
        if let Some(game) = self.game.as_ref().filter(|game| !game.over) {
            let pixels = |value: f32| (value * density).round();
            let rects: Vec<(i16, i16, u16, u16)> = game
                .areas
                .iter()
                .map(|area| {
                    let (x, y) = (
                        pixels(area.left - game.terrain.left),
                        pixels(area.top - game.terrain.top),
                    );
                    (
                        x as i16,
                        y as i16,
                        pixels(area.width) as u16,
                        pixels(area.height) as u16,
                    )
                })
                .collect();
            shaper.cover(id, size, &rects);
            if self.trace {
                note(&format!("shape: the screens, at {at:.3} s"));
            }
            return;
        }
        shaper.apply(id, size, pixmap, &extra);
        if self.trace {
            note(&format!(
                "shape: the silhouette {}x{}, at {at:.3} s",
                pixmap.width(),
                pixmap.height()
            ));
        }
    }

    fn play_input(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        strip: egui::Rect,
        at: f64,
    ) {
        let hover = response.hover_pos();
        let mut send = None;
        if let Some(game) = self.game.as_mut() {
            if game.dot != hover {
                game.dot = hover;
                let corner = self.anchor.map_or(strip.min, |anchor| anchor.min);
                let terrain = &game.terrain;
                game.unsent = Some(hover.map(|position| {
                    let (x, y) = (
                        corner.x + position.x - strip.left(),
                        corner.y + position.y - strip.top(),
                    );
                    (x - terrain.left, (terrain.top + terrain.base - y).max(0.0))
                }));
            }
            if let Some(place) = game.unsent {
                let wait = POINTER_GAP - (at - game.sent);
                if place.is_none() || wait <= 0.0 {
                    game.sent = at;
                    game.unsent = None;
                    send = Some(place);
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(wait));
                }
            }
        }
        if let Some(place) = send {
            self.cat.pointer(place.map(|(x, y)| Point {
                x: f64::from(x),
                y: f64::from(y),
            }));
        }
        let pressed = ctx.input(|input| input.pointer.any_pressed());
        if self.trace {
            let (down, up) =
                ctx.input(|input| (input.pointer.any_pressed(), input.pointer.any_released()));
            if down || up {
                note(&format!(
                    "game: button pressed {down}, released {up}, over the window {}, click {}",
                    response.hovered(),
                    response.clicked()
                ));
            }
        }
        if pressed
            || response.clicked()
            || response.secondary_clicked()
            || response.middle_clicked()
        {
            if self.trace {
                note("game: click, the game stops");
            }
            self.cat.play(None);
        }
    }

    fn resize(&mut self, ctx: &egui::Context, size: egui::Vec2) {
        let at = self.time();
        let send = if let Some(veil) = self.veil.as_mut() {
            veil.retarget((size.x, size.y))
        } else {
            self.veil = Some(Veil::new((size.x, size.y), at));
            true
        };
        if send {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        ctx.request_repaint();
        if self.trace {
            note(&format!(
                "veil: drops for {:.0}x{:.0} at {at:.3} s",
                size.x, size.y
            ));
        }
    }

    fn lift_veil(&mut self, ctx: &egui::Context, frame: &eframe::Frame, at: f64) {
        let Some(veil) = self.veil.as_mut() else {
            return;
        };
        let in_place = frame.winit_window().is_none_or(|window| {
            let scale = window.scale_factor();
            let size = window.inner_size();
            let wanted = (
                (f64::from(veil.size.0) * scale).round() as i64,
                (f64::from(veil.size.1) * scale).round() as i64,
            );
            let sized = (i64::from(size.width) - wanted.0).abs() <= 1
                && (i64::from(size.height) - wanted.1).abs() <= 1;
            let placed = self.placed_at.is_none_or(|placed| {
                window
                    .inner_position()
                    .is_ok_and(|position| (position.x, position.y) == placed)
            });
            sized && placed
        });
        let after = veil.after(in_place, at);
        if after == After::Hidden {
            ctx.request_repaint();
            return;
        }
        self.veil = None;
        self.dirty = true;
        ctx.request_repaint();
        if self.trace {
            note(&format!(
                "veil: lifted at {at:.3} s{}",
                if after == After::Gave {
                    ", the window did not follow in time"
                } else {
                    ""
                }
            ));
        }
    }

    fn start_carry(&mut self, ctx: &egui::Context, pointer: egui::Pos2) {
        let (Some(anchor), Some(terrain)) = (self.anchor, terrain(&self.areas)) else {
            return;
        };
        let middle = self.view(1.0, self.time()).x(&self.model, MIDDLE);
        if self.yarn.take().is_some() && self.trace {
            note("yarn: the cat is picked up, the game stops");
        }
        self.yarn_offered = None;
        let x = anchor.left() - terrain.left + middle;
        let ground = floor_at(&terrain.floors, x).map_or(0.0, |floor| floor.ground);
        let held = (
            pointer.x - terrain.left,
            terrain.top + terrain.base - pointer.y,
        );
        let size = egui::vec2(terrain.width, terrain.height);
        self.game = Some(Game {
            terrain,
            areas: self.areas.clone(),
            origin: x,
            motion: Motion::still((x, ground)),
            wall: None,
            tilt: None,
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: Some((x - held.0, ground - held.1)),
            falling: false,
            hand: pointer,
            abandoned: false,
        });
        self.resize(ctx, size);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        self.menu = false;
        self.page = false;
        self.dirty = true;
        self.cat.carry(true);
        if self.trace {
            note(&format!("carry: picked up from ({x:.0}, {ground:.0})"));
            note("cursor: grabbing");
        }
    }

    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    fn carry_input(&mut self, ctx: &egui::Context, whole: egui::Rect, at: f64) {
        let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
        let (latest, down, moved) = ctx.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_down(),
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerMoved(_))),
            )
        });
        let scale = self.look.scale(&self.model);
        let size = self.look.window(&self.model);
        let (low, high_margin) = (
            MIDDLE * scale,
            (self.model.canvas.0 - MIDDLE + RIGHT) * scale,
        );
        let trace = self.trace;
        let veiled = self.veil.is_some();
        if trace {
            let seen: Vec<String> = ctx.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::PointerButton {
                            pressed,
                            button,
                            pos,
                            ..
                        } => Some(format!(
                            "button {button:?} {} at {:.0},{:.0}",
                            if *pressed { "pressed" } else { "released" },
                            pos.x,
                            pos.y
                        )),
                        egui::Event::PointerGone => Some("pointer left".into()),
                        _ => None,
                    })
                    .collect()
            });
            if !seen.is_empty() {
                note(&format!(
                    "carry: {} (veil {veiled}, button held {down})",
                    seen.join(", ")
                ));
            }
        }
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if let Some(offset) = game.carried {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(position) = latest.filter(|_| moved && !veiled) {
                game.hand = corner + (position - whole.min);
            }
            let terrain = &game.terrain;
            let here = (
                game.hand.x - terrain.left + offset.0,
                terrain.top + terrain.base - game.hand.y + offset.1,
            );
            if game.motion.to != here {
                game.motion = Motion::still(here);
                self.dirty = true;
            }
            if !down {
                let (x, y) = game.motion.at(at);
                let x = x.clamp(low, (game.terrain.width - high_margin).max(low));
                let ground = floor_at(&game.terrain.floors, x).map_or(0.0, |floor| floor.ground);
                game.carried = None;
                game.falling = true;
                game.motion = fall((x, y.max(ground)), ground, at);
                if trace {
                    note(&format!(
                        "carry: dropped at ({x:.0}, {y:.0}), falling for {:.2} s",
                        game.motion.seconds
                    ));
                }
            }
            return;
        }
        if !game.falling || game.motion.gliding(at) {
            return;
        }
        game.falling = false;
        game.over = true;
        let here = game.motion.to.0;
        let moved = (here - game.origin).abs() >= 1.0;
        let home = moved
            .then(|| home_after(&game.terrain, &game.areas, here, MIDDLE * scale, size.x))
            .flatten();
        self.resize(ctx, size);
        self.dirty = true;
        self.cat.carry(false);
        if trace {
            note(&format!(
                "carry: landed{}",
                home.as_ref().map_or_default(|home| format!(
                    ", screen {}",
                    home.screen.as_deref().unwrap_or("?")
                ))
            ));
        }
        if let Some(home) = home {
            self.cat.action(home_action(&home));
            self.home = Some(home);
        }
    }

    fn on_cat(&self, ctx: &egui::Context, rect: egui::Rect, position: egui::Pos2) -> bool {
        let Some(pixmap) = &self.pixmap else {
            return false;
        };
        let density = ctx.pixels_per_point();
        let (x, y) = (
            ((position.x - rect.left()) * density) as i64,
            ((position.y - rect.top()) * density) as i64,
        );
        if x < 0 || y < 0 {
            return false;
        }
        pixmap
            .pixel(x as u32, y as u32)
            .is_some_and(|pixel| pixel.alpha() > 24)
    }

    fn badge_spot(&self, rect: egui::Rect, at: f64) -> Option<(egui::Pos2, f32, u64, bool)> {
        let badge = &self.state["badge"];
        let count = badge["count"].as_u64().filter(|count| *count > 0)?;
        let head = self.model.part("head")?;
        let view = self.view(1.0, at);
        let (x, y) = locate(&self.model, &self.player.values(at), head, BADGE_AT);
        let point = egui::pos2(
            rect.left() + view.x(&self.model, x),
            rect.top() + view.dy + y * view.scale,
        );
        Some((point, view.scale, count, badge["tone"] == "urgent"))
    }

    fn badge_radius(&self) -> f32 {
        (11.0 * (self.look.height / 170.0)).max(8.0)
    }

    fn on_badge(&self, rect: egui::Rect, at: f64, position: egui::Pos2) -> bool {
        self.badge_spot(rect, at)
            .is_some_and(|(center, ..)| position.distance(center) <= self.badge_radius() + 4.0)
    }

    fn badge(&mut self, ui: &egui::Ui, rect: egui::Rect, at: f64) {
        let Some((center, _, count, urgent)) = self.badge_spot(rect, at) else {
            return;
        };
        let radius = self.badge_radius();
        if self.trace && self.badge_noted != Some((count, center.x as i32, center.y as i32)) {
            self.badge_noted = Some((count, center.x as i32, center.y as i32));
            note(&format!(
                "badge {count} at ({:.0}, {:.0}), radius {radius:.0}",
                center.x, center.y
            ));
        }
        let color = if urgent { URGENT } else { INFO };
        let painter = ui.painter();
        painter.circle(
            center,
            radius + 2.0,
            egui::Color32::WHITE,
            egui::Stroke::NONE,
        );
        painter.circle(center, radius, color, egui::Stroke::NONE);
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            if count > 9 {
                "9+".to_string()
            } else {
                count.to_string()
            },
            egui::FontId::proportional(radius * 1.25),
            egui::Color32::WHITE,
        );
    }

    #[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
    fn panel(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.anchor else { return };
        let scale = self.look.scale(&self.model);
        let tip = egui::pos2(
            anchor.left() + 185.0 * scale,
            anchor.top() + (TOP + EARS - 4.0) * scale,
        );
        let left = (anchor.right() - PANEL_WIDTH).min(tip.x - 60.0).max(0.0);
        let height = self.panel_height;
        let place = egui::pos2(left, tip.y - height);
        let builder = overlay("Pacha")
            .with_inner_size([PANEL_WIDTH, height])
            .with_position(place);
        let frame_nr = ctx.cumulative_frame_nr();
        let fresh = self.panel_seen.is_none_or(|seen| seen + 1 < frame_nr);
        self.panel_seen = Some(frame_nr);
        let kind = (
            self.menu,
            self.menu && self.page,
            if self.menu {
                None
            } else {
                self.bubble.as_ref().map(|bubble| bubble.id)
            },
        );
        let now = self.time();
        if fresh || self.panel_kind != Some(kind) {
            self.panel_veil = Some(Veil::new((PANEL_WIDTH, height), now));
        }
        self.panel_kind = Some(kind);
        #[cfg(all(unix, not(target_os = "macos")))]
        if fresh {
            self.clear_tries = 3;
        }
        let mut veil = self.panel_veil.take();
        let (bubble, state, menu, moved) = (
            self.bubble.clone(),
            self.state.clone(),
            self.menu,
            self.home.is_some(),
        );
        let yarn_allowed = self.bubble.is_none();
        let icon_scale = icon_scale(ctx.pixels_per_point());
        if self
            .panel_icons
            .as_ref()
            .is_none_or(|(scale, _, _)| (*scale - icon_scale).abs() > 1e-3)
        {
            self.panel_icons =
                panel_icons(ctx, icon_scale).map(|(handles, icons)| (icon_scale, handles, icons));
        }
        let icons = self.panel_icons.as_ref().map(|(_, _, icons)| *icons);
        if menu && self.page && self.flag_textures.is_empty() {
            for (code, name) in languages() {
                if let Some(pixmap) = flags::flag(code, 40) {
                    let image = egui::ColorImage::from_rgba_premultiplied([40, 40], pixmap.data());
                    self.flag_textures.push((
                        code,
                        name,
                        ctx.load_texture(
                            format!("flag-{code}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        ),
                    ));
                }
            }
        }
        let ppp = ctx.pixels_per_point();
        if menu
            && self.page
            && self
                .mascot
                .as_ref()
                .is_none_or(|(known, _)| (*known - ppp).abs() > 0.01)
        {
            let height = (12.0 * ppp).round().max(5.0) as u32;
            self.mascot = mascot_pixmap(height).map(|pixmap| {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [pixmap.width() as usize, pixmap.height() as usize],
                    pixmap.data(),
                );
                (
                    ppp,
                    ctx.load_texture("claude-code", image, egui::TextureOptions::LINEAR),
                )
            });
        }
        let page = (menu && self.page).then(|| PageView {
            coats: self
                .coats
                .names()
                .into_iter()
                .filter_map(|id| {
                    let (main, light) = self.coats.swatch(id)?;
                    Some((
                        id.to_string(),
                        self.texts.get(&format!("coat.{id}")),
                        main,
                        light,
                    ))
                })
                .collect(),
            prefs: self.prefs.clone(),
            volume: self.volume_draft.unwrap_or(self.prefs.volume),
            startup_on: self.startup_on,
            startup_note: self.startup_note.clone(),
            version: self.version,
            flags: self
                .flag_textures
                .iter()
                .map(|(code, name, texture)| (*code, name.clone(), texture.id()))
                .collect(),
            mascot: self
                .mascot
                .as_ref()
                .map(|(ppp, texture)| (texture.id(), texture.size_vec2() / *ppp)),
        });
        let tail_x = tip.x - left;
        let mut renaming = self.renaming.take();
        keep_renaming(&mut renaming, menu, self.page);
        let trace = self.trace;
        let texts = &self.texts;
        let clock = now;
        let outcome = ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("pacha-panel"), builder, |ui, _class| {
            let in_place = ui.input(|input| input.viewport().inner_rect).is_some_and(|rect| {
                (rect.left() - place.x).abs() <= 1.0 && (rect.top() - place.y).abs() <= 1.0 && (rect.width() - PANEL_WIDTH).abs() <= 1.0 && (rect.height() - height).abs() <= 1.0
            });
            let hidden = veil.as_mut().is_some_and(|veil| veil.after(in_place, clock) == After::Hidden);
            if hidden {
                ui.set_invisible();
            }
            quiet_keys(ui.ctx(), renaming.is_some());
            if trace {
                let (hover, pressed, released) = ui.input(|input| (input.pointer.hover_pos(), input.pointer.any_pressed(), input.pointer.any_released()));
                if pressed || released {
                    note(&format!("panel: pointer {hover:?}, press {pressed}, release {released}, size {:?}", ui.max_rect().size()));
                }
                for line in button_events(ui.ctx()) {
                    note(&format!("panel at {clock:.3} s: {line}"));
                }
            }
            let mut outcome = if let (Some(page), Some(icons)) = (&page, icons.as_ref()) {
                settings(ui, page, tail_x, texts, icons)
            } else if let (true, Some(icons)) = (menu, icons.as_ref()) {
                table(ui, &state, tail_x, moved, yarn_allowed, texts, icons, &mut renaming)
            } else if let (Some(bubble), Some(icons)) = (&bubble, icons.as_ref()) {
                speech(ui, bubble, tail_x, texts, icons)
            } else {
                Outcome::default()
            };
            outcome.hovered = ui.input(|input| input.pointer.hover_pos().is_some());
            outcome.hidden = hidden;
            outcome
        });
        self.renaming = renaming;
        if outcome.focus {
            ctx.send_viewport_cmd_to(
                egui::ViewportId::from_hash_of("pacha-panel"),
                egui::ViewportCommand::Focus,
            );
            if trace {
                note("panel: asks for the keyboard");
            }
        }
        if !outcome.hidden && veil.take().is_some() && trace {
            note(&format!("panel: shown at {now:.3} s"));
        }
        if (outcome.height - self.panel_height).abs() > 0.5 && outcome.height > 0.0 {
            self.panel_height = outcome.height;
            match veil.as_mut() {
                Some(veil) => {
                    veil.retarget((PANEL_WIDTH, outcome.height));
                }
                None => veil = Some(Veil::new((PANEL_WIDTH, outcome.height), now)),
            }
        }
        if veil.is_some() {
            ctx.request_repaint();
        }
        self.panel_veil = veil;
        let clock = ctx.input(|input| input.time);
        if let Some(bubble) = self.bubble.as_mut() {
            if let Some(open) = outcome.bubble_open {
                bubble.open = open;
            }
            if let Some(revealed) = outcome.bubble_revealed {
                bubble.revealed = revealed;
                bubble.armed_since = Some(clock);
            }
            if let Some(pressed) = outcome.bubble_pressed {
                bubble.pressed_at = Some(pressed);
            }
            if bubble.armed_since.is_none() && !outcome.hidden && !menu {
                bubble.armed_since = Some(clock);
            }
            if bubble.decision.is_some() && !armed(bubble.armed_since, clock) {
                let left = bubble
                    .armed_since
                    .map_or(ARM_SECONDS, |since| ARM_SECONDS - (clock - since));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.02)));
            }
        }
        for action in outcome.actions {
            if self.trace {
                note(&format!("gesture: {}", json!(action)));
            }
            if matches!(action, Action::BubbleClosed { .. }) {
                self.bubble = None;
            }
            self.cat.action(action);
        }
        if self.trace {
            let controls: Vec<(String, [i32; 4])> = outcome
                .controls
                .iter()
                .map(|(label, rect)| {
                    (
                        label.clone(),
                        [rect.left(), rect.top(), rect.width(), rect.height()]
                            .map(|value| value.round() as i32),
                    )
                })
                .collect();
            if controls != self.noted {
                for (label, [x, y, width, height]) in &controls {
                    note(&format!("control \"{label}\" {x} {y} {width} {height}"));
                }
                self.noted = controls;
            }
            let scroll = outcome.card_scroll.map(|scroll| {
                [
                    scroll.area.left(),
                    scroll.area.top(),
                    scroll.area.width(),
                    scroll.area.height(),
                    scroll.offset,
                    scroll.room,
                ]
                .map(|value| value.round() as i32)
            });
            if scroll != self.scroll_noted {
                if let Some([x, y, width, height, offset, room]) = scroll {
                    note(&format!(
                        "card {x} {y} {width} {height} scrolled {offset} of {room}"
                    ));
                }
                self.scroll_noted = scroll;
            }
        }
        if outcome.settings {
            self.page = true;
            self.startup_note = None;
            self.read_startup();
        }
        if outcome.back {
            self.page = false;
        }
        if let Some(enable) = outcome.startup {
            let result = self.startup.set(&self.startup.target(), enable);
            self.read_startup();
            self.startup_note = startup_note(&self.texts, enable, self.startup_on, result);
        }
        if let Some(volume) = outcome.volume_draft {
            self.volume_draft = Some(volume);
        }
        if let Some(volume) = outcome.try_volume {
            self.volume_draft = None;
            self.voice.set(self.prefs.sound, volume);
            let result = self.voice.play("mrrp");
            if self.trace {
                note(&format!(
                    "sound: mrrp at volume {volume}{}",
                    result.err().map_or_default(|error| format!(" ({error})"))
                ));
            }
        }
        if outcome.close_menu {
            self.menu = false;
        }
        if self.menu {
            if board_holds(outcome.hovered, self.renaming.as_ref()) {
                self.panel_deadline = None;
            } else if self.panel_deadline.is_none() {
                self.panel_deadline = self
                    .prefs
                    .close_ms
                    .map(|ms| Instant::now() + Duration::from_millis(u64::from(ms)));
            }
            if let Some(deadline) = self.panel_deadline {
                let now = Instant::now();
                if now >= deadline {
                    self.menu = false;
                    ctx.request_repaint();
                    if self.trace {
                        note("panel: closed by itself");
                    }
                } else {
                    ctx.request_repaint_after(deadline - now);
                }
            }
        }
        if !self.menu {
            self.panel_deadline = None;
        }
        if !self.menu && self.bubble.is_some() && outcome.hovered != self.bubble_hover {
            self.bubble_hover = outcome.hovered;
            self.cat.action(Action::BubbleHover {
                on: outcome.hovered,
            });
        }
        if !self.menu {
            self.page = false;
        }
        if outcome.quit {
            self.quit = true;
        }
    }

    fn read_startup(&mut self) {
        self.startup_on = self.startup.enabled();
        if self.trace {
            note(&format!(
                "settings: autostart {}",
                if self.startup_on { "yes" } else { "no" }
            ));
        }
    }
}

impl Stage {
    fn frame_ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.place(frame);
        let at = self.time();
        self.lift_veil(&ctx, frame, at);
        let whole = ui.max_rect();
        if std::mem::take(&mut self.play_wanted) {
            self.offer_game();
        }
        if std::mem::take(&mut self.yarn_wanted) {
            self.offer_yarn();
        }
        self.yarn_frame(&ctx, frame, at);
        let wide = self
            .game
            .as_ref()
            .is_some_and(|game| game.fills(whole.width(), whole.height()));
        if !wide && self.game.as_ref().is_some_and(|game| game.over) {
            self.game = None;
            self.dirty = true;
        }
        let playing = self.game.as_ref().is_some_and(|game| !game.over);
        let rect = self.cat_rect(whole, at);
        let moving = self.player.moving(at);
        let density = ctx.pixels_per_point();
        let wanted = (
            (rect.width() * density).round() as u32,
            (rect.height() * density).round() as u32,
        );
        let resized = self
            .pixmap
            .as_ref()
            .is_none_or(|pixmap| (pixmap.width(), pixmap.height()) != wanted);
        let outline_due = moving && at - self.drawn_at >= 0.5;
        if self.game.is_none()
            && (outline_due || (self.was_moving && !moving) || self.dirty || resized)
        {
            self.render(&ctx, rect, at);
            self.drawn_at = at;
            self.dirty = false;
            self.shaped = false;
        }
        self.ensure_layers(&ctx);
        #[cfg(all(unix, not(target_os = "macos")))]
        if (!moving && !self.shaped)
            || (moving && at - self.shape_at > 0.5)
            || wide != self.was_wide
        {
            self.shape(frame, ctx.pixels_per_point(), at);
            self.shaped = !moving;
            self.shape_at = at;
        }
        self.was_wide = wide;
        self.was_moving = moving;
        self.interact(&ctx, ui, whole, rect, at, wide, playing);
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.clear_tries > 0 {
            self.clear_tries -= 1;
            let cleared = self
                .shaper
                .as_mut()
                .map_or_default(super::shape::Shaper::clear_backgrounds);
            if self.trace {
                for id in cleared {
                    note(&format!("transparent background: window {id:#x}"));
                }
            }
        }
        if self.veil.is_some() {
            return;
        }
        let rect = self.cat_rect(whole, at);
        self.paint_layers(ui, rect, at);
        if self
            .game
            .as_ref()
            .is_none_or(|game| game.lean(at).is_none())
        {
            self.badge(ui, rect, at);
        }
        if let Some(dot) = self
            .game
            .as_ref()
            .filter(|game| !game.over)
            .and_then(|game| game.dot)
        {
            let painter = ui.painter();
            painter.circle_filled(
                dot,
                11.0,
                egui::Color32::from_rgba_unmultiplied(0xff, 0x2d, 0x2d, 50),
            );
            painter.circle_filled(dot, 5.5, LASER);
            painter.circle_filled(
                dot + egui::vec2(-1.6, -1.6),
                1.5,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210),
            );
        }
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "split when the stage is reshaped"
    )]
    fn interact(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        whole: egui::Rect,
        rect: egui::Rect,
        at: f64,
        wide: bool,
        playing: bool,
    ) {
        if self.trace {
            for line in button_events(ctx) {
                note(&format!("cat window at {at:.3} s: {line}"));
            }
        }
        let response = ui.allocate_rect(whole, egui::Sense::click());
        if self.game.is_some() {
            self.over = false;
            let carrying = self
                .game
                .as_ref()
                .is_some_and(|game| game.carried.is_some() || game.falling);
            if carrying {
                self.carry_input(ctx, whole, at);
            } else if playing && wide && self.veil.is_none() {
                self.play_input(ctx, &response, whole, at);
            } else if stalled(playing, wide, self.veil.is_some())
                && let Some(game) = self.game.as_mut().filter(|game| !game.abandoned)
            {
                game.abandoned = true;
                note(&format!(
                    "game: the window ({:.0}x{:.0}) is not the play strip ({:.0}x{:.0}), the game stops",
                    whole.width(),
                    whole.height(),
                    game.terrain.width,
                    game.terrain.height
                ));
                self.cat.play(None);
            }
            return;
        }

        let pointer = response
            .hover_pos()
            .filter(|position| self.on_cat(ctx, rect, *position));
        if pointer.is_some() && !self.over {
            self.cat.gesture(Gesture::Hover);
        }
        self.over = pointer.is_some();
        let scrolled =
            pointer.is_some() && ctx.input(|input| input.smooth_scroll_delta.length_sq() > 0.0);
        let (pressed_now, primary_down, latest) = ctx.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
            )
        });
        if pressed_now && self.over {
            self.pressed = latest.map(|position| (at, position));
        }
        if let Some((since, from)) = self.pressed {
            if !primary_down {
                self.pressed = None;
            } else if let Some(now) = latest {
                if grip_after(since, at, (now - from).length()) {
                    self.pressed = None;
                    let corner = self.anchor.map_or(whole.min, |anchor| anchor.min);
                    self.start_carry(ctx, corner + (now - whole.min));
                    return;
                }
                ctx.request_repaint_after(Duration::from_secs_f64(
                    (since + GRIP_SECONDS - at).max(0.01),
                ));
            }
        }
        let rubbed = self.pressed.is_none()
            && self.yarn.is_none()
            && self.rub.track(pointer.map(|position| position.x), at);
        if rubbed || (scrolled && at - self.rub.last_pet > 0.4) {
            self.rub.last_pet = at;
            self.cat.gesture(Gesture::Pet);
        }
        if self.trace && (response.clicked() || response.secondary_clicked()) {
            note(&format!(
                "click on the cat window (on the cat: {})",
                self.over
            ));
        }
        let on_badge = response
            .hover_pos()
            .is_some_and(|position| self.on_badge(rect, at, position));
        let hand = self.over || on_badge;
        if hand {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if hand != self.hand {
            self.hand = hand;
            if self.trace {
                note(if hand {
                    "cursor: hand"
                } else {
                    "cursor: arrow"
                });
            }
        }
        let clicked = response.clicked() || response.secondary_clicked();
        if self.yarn.is_some() {
            if ends_the_yarn_game(
                clicked || response.middle_clicked(),
                self.over || on_badge,
                self.input_shaped(),
            ) {
                if self.trace {
                    note("yarn: click, the game stops");
                }
                self.cat.yarn(None);
            }
        } else {
            if clicked && (self.over || on_badge) {
                self.menu = !self.menu;
                self.page = false;
                if self.menu {
                    self.cat.action(Action::MenuOpened);
                }
            }
            if response.middle_clicked() && self.over {
                self.cat.action(Action::Play);
            }
        }

        if !self.menu {
            self.panel_deadline = None;
            self.renaming = None;
        }
        if self.menu || self.bubble.is_some() {
            self.panel(ctx);
        }
    }

    fn step(&mut self, ctx: &egui::Context) {
        if self.trace {
            self.wakes += 1;
            let now = self.time();
            if now - self.wakes_since >= 5.0 {
                note(&format!(
                    "wakes at {now:.1} s: {} in {:.0} s (asked by animation {}, near deadline {}, voice {}, menu: {}, bubble: {}, voice {:?})",
                    self.wakes,
                    now - self.wakes_since,
                    self.asked[0],
                    self.asked[1],
                    self.asked[2],
                    self.menu,
                    self.bubble.is_some(),
                    self.voice.status()
                ));
                let average = |total: Duration, count: u32| {
                    total.as_secs_f64() * 1000.0 / f64::from(count.max(1))
                };
                note(&format!(
                    "drawing at {now:.1} s: {} silhouettes painted, {:.2} ms each, {} passes through ui (cat assembled), {:.2} ms each",
                    self.drawn.0,
                    average(self.drawn.1, self.drawn.0),
                    self.framed.0,
                    average(self.framed.1, self.framed.0)
                ));
                note(&format!("work areas read {} times", self.area_reads));
                self.drawn = (0, Duration::ZERO);
                self.framed = (0, Duration::ZERO);
                self.area_reads = 0;
                self.wakes = 0;
                self.asked = [0; 3];
                self.wakes_since = now;
            }
        }
        self.cat.pump();
        for (method, data) in self.cat.take_views() {
            self.apply_view(method, &data, ctx);
        }
        let at = self.time();
        let commands = self.cat.take_commands();
        let refused = offer_refused(self.offered.is_some(), &commands, "playing");
        let yarn_refused = offer_refused(self.yarn_offered.is_some(), &commands, "yarnPlaying");
        for command in commands {
            self.apply_command(&command, at, ctx);
        }
        if refused {
            self.offered = None;
            if self.trace {
                note("game: the brain did not take the game");
            }
        }
        if yarn_refused {
            self.yarn_offered = None;
            if self.trace {
                note("yarn: the brain did not take the game");
            }
        }
        self.player.prune(at);
        let before = self.trace.then(|| self.voice.status());
        if let Some(wait) = self.voice.tick() {
            ctx.request_repaint_after(wait);
            self.asked[2] += 1;
        }
        if let Some(before) = before
            && self.voice.status() != before
        {
            note(&format!(
                "voice at {:.1} s: {:?} → {:?}",
                self.time(),
                before,
                self.voice.status()
            ));
        }
        if self.quit || self.cat.stopped() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let gliding = self.game.as_ref().is_some_and(|game| game.gliding(at))
            || self.yarn.as_ref().is_some_and(|yarn| {
                yarn.motion.gliding(at) || yarn.ball.as_ref().is_some_and(|ball| ball.moving(at))
            });
        let fps = if gliding {
            Some(pacha_puppet::anim::DEFAULT_FPS)
        } else {
            self.player.wanted_fps(at)
        };
        if let Some(fps) = fps {
            ctx.request_repaint_after(Duration::from_secs_f32(1.0 / fps));
            self.asked[0] += 1;
        }
        if let Some(wait) = self.cat.wait() {
            ctx.request_repaint_after(wait.max(Duration::from_millis(1)));
            if wait < Duration::from_millis(200) {
                self.asked[1] += 1;
            }
        }
    }
}

impl eframe::App for Stage {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.step(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let started = Instant::now();
        self.frame_ui(ui, frame);
        if self.cat.has_output() {
            ui.ctx().request_repaint();
        }
        self.framed.0 += 1;
        self.framed.1 += started.elapsed();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.voice.stop_all();
        self.cat.stop();
    }
}

fn button_events(ctx: &egui::Context) -> Vec<String> {
    ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => Some(format!(
                    "{button:?} {} at ({:.0}, {:.0})",
                    if *pressed { "pressed" } else { "released" },
                    pos.x,
                    pos.y
                )),
                egui::Event::PointerGone => Some("pointer gone".into()),
                _ => None,
            })
            .collect()
    })
}

const CROSS: f32 = 26.0;

struct Framed {
    height: f32,
    cross: egui::Rect,
    closed: bool,
    back: egui::Rect,
    went_back: bool,
}

fn tail_base(frame: egui::Rect) -> f32 {
    frame.bottom() - 2.0
}

fn tail_points(frame: egui::Rect, tail_x: f32) -> [egui::Pos2; 3] {
    let base = tail_base(frame);
    let x = tail_x.clamp(frame.left() + 26.0, frame.right() - 26.0);
    [
        egui::pos2(x - 9.0, base - 3.0),
        egui::pos2(x + 9.0, base - 3.0),
        egui::pos2(x + 3.0, base + TAIL),
    ]
}

fn balloon(
    ui: &mut egui::Ui,
    tail_x: f32,
    closable: bool,
    back: Option<egui::TextureId>,
    content: impl FnOnce(&mut egui::Ui),
) -> Framed {
    let frame = egui::Frame::new()
        .fill(PAPER)
        .stroke(egui::Stroke::new(1.5, INK))
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(14, 11))
        .outer_margin(egui::Margin::same(2));
    let response = frame
        .show(ui, |ui| {
            ui.set_width(PANEL_WIDTH - 2.0 * 14.0 - 2.0 * 2.0 - 3.0);
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            content(ui);
        })
        .response;
    let base = tail_base(response.rect);
    let [left, right, tip] = tail_points(response.rect, tail_x);
    let edge = |top: egui::Pos2| top + (tip - top) * ((base - top.y) / (tip.y - top.y));
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(
        vec![left, right, tip],
        PAPER,
        egui::Stroke::NONE,
    ));
    painter.line_segment([edge(left), tip], egui::Stroke::new(1.5, INK));
    painter.line_segment([edge(right), tip], egui::Stroke::new(1.5, INK));
    let height = response.rect.height() + TAIL + 2.0;
    if !closable {
        return Framed {
            height,
            cross: egui::Rect::NOTHING,
            closed: false,
            back: egui::Rect::NOTHING,
            went_back: false,
        };
    }
    let cross = egui::Rect::from_center_size(
        egui::pos2(
            response.rect.right() - CROSS_INSET,
            response.rect.top() + CROSS_DROP,
        ),
        egui::vec2(22.0, 22.0),
    );
    let clicked = ui.interact(cross, ui.scope_id().with("close"), egui::Sense::click());
    let painter = ui.painter();
    painter.circle_filled(
        cross.center(),
        11.0,
        if clicked.hovered() { PILL_HOVER } else { PILL },
    );
    let (arm, color) = (4.5, if clicked.hovered() { INK } else { MUTED });
    let center = cross.center();
    painter.line_segment(
        [
            center + egui::vec2(-arm, -arm),
            center + egui::vec2(arm, arm),
        ],
        egui::Stroke::new(1.8, color),
    );
    painter.line_segment(
        [
            center + egui::vec2(-arm, arm),
            center + egui::vec2(arm, -arm),
        ],
        egui::Stroke::new(1.8, color),
    );
    let (back, went_back) = match back {
        Some(chevron) => {
            let spot = egui::Rect::from_center_size(
                egui::pos2(
                    response.rect.left() + CROSS_INSET,
                    response.rect.top() + CROSS_DROP,
                ),
                egui::vec2(22.0, 22.0),
            );
            let pressed = ui.interact(spot, ui.scope_id().with("back"), egui::Sense::click());
            let painter = ui.painter();
            painter.circle_filled(
                spot.center(),
                11.0,
                if pressed.hovered() { PILL_HOVER } else { PILL },
            );
            draw_icon(
                painter,
                chevron,
                spot.center(),
                15.0,
                if pressed.hovered() { INK } else { MUTED },
            );
            (spot, pressed.clicked())
        }
        None => (egui::Rect::NOTHING, false),
    };
    Framed {
        height,
        cross,
        closed: clicked.clicked(),
        back,
        went_back,
    }
}

fn pill(ui: &mut egui::Ui, label: &str, check: egui::TextureId) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), INK);
    let size = egui::vec2(galley.size().x + 32.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        11.0,
        if response.hovered() { PILL_HOVER } else { PILL },
    );
    draw_icon(
        painter,
        check,
        egui::pos2(rect.left() + 13.0, rect.center().y),
        15.0,
        INK,
    );
    painter.galley(
        egui::pos2(rect.left() + 23.0, rect.center().y - galley.size().y / 2.0),
        galley,
        INK,
    );
    response
}

fn big_button(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    primary: bool,
    enabled: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::click());
    let hovered = enabled && response.hovered();
    let fade = |color: egui::Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(0.4)
        }
    };
    let (fill, text) = if primary {
        (if hovered { INK_DEEP } else { INK }, PAPER)
    } else {
        (if hovered { PILL } else { PAPER }, INK)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        17.0,
        fade(fill),
        egui::Stroke::new(1.0, fade(INK)),
        egui::StrokeKind::Inside,
    );
    let galley = painter.layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(13.5),
        fade(text),
    );
    let check = if primary { 13.0 + 6.0 } else { 0.0 };
    let content = check + galley.size().x;
    let left = rect.center().x - content / 2.0;
    if primary {
        let y = rect.center().y;
        let points = [
            egui::pos2(left + 1.5, y + 0.5),
            egui::pos2(left + 5.0, y + 4.0),
            egui::pos2(left + 11.5, y - 3.5),
        ];
        painter.add(egui::Shape::line(
            points.to_vec(),
            egui::Stroke::new(2.0, fade(text)),
        ));
    }
    painter.galley(
        egui::pos2(left + check, rect.center().y - galley.size().y / 2.0),
        galley,
        fade(text),
    );
    response
}

#[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
fn card(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    decision: &Decision,
    texts: &Texts,
    outcome: &mut Outcome,
) {
    let hidden = decision.masked && !bubble.revealed;
    let font = egui::FontId::monospace(13.0);
    let inner = ui.available_width() - 2.0 * 10.0 - 2.0;
    let mut job = egui::text::LayoutJob::default();
    let format = |color: egui::Color32| egui::TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };
    if hidden {
        job.append("•••••• ••• ••••••••", 0.0, format(SOFT));
    } else {
        for (index, line) in decision.lines.iter().enumerate() {
            let color = match line.tone {
                Tone::Plain => INK,
                Tone::Muted => MUTED,
                Tone::Removed => QUIT,
                Tone::Added => WIRED,
            };
            let text = if index + 1 < decision.lines.len() {
                format!("{}\n", line.text)
            } else {
                line.text.clone()
            };
            job.append(&text, 0.0, format(color));
        }
    }
    job.wrap.max_width = inner;
    job.wrap.break_anywhere = true;
    let mut galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job.clone()));
    let scrolls = card_scrolls(galley.rows.len(), bubble.open);
    if scrolls {
        job.wrap.max_width = inner - 12.0;
        galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
    }
    let rows = galley.rows.len();
    let row = galley.size().y / rows.max(1) as f32;
    let (visible, long) = card_view(rows, bubble.open);
    let shown = egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(egui::Stroke::new(1.0, CARD_EDGE))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(inner);
            ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
            let area = egui::ScrollArea::vertical()
                .id_salt(("card", bubble.id))
                .max_height(visible as f32 * row)
                .min_scrolled_height(0.0)
                .auto_shrink([false, true])
                .scroll_source(if scrolls {
                    egui::scroll_area::ScrollSource::ALL
                } else {
                    egui::scroll_area::ScrollSource::NONE
                })
                .scroll_bar_visibility(if scrolls {
                    egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                } else {
                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden
                })
                .show(ui, |ui| {
                    ui.add(egui::Label::new(galley.clone()).selectable(false));
                });
            (
                area.state.clamped_offset().y,
                area.content_size.y,
                area.inner_rect.height(),
            )
        });
    let (offset, content, height) = shown.inner;
    if scrolls {
        outcome.card_scroll = Some(CardScroll {
            area: shown.response.rect,
            offset,
            room: (content - height).max(0.0),
        });
    }
    if long && !bubble.open && !hidden && more_below(content, offset, height) {
        let rect = shown.response.rect.shrink(1.0);
        let painter = ui.painter();
        for step in 0..6 {
            let top = rect.bottom() - 22.0 + step as f32 * 3.0;
            let band = egui::Rect::from_min_max(
                egui::pos2(rect.left(), top),
                egui::pos2(rect.right(), (top + 3.0).min(rect.bottom() - 6.0)),
            );
            painter.rect_filled(
                band,
                0.0,
                CARD_FILL.gamma_multiply(0.15 + 0.15 * step as f32),
            );
        }
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 6.0), rect.max),
            egui::CornerRadius {
                sw: 7,
                se: 7,
                ..Default::default()
            },
            CARD_FILL,
        );
    }
    if decision.truncated && !hidden {
        ui.add(
            egui::Label::new(
                egui::RichText::new(texts.get("bubble.cut"))
                    .size(11.5)
                    .italics()
                    .color(MUTED),
            )
            .wrap(),
        );
    }
    let mut toggles = Vec::new();
    if decision.masked {
        toggles.push((
            texts.get(if bubble.revealed {
                "bubble.hide"
            } else {
                "bubble.show"
            }),
            true,
        ));
    }
    if long && !hidden {
        toggles.push((
            texts.get(if bubble.open {
                "bubble.less"
            } else {
                "bubble.more"
            }),
            false,
        ));
    }
    if toggles.is_empty() {
        return;
    }
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 18.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            for (label, reveal) in toggles {
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(&label).size(12.0).color(MUTED))
                        .frame(false),
                );
                outcome.controls.push((label, response.rect));
                if response.clicked_by(egui::PointerButton::Primary) {
                    if reveal {
                        outcome.bubble_revealed = Some(!bubble.revealed);
                    } else {
                        outcome.bubble_open = Some(!bubble.open);
                    }
                }
            }
        },
    );
}

#[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
fn speech(
    ui: &mut egui::Ui,
    bubble: &Bubble,
    tail_x: f32,
    texts: &Texts,
    icons: &PanelIcons,
) -> Outcome {
    let mut outcome = Outcome::default();
    let (now, pressed_now) = ui.input(|input| {
        (
            input.time,
            input.pointer.primary_pressed().then_some(input.time),
        )
    });
    outcome.bubble_pressed = pressed_now;
    let ready = armed(bubble.armed_since, now);
    let pressed_in_time = accepts(pressed_now.or(bubble.pressed_at), bubble.armed_since);
    let framed = balloon(ui, tail_x, !bubble.actions, None, |ui| {
        if bubble.actions {
            let seen = texts.get("bubble.seen");
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 22.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let response = pill(ui, &seen, icons.check);
                    outcome.controls.push((seen.clone(), response.rect));
                    if (bubble.decision.is_none() || pressed_in_time)
                        && response.clicked_by(egui::PointerButton::Primary)
                    {
                        outcome.actions.push(close_action(bubble));
                    }
                    if let Some(decision) = &bubble.decision {
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, URGENT);
                            let tool = format!(
                                "· {}",
                                if decision.kind == "question" {
                                    texts.get("bubble.question")
                                } else {
                                    decision.tool.clone()
                                }
                            );
                            let measure = |text: &str, font: egui::FontId| {
                                ui.painter()
                                    .layout_no_wrap(text.to_string(), font, INK)
                                    .size()
                                    .x
                                    + 1.0
                            };
                            let name_width =
                                measure(&decision.name, egui::FontId::proportional(13.0));
                            let tool_width = measure(&tool, egui::FontId::proportional(13.0));
                            let (name_room, tool_room) = header_widths(
                                ui.available_width() - 8.0 - 7.0,
                                name_width,
                                tool_width,
                            );
                            ui.allocate_ui(egui::vec2(name_room, 18.0), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&decision.name)
                                            .size(13.0)
                                            .strong()
                                            .color(INK),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            });
                            ui.allocate_ui(egui::vec2(tool_room, 18.0), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&tool).size(13.0).color(MUTED),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            });
                        });
                    }
                },
            );
        }
        for (index, line) in bubble.lines.iter().enumerate() {
            if index == 0 {
                let text = egui::RichText::new(line).size(15.0).color(INK);
                let width = ui.available_width() - if bubble.actions { 0.0 } else { CROSS };
                ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
                    ui.add(egui::Label::new(text).wrap())
                });
            } else {
                ui.add(egui::Label::new(egui::RichText::new(line).size(13.0).color(MUTED)).wrap());
            }
        }
        if let Some(decision) = &bubble.decision {
            if !decision.lines.is_empty() {
                card(ui, bubble, decision, texts, &mut outcome);
            }
            let gap = 8.0;
            let answer = |label: &String| Action::Answer {
                request_id: decision.request_id.clone(),
                label: label.clone(),
            };
            let decide = |value: &str| Action::Decide {
                request_id: decision.request_id.clone(),
                value: value.into(),
            };
            let answers: Vec<(String, Action, bool, bool)> = if decision.kind == "question" {
                if answer_fits(&decision.choices) {
                    decision
                        .choices
                        .iter()
                        .enumerate()
                        .map(|(index, label)| (label.clone(), answer(label), index == 0, ready))
                        .collect()
                } else {
                    Vec::new()
                }
            } else {
                vec![
                    (texts.get("bubble.deny"), decide("deny"), false, ready),
                    (
                        texts.get("bubble.allow"),
                        decide("allow"),
                        true,
                        allow_enabled(decision.masked, bubble.revealed, ready),
                    ),
                ]
            };
            if !answers.is_empty() {
                ui.add_space(2.0);
                let width = (ui.available_width() - gap * (answers.len() - 1) as f32)
                    / answers.len() as f32;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (label, action, primary, enabled) in answers {
                        let response = big_button(ui, &label, width, primary, enabled);
                        outcome.controls.push((label, response.rect));
                        if enabled
                            && pressed_in_time
                            && response.clicked_by(egui::PointerButton::Primary)
                        {
                            outcome.actions.push(action);
                        }
                    }
                });
            }
        }
        if !bubble.choices.is_empty() {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (index, (label, action)) in bubble.choices.iter().enumerate() {
                    let text = egui::RichText::new(label).size(13.0).color(if index == 0 {
                        INK
                    } else {
                        MUTED
                    });
                    let response = ui.button(text);
                    outcome.controls.push((label.clone(), response.rect));
                    if response.clicked() {
                        outcome.actions.push(action.clone());
                        outcome.actions.push(Action::BubbleClosed {
                            id: Some(bubble.id),
                        });
                    }
                }
            });
        }
    });
    outcome.height = framed.height;
    if !bubble.actions {
        outcome
            .controls
            .push((texts.get("common.close"), framed.cross));
    }
    if framed.closed {
        outcome.actions.push(Action::BubbleClosed {
            id: Some(bubble.id),
        });
    }
    outcome
}

#[derive(Debug, Clone, Copy)]
struct PanelIcons {
    laser: egui::TextureId,
    ball: egui::TextureId,
    corner: egui::TextureId,
    seen: egui::TextureId,
    settings: egui::TextureId,
    quit: egui::TextureId,
    check: egui::TextureId,
    back: egui::TextureId,
    pencil: egui::TextureId,
}

fn panel_icons(ctx: &egui::Context, scale: f32) -> Option<(Vec<egui::TextureHandle>, PanelIcons)> {
    let handles: Vec<egui::TextureHandle> = render_groups(builtin::ICONS, &ICON_IDS, scale)
        .ok()?
        .into_iter()
        .zip(ICON_IDS)
        .map(|(pixmap, id)| {
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            ctx.load_texture(id, image, egui::TextureOptions::LINEAR)
        })
        .collect();
    let id = |index: usize| handles.get(index).map(eframe::egui::TextureHandle::id);
    let icons = PanelIcons {
        laser: id(0)?,
        ball: id(1)?,
        corner: id(2)?,
        seen: id(3)?,
        settings: id(4)?,
        quit: id(5)?,
        check: id(6)?,
        back: id(7)?,
        pencil: id(8)?,
    };
    Some((handles, icons))
}

fn icon_scale(ppp: f32) -> f32 {
    2.0 * ppp * 18.0 / 24.0
}

fn tile_tips(texts: &Texts, yarn_allowed: bool, moved: bool) -> [String; 3] {
    [
        format!(
            "{} · {}",
            texts.get("table.play"),
            texts.get("table.middleClick")
        ),
        texts.get(if yarn_allowed {
            "table.yarn"
        } else {
            "table.bubbleWaits"
        }),
        texts.get(if moved { "table.home" } else { "table.atHome" }),
    ]
}

const CROSS_INSET: f32 = 20.0;
const CROSS_DROP: f32 = 25.5;
const CROSS_ROOM: f32 = 21.0;
const TILE_HEIGHT: f32 = 34.0;
const ROUND: f32 = 28.0;
const FADED: f32 = 0.38;

fn draw_icon(
    painter: &egui::Painter,
    texture: egui::TextureId,
    center: egui::Pos2,
    size: f32,
    tint: egui::Color32,
) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(
        texture,
        egui::Rect::from_center_size(center, egui::vec2(size, size)),
        uv,
        tint,
    );
}

fn seen_pill(ui: &mut egui::Ui, label: &str, icon: egui::TextureId) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(
            ui.painter()
                .layout_no_wrap(label.to_string(), egui::FontId::proportional(12.0), INK)
                .size()
                .x
                + 36.0,
            22.0,
        ),
        egui::Sense::click(),
    );
    let hovered = response.hovered();
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        if hovered { INK } else { MUTED },
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 11.0, if hovered { PILL_HOVER } else { PILL });
    draw_icon(
        painter,
        icon,
        egui::pos2(rect.left() + 14.0, rect.center().y),
        15.0,
        if hovered { INK } else { MUTED },
    );
    painter.galley(
        egui::pos2(rect.left() + 25.0, rect.center().y - galley.size().y / 2.0),
        galley,
        if hovered { INK } else { MUTED },
    );
    response
}

fn small_pill(ui: &mut egui::Ui, label: &str, check: egui::TextureId) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), egui::FontId::proportional(11.5), INK);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 24.0, 18.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        9.0,
        if response.hovered() { PILL_HOVER } else { PILL },
    );
    draw_icon(
        painter,
        check,
        egui::pos2(rect.left() + 10.0, rect.center().y),
        12.0,
        INK,
    );
    painter.galley(
        egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y / 2.0),
        galley,
        INK,
    );
    response
}

fn tile(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    icon: egui::TextureId,
    enabled: bool,
    tip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, TILE_HEIGHT),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let painter = ui.painter();
    let hovered = enabled && response.hovered();
    let fade = |color: egui::Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(FADED)
        }
    };
    painter.rect_filled(
        rect,
        10.0,
        fade(if hovered { PILL_HOVER } else { CARD_FILL }),
    );
    painter.rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(1.0, fade(CARD_EDGE)),
        egui::StrokeKind::Inside,
    );
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.0),
        fade(INK),
    );
    let start = rect.center().x - (18.0 + 6.0 + galley.size().x) / 2.0;
    draw_icon(
        painter,
        icon,
        egui::pos2(start + 9.0, rect.center().y),
        18.0,
        fade(egui::Color32::WHITE),
    );
    painter.galley(
        egui::pos2(start + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        fade(INK),
    );
    response.on_hover_text(tip)
}

fn round_button(ui: &mut egui::Ui, icon: egui::TextureId, warn: bool, tip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ROUND, ROUND), egui::Sense::click());
    let painter = ui.painter();
    let hovered = response.hovered();
    let (fill, tint) = match (hovered, warn) {
        (false, _) => (PAPER, MUTED),
        (true, false) => (PILL, INK),
        (true, true) => (QUIT_FILL, QUIT),
    };
    painter.circle_filled(rect.center(), ROUND / 2.0, fill);
    painter.circle_stroke(
        rect.center(),
        ROUND / 2.0 - 0.5,
        egui::Stroke::new(1.0, CARD_EDGE),
    );
    draw_icon(painter, icon, rect.center(), 17.0, tint);
    response.on_hover_text(tip)
}

const ROW_HOVER: egui::Color32 = egui::Color32::from_rgb(0xf6, 0xf0, 0xea);
const SELECTION: egui::Color32 = egui::Color32::from_rgb(0xdd, 0xcb, 0xbd);
const NAME_ROW: f32 = 22.0;
const STATE_ROW: f32 = 20.0;
const NICKNAME_MAX: usize = 32;

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "split when the stage is reshaped"
)]
fn session_row(
    ui: &mut egui::Ui,
    session: &Value,
    discreet: bool,
    texts: &Texts,
    icons: &PanelIcons,
    renaming: &mut Option<Renaming>,
    outcome: &mut Outcome,
    unseen: &dyn Fn(&Value) -> bool,
) {
    let id = session["id"].as_str().unwrap_or("");
    let name = session["name"].as_str().unwrap_or("session");
    let nickname = session["nickname"].as_str();
    let offered = nickname.unwrap_or_else(|| name.strip_suffix('…').map_or(name, str::trim_end));
    let editing = renaming.as_ref().is_some_and(|open| open.session == id);
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.y;
    let row = egui::Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(width, NAME_ROW + gap + STATE_ROW),
    );
    let hovered = ui.rect_contains_pointer(row);
    outcome.controls.push((format!("row {name}"), row));
    if hovered && !editing && !discreet {
        ui.painter()
            .rect_filled(row.expand2(egui::vec2(4.0, 2.0)), 8.0, ROW_HOVER);
    }
    let color = match session["state"].as_str() {
        Some("permission" | "question" | "failed") => URGENT,
        Some("done") => INFO,
        Some("busy") => CALM,
        _ => MUTED,
    };
    let dot = if session["seen"] == true {
        egui::Color32::from_gray(200)
    } else {
        color
    };
    ui.allocate_ui_with_layout(
        egui::vec2(width, NAME_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let (spot, _) = ui.allocate_exact_size(egui::vec2(11.0, 16.0), egui::Sense::hover());
            ui.painter().circle_filled(spot.center(), 4.5, dot);
            let room = (ui.available_width() - PENCIL - ui.spacing().item_spacing.x).max(10.0);
            if let Some(open) = renaming.as_mut().filter(|open| open.session == id) {
                let field = egui::Id::unique(("nickname", id));
                if open.fresh {
                    let mut edit =
                        egui::text_edit::TextEditState::load(ui.ctx(), field).unwrap_or_default();
                    let length = open.draft.chars().count();
                    edit.cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(length),
                        )));
                    edit.store(ui.ctx(), field);
                    ui.memory_mut(|memory| memory.request_focus(field));
                    open.fresh = false;
                }
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
                ui.painter().rect_filled(rect, NAME_ROW / 2.0, PILL);
                let mut draft = open.draft.clone();
                let edit = egui::TextEdit::singleline(&mut draft)
                    .id(field)
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::proportional(13.5))
                    .text_color(INK)
                    .char_limit(NICKNAME_MAX)
                    .desired_width(room - 18.0);
                let visuals = ui.visuals_mut();
                visuals.text_cursor.stroke.color = INK;
                visuals.selection.bg_fill = SELECTION;
                visuals.selection.stroke.color = INK;
                let response = ui.put(rect.shrink2(egui::vec2(9.0, 2.0)), edit);
                outcome.controls.push((texts.get("table.nickname"), rect));
                open.draft = draft;
                let window = ui.input(|input| input.focused);
                let left = open.held && !window;
                open.held |= window;
                let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
                if escaped || left || response.lost_focus() {
                    let wanted = open
                        .draft
                        .chars()
                        .map(|letter| if letter.is_control() { ' ' } else { letter })
                        .collect::<String>()
                        .trim()
                        .to_string();
                    let before = offered;
                    if !escaped && wanted != before && !(wanted.is_empty() && nickname.is_none()) {
                        outcome.actions.push(Action::Rename {
                            session_id: id.to_string(),
                            name: wanted,
                        });
                    }
                    *renaming = None;
                }
            } else {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(room, NAME_ROW), egui::Sense::hover());
                ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                )
                .add(egui::Label::new(egui::RichText::new(name).size(13.5).color(INK)).truncate());
                let shown = hovered && !discreet && renaming.is_none();
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(PENCIL, PENCIL),
                    if shown {
                        egui::Sense::click()
                    } else {
                        egui::Sense::hover()
                    },
                );
                if shown {
                    let label = format!("{} {name}", texts.get("table.rename"));
                    let over = response.hovered();
                    ui.painter().circle_filled(
                        rect.center(),
                        PENCIL / 2.0,
                        if over { PILL_HOVER } else { PILL },
                    );
                    draw_icon(
                        ui.painter(),
                        icons.pencil,
                        rect.center(),
                        18.0,
                        if over { INK } else { MUTED },
                    );
                    outcome.controls.push((label, rect));
                    if response.on_hover_text(texts.get("table.rename")).clicked() {
                        *renaming = Some(Renaming {
                            session: id.to_string(),
                            draft: offered.to_string(),
                            fresh: true,
                            held: false,
                        });
                        outcome.focus = true;
                    }
                }
            }
        },
    );
    ui.allocate_ui_with_layout(
        egui::vec2(width, STATE_ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(21.0);
            if editing && renaming.is_some() {
                ui.label(
                    egui::RichText::new(texts.get("table.renameHelp"))
                        .size(11.5)
                        .color(MUTED),
                );
            } else {
                let label = format!(
                    "{} · {}",
                    session["label"].as_str().unwrap_or(""),
                    session["sinceText"].as_str().unwrap_or("")
                );
                ui.label(egui::RichText::new(label).size(12.0).color(MUTED));
                if unseen(session)
                    && small_pill(ui, &texts.get("bubble.seen"), icons.check).clicked()
                {
                    outcome.actions.push(Action::Seen {
                        session_id: id.to_string(),
                    });
                }
            }
        },
    );
}

const PENCIL: f32 = 22.0;

fn quiet_keys(ctx: &egui::Context, typing: bool) {
    if !typing {
        ctx.input_mut(|input| {
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Key { .. }));
        });
    }
}

fn bubble_waits(renaming: Option<&Renaming>) -> bool {
    renaming.is_some()
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "split when the stage is reshaped"
)]
fn table(
    ui: &mut egui::Ui,
    state: &Value,
    tail_x: f32,
    moved: bool,
    yarn_allowed: bool,
    texts: &Texts,
    icons: &PanelIcons,
    renaming: &mut Option<Renaming>,
) -> Outcome {
    let mut outcome = Outcome::default();
    let framed = balloon(ui, tail_x, true, None, |ui| {
        let sessions = state["sessions"].as_array().cloned().unwrap_or_default();
        let unseen = |session: &Value| {
            session["seen"] == false
                && matches!(
                    session["state"].as_str(),
                    Some("permission" | "question" | "failed" | "done")
                )
        };
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(texts.get("table.title"))
                        .size(12.5)
                        .color(MUTED),
                );
                if sessions.iter().any(unseen) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(CROSS_ROOM);
                        let label = texts.get("table.allSeen");
                        let response = seen_pill(ui, &label, icons.seen);
                        outcome.controls.push((label, response.rect));
                        if response.clicked() {
                            outcome.actions.push(Action::SeenAll);
                        }
                    });
                }
            },
        );
        if sessions.is_empty() {
            ui.label(
                egui::RichText::new(texts.get("table.empty"))
                    .size(14.0)
                    .color(INK),
            );
        }
        let shown: Vec<&Value> = sessions.iter().take(8).collect();
        if renaming.as_ref().is_some_and(|open| {
            !shown
                .iter()
                .any(|session| session["id"].as_str() == Some(open.session.as_str()))
        }) {
            *renaming = None;
        }
        let discreet = state["discreet"] == true;
        if discreet {
            *renaming = None;
        }
        for session in shown {
            session_row(
                ui,
                session,
                discreet,
                texts,
                icons,
                renaming,
                &mut outcome,
                &unseen,
            );
        }
        if sessions.len() > 8 {
            ui.label(
                egui::RichText::new(
                    texts.fill("table.more", &[("n", &(sessions.len() - 8).to_string())]),
                )
                .size(12.0)
                .color(MUTED),
            );
        }

        if let Some(line) = quota_line(
            texts,
            state["quota"]["fiveHour"]["pct"].as_f64(),
            state["quota"]["sevenDay"]["pct"].as_f64(),
        ) {
            ui.label(egui::RichText::new(line).size(12.0).color(MUTED));
        }
        let (rule, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 9.0), egui::Sense::hover());
        ui.painter().hline(
            rule.x_range(),
            rule.center().y,
            egui::Stroke::new(1.0, CARD_EDGE),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 12.0) / 3.0;
            let [laser_tip, yarn_tip, corner_tip] = tile_tips(texts, yarn_allowed, moved);
            let tiles = [
                (
                    texts.get("table.laser"),
                    icons.laser,
                    true,
                    laser_tip,
                    Action::Play,
                    true,
                ),
                (
                    texts.get("table.ball"),
                    icons.ball,
                    yarn_allowed,
                    yarn_tip,
                    Action::Yarn,
                    true,
                ),
                (
                    texts.get("table.corner"),
                    icons.corner,
                    moved,
                    corner_tip,
                    Action::ResetHome,
                    false,
                ),
            ];
            for (label, icon, enabled, tip, action, closes) in tiles {
                let response = tile(ui, width, &label, icon, enabled, &tip);
                outcome.controls.push((label, response.rect));
                if enabled && response.clicked() {
                    outcome.actions.push(action);
                    outcome.close_menu |= closes;
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if let Some(health) = state["health"].as_str() {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 2.0 * ROUND - 6.0 - 8.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for line in health.split(" · ") {
                        ui.label(egui::RichText::new(line).size(10.5).color(MUTED));
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (settings_label, quit_label) =
                    (texts.get("table.settings"), texts.get("table.quit"));
                let quit = round_button(ui, icons.quit, true, &quit_label);
                let settings = round_button(ui, icons.settings, false, &settings_label);
                outcome.controls.push((settings_label, settings.rect));
                outcome.controls.push((quit_label, quit.rect));
                if settings.clicked() {
                    outcome.settings = true;
                }
                if quit.clicked() {
                    outcome.quit = true;
                }
            });
        });
    });
    outcome.height = framed.height;
    outcome
        .controls
        .push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
        outcome
            .actions
            .retain(|action| !matches!(action, Action::Rename { .. }));
        *renaming = None;
    }
    outcome
}

fn startup_note(
    texts: &Texts,
    wanted: bool,
    now: bool,
    result: Result<String, String>,
) -> Option<String> {
    match result {
        Err(error) => Some(error),
        Ok(_) if wanted != now => Some(texts.get("settings.refused")),
        Ok(_) => None,
    }
}

const CLAUDE_MASCOT: [&str; 5] = [
    "...############...",
    "...##o######o##...",
    ".################.",
    "...############...",
    "....#.#....#.#....",
];
const CLAUDE_ORANGE: egui::Color32 = egui::Color32::from_rgb(0xd9, 0x77, 0x57);

fn mascot_pixmap(height: u32) -> Option<Pixmap> {
    use pacha_puppet::tiny_skia::{FillRule, Paint, PathBuilder, Rect, Transform};
    let cell_h = height as f32 / CLAUDE_MASCOT.len() as f32;
    let cell_w = cell_h / 2.0;
    let mut pixmap = Pixmap::new(
        (cell_w * CLAUDE_MASCOT[0].len() as f32).ceil() as u32,
        height,
    )?;
    for (marks, color) in [("#o", CLAUDE_ORANGE), ("o", INK)] {
        let mut builder = PathBuilder::new();
        for (row, line) in CLAUDE_MASCOT.iter().enumerate() {
            for (column, mark) in line.chars().enumerate() {
                if marks.contains(mark) {
                    builder.push_rect(Rect::from_xywh(
                        column as f32 * cell_w,
                        row as f32 * cell_h,
                        cell_w,
                        cell_h,
                    )?);
                }
            }
        }
        let mut paint = Paint::default();
        paint.set_color_rgba8(color.r(), color.g(), color.b(), 255);
        paint.anti_alias = true;
        pixmap.fill_path(
            &builder.finish()?,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    Some(pixmap)
}

fn flag_button(ui: &mut egui::Ui, texture: egui::TextureId, chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(
        texture,
        egui::Rect::from_center_size(center, egui::vec2(2.0 * radius, 2.0 * radius)),
        uv,
        egui::Color32::WHITE,
    );
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

fn swatch(ui: &mut egui::Ui, main: [u8; 3], light: [u8; 3], chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    let color = |rgb: [u8; 3]| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let (center, radius) = (rect.center(), 10.0);
    let painter = ui.painter();
    painter.circle_filled(center, radius, color(light));
    let half: Vec<egui::Pos2> = (0..=20)
        .map(|step| {
            let angle = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * step as f32 / 20.0;
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        half,
        color(main),
        egui::Stroke::NONE,
    ));
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, INK));
    if chosen {
        painter.circle_stroke(center, radius + 3.0, egui::Stroke::new(2.0, INK));
    }
    response
}

fn quota_line(texts: &Texts, five_hour: Option<f64>, seven_day: Option<f64>) -> Option<String> {
    let part = |label: &str, pct: f64| {
        texts.fill(
            "table.quotaPart",
            &[("label", &texts.get(label)), ("pct", &format!("{pct:.0}"))],
        )
    };
    let parts: Vec<String> = [
        five_hour.map(|pct| part("quota.5h", pct)),
        seven_day.map(|pct| part("quota.7d", pct)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| texts.fill("table.quota", &[("parts", &parts.join(" · "))]))
}

const GROUP: egui::Color32 = egui::Color32::from_rgb(0xf6, 0xef, 0xe9);
const RULE: egui::Color32 = egui::Color32::from_rgb(0xeb, 0xe1, 0xd9);
const SWITCH_OFF: egui::Color32 = egui::Color32::from_rgb(0xdd, 0xd1, 0xc9);
const EDGE: egui::Color32 = egui::Color32::from_rgb(0xd8, 0xcd, 0xc6);

#[derive(Clone, Copy)]
enum Icon {
    Power,
    Eye,
    Sound,
    Clock,
}

fn close_step(index: usize, delta: i32) -> usize {
    (index as i64 + i64::from(delta)).clamp(0, CLOSE_CHOICES.len() as i64 - 1) as usize
}

fn arc(center: egui::Pos2, radius: f32, from: f32, to: f32) -> Vec<egui::Pos2> {
    (0..=16)
        .map(|step| from + (to - from) * step as f32 / 16.0)
        .map(|angle| center + egui::vec2(angle.cos(), angle.sin()) * radius)
        .collect()
}

fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, background: egui::Color32) {
    let stroke = egui::Stroke::new(1.5, MUTED);
    let center = rect.center();
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y);
    match icon {
        Icon::Power => {
            painter.add(egui::Shape::line(
                arc(
                    center + egui::vec2(0.0, 0.8),
                    5.6,
                    -1.0,
                    std::f32::consts::PI + 1.0,
                ),
                stroke,
            ));
            painter.line_segment([at(8.0, 1.6), at(8.0, 7.4)], stroke);
        }
        Icon::Eye => {
            let upper: Vec<egui::Pos2> = (0..=16)
                .map(|step| step as f32 / 16.0)
                .map(|t| at(1.5 + 13.0 * t, 8.0 - 6.0 * (std::f32::consts::PI * t).sin()))
                .collect();
            let lower: Vec<egui::Pos2> = (0..=16)
                .map(|step| step as f32 / 16.0)
                .map(|t| at(1.5 + 13.0 * t, 8.0 + 6.0 * (std::f32::consts::PI * t).sin()))
                .collect();
            painter.add(egui::Shape::line(upper, stroke));
            painter.add(egui::Shape::line(lower, stroke));
            painter.circle_filled(center, 2.1, MUTED);
            painter.line_segment(
                [at(2.5, 13.5), at(13.5, 2.5)],
                egui::Stroke::new(3.2, background),
            );
            painter.line_segment([at(2.5, 13.5), at(13.5, 2.5)], stroke);
        }
        Icon::Sound => {
            painter.add(egui::Shape::closed_line(
                vec![
                    at(2.0, 6.0),
                    at(4.5, 6.0),
                    at(8.0, 3.0),
                    at(8.0, 13.0),
                    at(4.5, 10.0),
                    at(2.0, 10.0),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                arc(at(9.0, 8.0), 2.8, -0.9, 0.9),
                egui::Stroke::new(1.4, MUTED),
            ));
            painter.add(egui::Shape::line(
                arc(at(9.0, 8.0), 5.2, -0.9, 0.9),
                egui::Stroke::new(1.4, MUTED),
            ));
        }
        Icon::Clock => {
            painter.circle_stroke(at(8.0, 8.5), 5.8, stroke);
            painter.add(egui::Shape::line(
                vec![at(8.0, 5.2), at(8.0, 8.5), at(10.4, 10.0)],
                stroke,
            ));
            painter.line_segment([at(6.4, 1.4), at(9.6, 1.4)], stroke);
        }
    }
}

fn switch(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 20.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, if on { CALM } else { SWITCH_OFF });
    let knob = egui::pos2(
        if on {
            rect.right() - 10.0
        } else {
            rect.left() + 10.0
        },
        rect.center().y,
    );
    painter.circle_filled(
        knob + egui::vec2(0.0, 0.7),
        8.0,
        egui::Color32::from_black_alpha(45),
    );
    painter.circle_filled(knob, 8.0, PAPER);
    response
}

fn stepper(
    ui: &mut egui::Ui,
    label: &str,
    at_start: bool,
    at_end: bool,
) -> (egui::Response, egui::Response) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 24.0), egui::Sense::hover());
    let shorter =
        egui::Rect::from_min_size(rect.min + egui::vec2(1.0, 1.0), egui::vec2(24.0, 22.0));
    let longer = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 25.0, rect.top() + 1.0),
        egui::vec2(24.0, 22.0),
    );
    let previous = ui.interact(shorter, ui.scope_id().with("shorter"), egui::Sense::click());
    let next = ui.interact(longer, ui.scope_id().with("longer"), egui::Sense::click());
    let painter = ui.painter();
    painter.rect(
        rect,
        12.0,
        PAPER,
        egui::Stroke::new(1.0, EDGE),
        egui::StrokeKind::Inside,
    );
    for (response, area, end, left) in [
        (&previous, shorter, at_start, true),
        (&next, longer, at_end, false),
    ] {
        if response.hovered() && !end {
            painter.rect_filled(area, 11.0, PILL);
        }
        let color = if end { INK.gamma_multiply(0.3) } else { INK };
        let c = area.center();
        let (tip, back) = if left { (-2.0, 1.5) } else { (2.0, -1.5) };
        painter.add(egui::Shape::line(
            vec![
                c + egui::vec2(back, -3.0),
                c + egui::vec2(tip, 0.0),
                c + egui::vec2(back, 3.0),
            ],
            egui::Stroke::new(1.6, color),
        ));
    }
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        INK,
    );
    (previous, next)
}

fn setting_row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    note: Option<&str>,
    right_width: f32,
    right: impl FnOnce(&mut egui::Ui),
) {
    let width = ui.available_width();
    let text_width = (width - 16.0 - 9.0 - 9.0 - right_width).max(40.0);
    let title = ui.painter().layout(
        label.to_string(),
        egui::FontId::proportional(12.5),
        INK,
        text_width,
    );
    let note = note.map(|note| {
        ui.painter().layout(
            note.to_string(),
            egui::FontId::proportional(10.5),
            MUTED,
            text_width,
        )
    });
    let text_height = title.size().y + note.as_ref().map_or(0.0, |note| note.size().y + 1.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, (text_height + 14.0).max(36.0)),
        egui::Sense::hover(),
    );
    let top = rect.center().y - text_height / 2.0;
    let title_height = title.size().y;
    paint_icon(
        ui.painter(),
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), top + title_height / 2.0 - 8.0),
            egui::vec2(16.0, 16.0),
        ),
        icon,
        GROUP,
    );
    ui.painter()
        .galley(egui::pos2(rect.left() + 25.0, top), title, INK);
    if let Some(note) = note {
        ui.painter().galley(
            egui::pos2(rect.left() + 25.0, top + title_height + 1.0),
            note,
            MUTED,
        );
    }
    let area =
        egui::Rect::from_min_max(egui::pos2(rect.right() - right_width, rect.top()), rect.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(area)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut child);
}

fn rule(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, RULE);
}

#[expect(clippy::too_many_lines, reason = "split when the stage is reshaped")]
fn settings(
    ui: &mut egui::Ui,
    view: &PageView,
    tail_x: f32,
    texts: &Texts,
    icons: &PanelIcons,
) -> Outcome {
    let mut outcome = Outcome::default();
    let text = |label: &str| egui::RichText::new(label).size(12.5).color(INK);
    let framed = balloon(ui, tail_x, true, Some(icons.back), |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add_space(22.0);
                ui.label(
                    egui::RichText::new(texts.get("settings.title"))
                        .size(14.5)
                        .strong()
                        .color(INK),
                );
            },
        );
        ui.add_space(2.0);
        egui::Frame::new()
            .fill(GROUP)
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(10, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                let label = texts.get("settings.startup");
                setting_row(
                    ui,
                    Icon::Power,
                    &label,
                    view.startup_note.as_deref(),
                    40.0,
                    |ui| {
                        let response = switch(ui, view.startup_on);
                        outcome.controls.push((label.clone(), response.rect));
                        if response.clicked_by(egui::PointerButton::Primary) {
                            outcome.startup = Some(!view.startup_on);
                        }
                    },
                );
                rule(ui);
                let label = texts.get("settings.discreet");
                setting_row(
                    ui,
                    Icon::Eye,
                    &label,
                    Some(&texts.get("settings.discreetNote")),
                    40.0,
                    |ui| {
                        let response = switch(ui, view.prefs.discreet);
                        outcome.controls.push((label.clone(), response.rect));
                        if response.clicked_by(egui::PointerButton::Primary) {
                            outcome.actions.push(Action::Discreet {
                                value: !view.prefs.discreet,
                            });
                        }
                    },
                );
                rule(ui);
                let label = texts.get("settings.sound");
                let volume_label = texts.get("settings.volume");
                let volume_width = ui
                    .painter()
                    .layout_no_wrap(
                        volume_label.clone(),
                        egui::FontId::proportional(11.0),
                        MUTED,
                    )
                    .size()
                    .x;
                setting_row(
                    ui,
                    Icon::Sound,
                    &label,
                    None,
                    34.0 + 64.0 + volume_width + 20.0,
                    |ui| {
                        let response = switch(ui, view.prefs.sound);
                        outcome.controls.push((label.clone(), response.rect));
                        if response.clicked_by(egui::PointerButton::Primary) {
                            outcome.actions.push(Action::Sound {
                                value: !view.prefs.sound,
                            });
                        }
                        ui.add_space(4.0);
                        let mut volume = view.volume;
                        ui.spacing_mut().slider_width = 64.0;
                        let response =
                            ui.add(egui::Slider::new(&mut volume, 0..=100).show_value(false));
                        outcome.controls.push((volume_label.clone(), response.rect));
                        if response.changed() {
                            outcome.volume_draft = Some(volume);
                        }
                        if response.drag_stopped() || response.clicked() {
                            outcome.try_volume = Some(volume);
                            outcome.actions.push(Action::Volume {
                                value: f64::from(volume),
                            });
                        }
                        ui.label(egui::RichText::new(&volume_label).size(11.0).color(MUTED));
                    },
                );
                rule(ui);
                let label = texts.get("settings.close");
                let index = close_index(view.prefs.close_ms);
                setting_row(
                    ui,
                    Icon::Clock,
                    &label,
                    Some(&texts.get("settings.closeNote")),
                    100.0,
                    |ui| {
                        let last = CLOSE_CHOICES.len() - 1;
                        let (shorter, longer) = stepper(
                            ui,
                            &close_label(texts, CLOSE_CHOICES[index]),
                            index == 0,
                            index == last,
                        );
                        outcome
                            .controls
                            .push((texts.get("settings.shorter"), shorter.rect));
                        outcome
                            .controls
                            .push((texts.get("settings.longer"), longer.rect));
                        for (response, delta) in [(shorter, -1), (longer, 1)] {
                            let step = close_step(index, delta);
                            if step != index && response.clicked_by(egui::PointerButton::Primary) {
                                outcome.actions.push(Action::CloseMs {
                                    value: CLOSE_CHOICES[step].map(f64::from),
                                });
                            }
                        }
                    },
                );
            });
        ui.add_space(2.0);
        match (view.prefs.hooked, view.prefs.outdated) {
            (Some(true), true) => {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(texts.get("settings.outdated"))
                            .size(12.0)
                            .color(QUIT),
                    );
                    let label = texts.get("settings.update");
                    let response = ui.button(text(&label));
                    outcome.controls.push((label, response.rect));
                    if response.clicked() {
                        outcome.actions.push(Action::Hookup);
                    }
                });
            }
            (Some(false), _) => {
                let label = texts.get("settings.hookup");
                let response = ui.button(text(&label));
                outcome.controls.push((label, response.rect));
                if response.clicked() {
                    outcome.actions.push(Action::Hookup);
                }
            }
            (Some(true), false) => {
                let pill = egui::Frame::new()
                    .fill(WIRED_FILL)
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                4.0,
                                WIRED_FILL.lerp_to_gamma(CALM, 0.45),
                            );
                            ui.painter().circle_filled(dot.center(), 2.6, CALM);
                            ui.label(
                                egui::RichText::new(texts.get("settings.hooked"))
                                    .size(12.0)
                                    .color(WIRED),
                            );
                            if let Some((texture, size)) = view.mascot {
                                ui.image((texture, size));
                            }
                        });
                    });
                outcome
                    .controls
                    .push((texts.get("settings.hooked"), pill.response.rect));
            }
            (None, _) => {}
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(text(&texts.get("settings.coat")));
            for (id, label, main, light) in &view.coats {
                let response =
                    swatch(ui, *main, *light, *id == view.prefs.coat).on_hover_text(label.as_str());
                outcome.controls.push((label.clone(), response.rect));
                if response.clicked() && *id != view.prefs.coat {
                    outcome.actions.push(Action::Coat { value: id.clone() });
                }
            }
        });
        ui.label(text(&texts.get("settings.pattern")));
        ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = PILL;
            ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, INK);
            ui.horizontal_wrapped(|ui| {
                for (id, _, _) in builtin::PATTERNS {
                    let label = texts.get(&format!("pattern.{id}"));
                    let response = ui.selectable_label(id == view.prefs.pattern, text(&label));
                    outcome.controls.push((label, response.rect));
                    if response.clicked() && id != view.prefs.pattern {
                        outcome.actions.push(Action::Pattern {
                            value: id.to_string(),
                        });
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(text(&texts.get("settings.language")));
            for (code, name, texture) in &view.flags {
                let response = flag_button(ui, *texture, *code == view.prefs.language_shown)
                    .on_hover_text(name.as_str());
                outcome.controls.push((name.clone(), response.rect));
                if response.clicked() && *code != view.prefs.language {
                    outcome.actions.push(Action::Language {
                        value: (*code).to_string(),
                    });
                }
            }
        });
        ui.add_space(2.0);
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            row,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let label = egui::RichText::new(format!("Pacha {}", view.version))
                    .size(10.5)
                    .italics()
                    .color(MUTED);
                let response = ui.label(label);
                outcome
                    .controls
                    .push((format!("version {}", view.version), response.rect));
            },
        );
    });
    outcome.height = framed.height;
    outcome
        .controls
        .push((texts.get("settings.back"), framed.back));
    if framed.went_back {
        outcome.back = true;
    }
    outcome
        .controls
        .push((texts.get("common.close"), framed.cross));
    if framed.closed {
        outcome.close_menu = true;
    }
    outcome
}

#[cfg(test)]
mod live;

#[cfg(test)]
mod obeys;

#[cfg(test)]
mod tests {
    use super::{
        BELOW, Bubble, CARD_CLOSED, CARD_OPEN, CLAUDE_MASCOT, CLING_PAD, CLING_SIDE, CLING_UP,
        CLOSE_CHOICES, CardLine, CardScroll, Insets, MIDDLE, Motion, PANEL_WIDTH, PageView, Prefs,
        RIGHT, Renaming, TAIL, TILT_DOWN, TILT_UP, TOP, Tone, Yarn, accepts, allow_enabled,
        answer_fits, armed, badge_square, board_holds, bubble_waits, card_scrolls, card_view,
        choices, cling_support, close_action, close_index, close_label, close_step, decision,
        ends_the_yarn_game, fall, grip_after, header_widths, icon_scale, keep_renaming, leaning,
        mascot_pixmap, more_below, offer_refused, panel_icons, quiet_keys, quota_line, read_bubble,
        settings, speech, stalled, startup_note, table, tail_base, tail_points, tile_tips,
        tilt_toward, view_trace, wall_placement, work_screen, yarn_look,
    };
    use crate::floor::{Area, terrain};
    use crate::yarn::BALL_RADIUS;
    use eframe::egui;
    use pacha_core::brain::Action;
    use pacha_puppet::texts::Texts;
    use serde_json::Value;

    #[test]
    fn the_view_trace_is_one_line_cut_at_160_characters() {
        assert_eq!(view_trace("update", &json!({"sessions": []})), None);
        assert_eq!(
            view_trace("startPlay", &Value::Null).as_deref(),
            Some("view: startPlay null")
        );
        assert_eq!(
            view_trace("hideBubble", &json!(7)).as_deref(),
            Some("view: hideBubble 7")
        );
        let line = view_trace(
            "showBubble",
            &json!({"type": "bubble", "id": 3, "lines": ["é".repeat(200)]}),
        )
        .unwrap();
        assert!(line.starts_with(r#"view: showBubble {"type":"bubble","id":3,"lines":["éé"#));
        assert_eq!(line.chars().count(), "view: showBubble ".len() + 160);
    }

    fn decision_bubble(lines: usize, open: bool) -> Bubble {
        let card: Vec<serde_json::Value> = (0..lines).map(|index| json!({"text": format!("line {index} of a rather long command that wraps"), "tone": "plain"})).collect();
        let data = json!({"decision": {"requestId": "r1", "kind": "command", "tool": "Bash", "name": "shop", "lines": card, "choices": null, "masked": false}});
        Bubble {
            id: 1,
            session: Some("aaaaaaaa-0000-4000-8000-000000000001".into()),
            lines: vec!["Je peux lancer ça ?".into()],
            actions: true,
            choices: Vec::new(),
            decision: decision(&data),
            armed_since: Some(-1.0),
            pressed_at: None,
            open,
            revealed: false,
        }
    }

    fn drawn(bubble: &Bubble) -> (Vec<String>, f32) {
        let texts = Texts::new("fr");
        let ctx = egui::Context::default();
        let mut labels = Vec::new();
        let mut height = 0.0;
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let outcome = speech(ui, bubble, 150.0, &texts, &icons);
            labels = outcome
                .controls
                .iter()
                .map(|(label, _)| label.clone())
                .collect();
            height = outcome.height;
        });
        output.textures_delta.clear();
        (labels, height)
    }

    fn page(prefs: &serde_json::Value) -> PageView {
        let coats = Coats::parse(builtin::COATS).unwrap();
        PageView {
            coats: Vec::new(),
            prefs: Prefs::from(prefs, &coats),
            volume: 50,
            startup_on: false,
            startup_note: None,
            version: "0.7.0",
            flags: Vec::new(),
            mascot: None,
        }
    }

    fn page_controls(view: &PageView) -> Vec<String> {
        page_rects(view)
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    }

    fn page_rects(view: &PageView) -> Vec<(String, egui::Rect)> {
        let texts = Texts::new("fr");
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut rects = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            rects = settings(ui, view, 150.0, &texts, &icons).controls;
        });
        output.textures_delta.clear();
        rects
    }

    #[test]
    fn the_close_step_stays_within_the_choices() {
        assert_eq!(close_step(0, -1), 0);
        assert_eq!(close_step(0, 1), 1);
        assert_eq!(close_step(3, -1), 2);
        assert_eq!(
            close_step(CLOSE_CHOICES.len() - 1, 1),
            CLOSE_CHOICES.len() - 1
        );
    }

    #[test]
    fn the_discreet_preference_is_read() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        assert!(Prefs::from(&json!({"discreet": true}), &coats).discreet);
        assert!(!Prefs::from(&json!({}), &coats).discreet);
        assert!(Prefs::from(&json!({"outdated": true}), &coats).outdated);
    }

    fn board(
        language: &str,
        yarn_allowed: bool,
        moved: bool,
        sessions: &serde_json::Value,
        click: Option<&str>,
    ) -> (Vec<(String, egui::Rect)>, Vec<Action>) {
        let texts = Texts::new(language);
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let state = serde_json::json!({"sessions": sessions});
        let mut controls = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            controls = table(
                ui,
                &state,
                150.0,
                moved,
                yarn_allowed,
                &texts,
                &icons,
                &mut None,
            )
            .controls;
        });
        output.textures_delta.clear();
        let mut actions = Vec::new();
        if let Some(label) = click {
            let center = controls
                .iter()
                .find(|(known, _)| known == label)
                .unwrap_or_else(|| panic!("{label} in {controls:?}"))
                .1
                .center();
            for pressed in [true, false] {
                let events = vec![
                    egui::Event::PointerMoved(center),
                    egui::Event::PointerButton {
                        pos: center,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                ];
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        actions.extend(
                            table(
                                ui,
                                &state,
                                150.0,
                                moved,
                                yarn_allowed,
                                &texts,
                                &icons,
                                &mut None,
                            )
                            .actions,
                        );
                    },
                );
                output.textures_delta.clear();
            }
        }
        (controls, actions)
    }

    fn waiting() -> serde_json::Value {
        serde_json::json!([{"id": "s1", "name": "Billing API", "state": "permission", "seen": false, "label": "Permission", "sinceText": "12 s"}])
    }

    fn board_shapes(
        state: &serde_json::Value,
        yarn_allowed: bool,
        moved: bool,
    ) -> (Vec<(String, egui::Rect)>, f32, Vec<egui::epaint::TextShape>) {
        let texts = Texts::new("fr");
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut controls = Vec::new();
        let mut height = 0.0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let outcome = table(
                ui,
                state,
                150.0,
                moved,
                yarn_allowed,
                &texts,
                &icons,
                &mut None,
            );
            controls = outcome.controls;
            height = outcome.height;
        });
        output.textures_delta.clear();
        let texts = output
            .shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        (controls, height, texts)
    }

    fn text_color(shapes: &[egui::epaint::TextShape], text: &str) -> egui::Color32 {
        let shape = shapes
            .iter()
            .find(|shape| shape.galley.text() == text)
            .unwrap_or_else(|| panic!("{text} drawn"));
        shape.galley.job.sections[0].format.color
    }

    #[test]
    fn a_faded_tile_fades_its_label_too() {
        let (_, _, shapes) = board_shapes(&json!({"sessions": []}), false, false);
        for label in ["Pelote", "Son coin"] {
            assert!(
                text_color(&shapes, label).a() < 128,
                "{label}: {:?}",
                text_color(&shapes, label)
            );
        }
        assert_eq!(text_color(&shapes, "Laser").a(), 255);
    }

    #[test]
    fn the_health_line_never_runs_under_the_round_buttons() {
        let state = json!({"sessions": [], "health": "des événements ont été perdus pendant l'arrêt · aucune erreur"});
        let (controls, _, shapes) = board_shapes(&state, true, true);
        let settings = controls
            .iter()
            .find(|(label, _)| label == "Réglages")
            .expect("settings")
            .1;
        for shape in shapes.iter().filter(|shape| {
            shape.galley.text().contains("perdus") || shape.galley.text().contains("arrêt")
        }) {
            assert!(
                shape.visual_bounding_rect().right() <= settings.left() - 4.0,
                "{:?} runs under {settings:?}",
                shape.visual_bounding_rect()
            );
        }
    }

    #[test]
    fn seeing_a_session_does_not_change_the_board_height() {
        let seen = json!({"sessions": [{"id": "s1", "name": "Billing API", "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"}]});
        let unseen = json!({"sessions": [{"id": "s1", "name": "Billing API", "state": "done", "seen": false, "label": "Fini", "sinceText": "12 s"}]});
        let (_, quiet, _) = board_shapes(&seen, true, true);
        let (_, waiting, _) = board_shapes(&unseen, true, true);
        assert!(
            (quiet - waiting).abs() < 0.5,
            "{quiet} without « Tout vu », {waiting} with it"
        );
    }

    struct Frame {
        controls: Vec<(String, egui::Rect)>,
        actions: Vec<Action>,
        focus: bool,
        height: f32,
    }

    fn two() -> serde_json::Value {
        json!({"sessions": [
            {"id": "s1", "name": "shop", "nickname": null, "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"},
            {"id": "s2", "name": "pacha", "nickname": null, "state": "busy", "seen": true, "label": "Travaille", "sinceText": "3 min"},
        ]})
    }

    thread_local! {
        #[expect(clippy::type_complexity, reason = "test cache")]
        static BOARDS: std::cell::RefCell<Vec<(String, egui::Context, Vec<egui::TextureHandle>, super::PanelIcons)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn drive(
        language: &str,
        state: &serde_json::Value,
        renaming: &mut Option<Renaming>,
        frames: Vec<Vec<egui::Event>>,
    ) -> Vec<Frame> {
        let texts = Texts::new(language);
        let (ctx, icons) = BOARDS.with(|boards| {
            let mut boards = boards.borrow_mut();
            if !boards.iter().any(|(known, ..)| known == language) {
                let ctx = egui::Context::default();
                let (handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
                boards.push((language.to_string(), ctx, handles, icons));
            }
            let (_, ctx, _, icons) = boards
                .iter()
                .find(|(known, ..)| known == language)
                .expect("board");
            (ctx.clone(), *icons)
        });
        let mut runs = Vec::new();
        for events in std::iter::once(Vec::new()).chain(frames) {
            let mut frame = None;
            let focused = !events.contains(&egui::Event::WindowFocused(false));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    focused,
                    ..Default::default()
                },
                |ui| {
                    quiet_keys(ui.ctx(), renaming.is_some());
                    let outcome = table(ui, state, 150.0, true, true, &texts, &icons, renaming);
                    frame = Some(Frame {
                        controls: outcome.controls,
                        actions: outcome.actions,
                        focus: outcome.focus,
                        height: outcome.height,
                    });
                },
            );
            output.textures_delta.clear();
            runs.push(frame.expect("a frame"));
        }
        runs
    }

    fn at(frame: &Frame, label: &str) -> egui::Pos2 {
        frame
            .controls
            .iter()
            .find(|(known, _)| known == label)
            .unwrap_or_else(|| panic!("{label} in {:?}", frame.controls))
            .1
            .center()
    }

    fn has(frame: &Frame, start: &str) -> bool {
        frame
            .controls
            .iter()
            .any(|(label, _)| label.starts_with(start))
    }

    fn press(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    fn key(key: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }]
    }

    fn open_field(
        language: &str,
        state: &serde_json::Value,
        renaming: &mut Option<Renaming>,
    ) -> Vec<Frame> {
        let first = drive(language, state, renaming, Vec::new());
        let row = at(&first[0], "row shop");
        let hovered = drive(
            language,
            state,
            renaming,
            vec![vec![egui::Event::PointerMoved(row)]],
        );
        let pencil = at(
            &hovered[1],
            &format!("{} shop", Texts::new(language).get("table.rename")),
        );
        drive(
            language,
            state,
            renaming,
            vec![
                vec![egui::Event::PointerMoved(row)],
                press(pencil, true),
                press(pencil, false),
                Vec::new(),
            ],
        )
    }

    fn renames(frames: &[Frame]) -> Vec<Action> {
        frames
            .iter()
            .flat_map(|frame| {
                frame
                    .actions
                    .iter()
                    .filter(|action| matches!(action, Action::Rename { .. }))
                    .cloned()
            })
            .collect()
    }

    fn renamed(name: &str) -> Vec<Action> {
        vec![Action::Rename {
            session_id: "s1".into(),
            name: name.into(),
        }]
    }

    #[test]
    fn the_pencil_only_shows_while_the_row_is_hovered() {
        let mut renaming = None;
        let first = drive("fr", &two(), &mut renaming, Vec::new());
        assert!(!has(&first[0], "Renommer"), "{:?}", first[0].controls);
        let row = at(&first[0], "row shop");
        let hovered = drive(
            "fr",
            &two(),
            &mut renaming,
            vec![vec![egui::Event::PointerMoved(row)]],
        );
        let pencil = hovered[1]
            .controls
            .iter()
            .find(|(label, _)| label == "Renommer shop")
            .expect("pencil")
            .1;
        assert!(!has(&hovered[1], "Renommer pacha"));
        assert!(
            pencil.center().x > row.x && pencil.right() <= PANEL_WIDTH,
            "{pencil:?}"
        );
    }

    #[test]
    fn the_pencil_opens_the_field_and_asks_for_the_keyboard() {
        let mut renaming = None;
        let frames = open_field("fr", &two(), &mut renaming);
        assert_eq!(
            renaming
                .as_ref()
                .map(|open| (open.session.as_str(), open.draft.as_str())),
            Some(("s1", "shop"))
        );
        assert_eq!(frames.iter().filter(|frame| frame.focus).count(), 1);
        assert!(
            has(frames.last().unwrap(), "Surnom"),
            "{:?}",
            frames.last().unwrap().controls
        );
    }

    #[test]
    fn enter_sends_the_nickname_and_escape_sends_nothing() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let typed = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        assert_eq!(renames(&typed), renamed("Boutique"));
        assert!(renaming.is_none());
        open_field("fr", &state, &mut renaming);
        let cancelled = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                key(egui::Key::Escape),
                Vec::new(),
            ],
        );
        assert!(renames(&cancelled).is_empty(), "{:?}", renames(&cancelled));
        assert!(renaming.is_none());
    }

    #[test]
    fn a_click_elsewhere_in_the_board_keeps_what_was_typed() {
        let state = two();
        let mut renaming = None;
        let opened = open_field("fr", &state, &mut renaming);
        let elsewhere = at(opened.last().unwrap(), "row pacha");
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                press(elsewhere, true),
                press(elsewhere, false),
                Vec::new(),
            ],
        );
        assert_eq!(renames(&frames), renamed("Boutique"));
        assert!(renaming.is_none());
    }

    #[test]
    fn validating_the_name_unchanged_sends_nothing() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![key(egui::Key::Enter), Vec::new()],
        );
        assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
        assert!(renaming.is_none());
    }

    #[test]
    fn the_field_is_cut_at_thirty_two_characters() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("é".repeat(40))],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        assert_eq!(renames(&frames), renamed(&"é".repeat(32)));
    }

    #[test]
    fn the_board_keeps_its_height_and_width_while_renaming() {
        for language in ["fr", "en", "ja"] {
            let state = two();
            let mut renaming = None;
            let before = drive(language, &state, &mut renaming, Vec::new());
            let during = open_field(language, &state, &mut renaming);
            let last = during.last().unwrap();
            assert!(
                (before[0].height - last.height).abs() < 0.5,
                "{language}: {} then {}",
                before[0].height,
                last.height
            );
            for (label, rect) in &last.controls {
                assert!(
                    rect.right() <= PANEL_WIDTH,
                    "{language}: {label} ends at {}",
                    rect.right()
                );
            }
        }
    }

    #[test]
    fn in_discreet_mode_there_is_no_pencil() {
        let mut state = two();
        state["discreet"] = json!(true);
        let mut renaming = None;
        let first = drive("fr", &state, &mut renaming, Vec::new());
        let row = at(&first[0], "row shop");
        let hovered = drive(
            "fr",
            &state,
            &mut renaming,
            vec![vec![egui::Event::PointerMoved(row)]],
        );
        assert!(!has(&hovered[1], "Renommer"), "{:?}", hovered[1].controls);
    }

    #[test]
    fn the_field_follows_its_session_not_its_row() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let swapped =
            json!({"sessions": [state["sessions"][1].clone(), state["sessions"][0].clone()]});
        let frames = drive("fr", &swapped, &mut renaming, vec![Vec::new()]);
        let field = at(frames.last().unwrap(), "Surnom");
        let other = at(frames.last().unwrap(), "row pacha");
        assert!(
            field.y > other.y,
            "the field stays on the row of s1, now second: {field:?} {other:?}"
        );
        let gone = json!({"sessions": [state["sessions"][1].clone()]});
        let frames = drive("fr", &gone, &mut renaming, vec![Vec::new()]);
        assert!(renaming.is_none());
        assert_eq!(renames(&frames), [] as [Action; 0]);
    }

    #[test]
    fn leaving_for_another_window_keeps_what_was_typed() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                vec![egui::Event::WindowFocused(false)],
                Vec::new(),
            ],
        );
        assert_eq!(renames(&frames), renamed("Boutique"));
        assert!(renaming.is_none());
    }

    #[test]
    fn the_field_waits_for_the_keyboard_before_leaving_counts() {
        let state = two();
        let mut renaming = Some(Renaming {
            session: "s1".into(),
            draft: "shop".into(),
            fresh: true,
            held: false,
        });
        let texts = Texts::new("fr");
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut actions = Vec::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    focused: false,
                    ..Default::default()
                },
                |ui| {
                    actions.extend(
                        table(ui, &state, 150.0, true, true, &texts, &icons, &mut renaming).actions,
                    );
                },
            );
            output.textures_delta.clear();
        }
        assert!(actions.is_empty(), "{actions:?}");
        assert!(renaming.as_ref().is_some_and(|open| !open.held));
    }

    #[test]
    fn the_keyboard_stays_harmless_after_enter() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                key(egui::Key::Enter),
            ],
        );
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("ls -la".into())],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        assert!(
            frames.iter().all(|frame| frame.actions.is_empty()),
            "{:?}",
            frames
                .iter()
                .map(|frame| &frame.actions)
                .collect::<Vec<_>>()
        );
        assert!(renaming.is_none());
    }

    #[test]
    fn the_cross_cancels_what_was_typed() {
        let state = two();
        let mut renaming = None;
        let opened = open_field("fr", &state, &mut renaming);
        let cross = at(opened.last().unwrap(), "Fermer");
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                press(cross, true),
                press(cross, false),
                Vec::new(),
            ],
        );
        assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
    }

    #[test]
    fn tab_and_enter_after_renaming_click_nothing() {
        let mut state = two();
        state["sessions"][1]["state"] = json!("permission");
        state["sessions"][1]["seen"] = json!(false);
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        let mut keys = Vec::new();
        for _ in 0..12 {
            keys.extend([
                key(egui::Key::Tab),
                key(egui::Key::Enter),
                key(egui::Key::Space),
            ]);
        }
        let frames = drive("fr", &state, &mut renaming, keys);
        assert!(
            frames.iter().all(|frame| frame.actions.is_empty()),
            "{:?}",
            frames
                .iter()
                .map(|frame| &frame.actions)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_bubble_waits_while_a_nickname_is_typed() {
        assert!(bubble_waits(Some(&Renaming::default())));
        assert!(!bubble_waits(None));
    }

    #[test]
    fn a_renamed_session_offers_its_nickname_to_edit() {
        let state = json!({"sessions": [{"id": "s1", "name": "Boutique", "nickname": "Boutique", "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"},
            {"id": "s2", "name": "pacha", "nickname": null, "state": "busy", "seen": true, "label": "Travaille", "sinceText": "3 min"}]});
        let mut renaming = None;
        let first = drive("fr", &state, &mut renaming, Vec::new());
        let row = at(&first[0], "row Boutique");
        let hovered = drive(
            "fr",
            &state,
            &mut renaming,
            vec![vec![egui::Event::PointerMoved(row)]],
        );
        let pencil = at(&hovered[1], "Renommer Boutique");
        drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::PointerMoved(row)],
                press(pencil, true),
                press(pencil, false),
            ],
        );
        assert_eq!(
            renaming.as_ref().map(|open| open.draft.as_str()),
            Some("Boutique")
        );
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![key(egui::Key::Enter), Vec::new()],
        );
        assert_eq!(renames(&frames), [] as [Action; 0]);
    }

    #[test]
    fn the_board_stays_open_while_renaming() {
        let typing = Some(Renaming {
            held: true,
            ..Renaming::default()
        });
        let waiting = Some(Renaming {
            held: false,
            ..Renaming::default()
        });
        assert!(board_holds(true, None));
        assert!(board_holds(false, typing.as_ref()));
        assert!(!board_holds(false, None));
        assert!(
            !board_holds(false, waiting.as_ref()),
            "without the keyboard, the board closes as usual"
        );
    }

    #[test]
    fn no_other_pencil_shows_while_a_name_is_typed() {
        let state = two();
        let mut renaming = None;
        let opened = open_field("fr", &state, &mut renaming);
        let other = at(opened.last().unwrap(), "row pacha");
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![vec![egui::Event::PointerMoved(other)], Vec::new()],
        );
        assert!(
            !has(frames.last().unwrap(), "Renommer"),
            "{:?}",
            frames.last().unwrap().controls
        );
    }

    #[test]
    fn a_cut_claude_name_is_offered_without_its_ellipsis() {
        let state = json!({"sessions": [{"id": "s1", "name": "Corriger la connexion du…", "nickname": null, "state": "done", "seen": true, "label": "Fini", "sinceText": "12 s"}]});
        let mut renaming = None;
        let first = drive("fr", &state, &mut renaming, Vec::new());
        let row = at(&first[0], "row Corriger la connexion du…");
        let hovered = drive(
            "fr",
            &state,
            &mut renaming,
            vec![vec![egui::Event::PointerMoved(row)]],
        );
        let pencil = at(&hovered[1], "Renommer Corriger la connexion du…");
        drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::PointerMoved(row)],
                press(pencil, true),
                press(pencil, false),
            ],
        );
        assert_eq!(
            renaming.as_ref().map(|open| open.draft.as_str()),
            Some("Corriger la connexion du")
        );
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![key(egui::Key::Enter), Vec::new()],
        );
        assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
    }

    #[test]
    fn a_pasted_tab_becomes_a_space() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let frames = drive(
            "fr",
            &state,
            &mut renaming,
            vec![
                vec![egui::Event::Paste("Bou\ttique".into())],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        assert_eq!(renames(&frames), renamed("Bou tique"));
    }

    #[test]
    fn discreet_mode_closes_the_field() {
        let state = two();
        let mut renaming = None;
        open_field("fr", &state, &mut renaming);
        let mut discreet = state.clone();
        discreet["discreet"] = json!(true);
        let frames = drive(
            "fr",
            &discreet,
            &mut renaming,
            vec![
                vec![egui::Event::Text("Boutique".into())],
                key(egui::Key::Enter),
                Vec::new(),
            ],
        );
        assert!(renaming.is_none());
        assert!(!has(frames.last().unwrap(), "Surnom"));
        assert!(renames(&frames).is_empty(), "{:?}", renames(&frames));
    }

    #[test]
    fn closing_the_board_cancels_the_renaming() {
        let open = || {
            Some(Renaming {
                session: "s1".into(),
                draft: "Bout".into(),
                fresh: false,
                held: true,
            })
        };
        for (menu, page, kept) in [
            (true, false, true),
            (true, true, false),
            (false, false, false),
        ] {
            let mut renaming = open();
            keep_renaming(&mut renaming, menu, page);
            assert_eq!(renaming.is_some(), kept, "menu {menu}, page {page}");
        }
    }

    #[test]
    fn the_panel_icons_are_rendered_at_twice_their_drawn_size() {
        let ctx = egui::Context::default();
        let (handles, _) = panel_icons(&ctx, icon_scale(1.0)).expect("panel icons");
        assert!(
            handles.iter().all(|handle| handle.size() == [36, 36]),
            "{:?}",
            handles
                .iter()
                .map(eframe::egui::TextureHandle::size)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_tiles_say_what_they_do_or_why_they_cannot() {
        let texts = Texts::new("fr");
        assert_eq!(
            tile_tips(&texts, true, true),
            [
                "Jouer au laser · clic molette",
                "Jouer à la pelote",
                "Ramener dans son coin"
            ]
        );
        assert_eq!(
            tile_tips(&texts, false, false),
            [
                "Jouer au laser · clic molette",
                "Une bulle attend",
                "Il est déjà dans son coin"
            ]
        );
    }

    fn shapes_of(
        mut run: impl FnMut(&mut egui::Ui, &super::PanelIcons) -> Vec<(String, egui::Rect)>,
    ) -> (
        Vec<(String, egui::Rect)>,
        Vec<egui::epaint::Shape>,
        super::PanelIcons,
    ) {
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut controls = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            controls = run(ui, &icons);
        });
        output.textures_delta.clear();
        (
            controls,
            output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect(),
            icons,
        )
    }

    fn uses_texture(shapes: &[egui::epaint::Shape], texture: egui::TextureId) -> bool {
        shapes.iter().any(
            |shape| matches!(shape, egui::epaint::Shape::Mesh(mesh) if mesh.texture_id == texture),
        )
    }

    #[test]
    fn the_seen_pills_carry_the_check() {
        let texts = Texts::new("fr");
        let bubble = decision_bubble(1, false);
        let (controls, shapes, icons) =
            shapes_of(|ui, icons| speech(ui, &bubble, 150.0, &texts, icons).controls);
        assert!(
            uses_texture(&shapes, icons.check),
            "the bubble's « Vu » shows the check"
        );
        let seen = controls
            .iter()
            .find(|(label, _)| label == "Vu")
            .expect("Vu")
            .1;
        let crossed = shapes.iter().any(|shape| matches!(shape, egui::epaint::Shape::LineSegment { points, .. } if points.iter().all(|point| seen.contains(*point))));
        assert!(!crossed, "no cross inside the « Vu » pill");
        let state = json!({"sessions": waiting()});
        let (_, shapes, icons) = shapes_of(|ui, icons| {
            table(ui, &state, 150.0, true, true, &texts, icons, &mut None).controls
        });
        assert!(
            uses_texture(&shapes, icons.check),
            "the session's « Vu » shows the check"
        );
    }

    #[test]
    fn the_version_sits_at_the_bottom_right() {
        let rects = page_rects(&page(&json!({"hooked": true})));
        let version = rects
            .iter()
            .find(|(label, _)| label == "version 0.7.0")
            .map(|(_, rect)| *rect)
            .expect("version");
        let lowest = rects
            .iter()
            .filter(|(label, _)| label != "version 0.7.0")
            .map(|(_, rect)| rect.bottom())
            .fold(0.0, f32::max);
        assert!(
            version.top() >= lowest - 1.0,
            "{version:?} below every control ({lowest})"
        );
        assert!(
            version.right() > PANEL_WIDTH - 30.0 && version.left() > PANEL_WIDTH / 2.0,
            "{version:?} on the right"
        );
    }

    #[test]
    fn the_back_button_mirrors_the_cross() {
        let rects = page_rects(&page(&json!({"hooked": true})));
        let find = |label: &str| {
            rects
                .iter()
                .find(|(known, _)| known == label)
                .map_or_else(|| panic!("{label} in {rects:?}"), |(_, rect)| *rect)
        };
        let (back, close) = (find("Retour"), find("Fermer"));
        assert!(
            (back.width() - 22.0).abs() < 0.5 && (back.height() - 22.0).abs() < 0.5,
            "{back:?}"
        );
        assert!((back.center().x - 20.0).abs() < 0.5, "{back:?}");
        assert!(
            (back.center().y - close.center().y).abs() < 0.5,
            "{back:?} on the line of {close:?}"
        );
    }

    #[test]
    fn the_board_offers_both_games() {
        let (controls, _) = board("fr", true, true, &json!([]), None);
        for label in ["Laser", "Pelote"] {
            assert!(
                controls.iter().any(|(known, _)| known == label),
                "{label} in {controls:?}"
            );
        }
    }

    #[test]
    fn the_yarn_entry_does_nothing_while_a_bubble_waits() {
        let (_, allowed) = board("fr", true, true, &json!([]), Some("Pelote"));
        assert!(allowed.contains(&Action::Yarn), "{allowed:?}");
        let (_, refused) = board("fr", false, true, &json!([]), Some("Pelote"));
        assert!(!refused.contains(&Action::Yarn), "{refused:?}");
    }

    #[test]
    fn every_tile_does_what_it_says() {
        let (_, laser) = board("fr", true, true, &json!([]), Some("Laser"));
        assert!(laser.contains(&Action::Play), "{laser:?}");
        let (_, corner) = board("fr", true, true, &json!([]), Some("Son coin"));
        assert!(corner.contains(&Action::ResetHome), "{corner:?}");
    }

    #[test]
    fn its_corner_does_nothing_when_the_cat_is_home() {
        let (controls, home) = board("fr", true, false, &json!([]), Some("Son coin"));
        assert!(
            controls.iter().any(|(known, _)| known == "Son coin"),
            "the tile stays: {controls:?}"
        );
        assert!(!home.contains(&Action::ResetHome), "{home:?}");
    }

    #[test]
    fn all_seen_sits_in_the_header_only_when_something_is_unseen() {
        let (quiet, _) = board("fr", true, true, &json!([]), None);
        assert!(
            !quiet.iter().any(|(known, _)| known == "Tout vu"),
            "{quiet:?}"
        );
        let (controls, actions) = board("fr", true, true, &waiting(), Some("Tout vu"));
        let find = |label: &str| {
            controls
                .iter()
                .find(|(known, _)| known == label)
                .map_or_else(|| panic!("{label} in {controls:?}"), |(_, rect)| *rect)
        };
        let (pill, close) = (find("Tout vu"), find("Fermer"));
        assert!(pill.right() < close.left(), "{pill:?} left of {close:?}");
        assert!(
            (pill.center().y - close.center().y).abs() < 1.0,
            "{pill:?} on the line of {close:?}"
        );
        assert!(actions.contains(&Action::SeenAll), "{actions:?}");
    }

    #[test]
    fn settings_and_quit_close_the_board_row() {
        let (controls, _) = board("fr", true, true, &waiting(), None);
        let tail: Vec<&str> = controls
            .iter()
            .rev()
            .take(3)
            .map(|(label, _)| label.as_str())
            .collect();
        assert_eq!(tail, ["Fermer", "Quitter", "Réglages"], "{controls:?}");
        let (settings, quit) = (
            controls[controls.len() - 3].1,
            controls[controls.len() - 2].1,
        );
        for rect in [settings, quit] {
            assert!(
                (rect.width() - 28.0).abs() < 0.5 && (rect.height() - 28.0).abs() < 0.5,
                "{rect:?}"
            );
        }
        assert!(
            (settings.center().y - quit.center().y).abs() < 0.5 && settings.right() < quit.left(),
            "{settings:?} {quit:?}"
        );
    }

    #[test]
    fn the_board_fits_its_width_in_every_language() {
        for language in ["fr", "en", "ja"] {
            let (controls, _) = board(language, true, true, &waiting(), None);
            assert!(controls.len() >= 7, "{language}: {controls:?}");
            for (label, rect) in &controls {
                assert!(
                    rect.right() <= PANEL_WIDTH,
                    "{language}: {label} ends at {}",
                    rect.right()
                );
            }
        }
    }

    #[test]
    fn the_settings_register_every_control() {
        let labels = page_controls(&page(&json!({"hooked": true})));
        for label in [
            "Lancer à l'ouverture de session",
            "Mode discret",
            "Sons",
            "Volume",
            "Plus court",
            "Plus long",
            "Branché sur Claude Code",
            "Retour",
        ] {
            assert!(
                labels.iter().any(|known| known == label),
                "{label} in {labels:?}"
            );
        }
        assert!(
            !labels.iter().any(|known| known == "Mettre à jour"),
            "{labels:?}"
        );
    }

    #[test]
    fn an_outdated_wiring_shows_the_update_button() {
        let labels = page_controls(&page(&json!({"hooked": true, "outdated": true})));
        assert!(
            labels.iter().any(|known| known == "Mettre à jour"),
            "{labels:?}"
        );
        assert!(
            !labels
                .iter()
                .any(|known| known == "Branché sur Claude Code"),
            "{labels:?}"
        );
    }

    #[test]
    fn the_card_shows_three_rows_then_eight_when_open() {
        assert_eq!(card_view(2, false), (2, false));
        assert_eq!(card_view(3, false), (3, false));
        assert_eq!(card_view(9, false), (3, true));
        assert_eq!(card_view(9, true), (8, true));
        assert_eq!(card_view(5, true), (5, true));
    }

    #[test]
    fn a_click_is_ignored_for_half_a_second() {
        assert!(!armed(Some(10.0), 10.2));
        assert!(!armed(Some(10.0), 10.49));
        assert!(armed(Some(10.0), 10.5));
        assert!(armed(Some(10.0), 12.0));
        assert!(!armed(None, 99.0), "not before the bubble is on screen");
    }

    #[test]
    fn a_press_that_began_too_early_is_refused() {
        assert!(
            !accepts(Some(0.3), Some(0.0)),
            "pressed at 0.3 s, released later"
        );
        assert!(accepts(Some(0.6), Some(0.0)));
        assert!(!accepts(Some(5.0), None));
        assert!(!accepts(None, Some(0.0)));
    }

    #[test]
    fn a_long_tool_name_keeps_the_header_within_the_bubble() {
        assert_eq!(header_widths(200.0, 50.0, 40.0), (50.0, 40.0));
        assert_eq!(header_widths(200.0, 300.0, 40.0), (153.0, 40.0));
        assert_eq!(header_widths(200.0, 50.0, 400.0), (50.0, 90.0));
        assert_eq!(header_widths(200.0, 300.0, 400.0), (103.0, 90.0));
    }

    #[test]
    fn allow_waits_for_a_masked_card_to_be_revealed() {
        assert!(allow_enabled(false, false, true));
        assert!(!allow_enabled(true, false, true));
        assert!(allow_enabled(true, true, true));
        assert!(!allow_enabled(false, false, false));
    }

    #[test]
    fn long_or_numerous_answers_fall_back_to_seen() {
        let labels = |list: &[&str]| {
            list.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
        };
        assert!(answer_fits(&labels(&["Oui", "Non"])));
        assert!(answer_fits(&labels(&["Oui", "Non", "Peut-être"])));
        assert!(!answer_fits(&labels(&["Oui"])));
        assert!(!answer_fits(&labels(&["A", "B", "C", "D"])));
        assert!(!answer_fits(&labels(&[
            "Oui, et refais tous les essais",
            "Non"
        ])));
        assert!(answer_fits(&labels(&["はい", "いいえ"])));
        assert!(!answer_fits(&labels(&[
            "はい、すべての試験をやり直す",
            "いいえ"
        ])));
    }

    #[test]
    fn a_decision_is_read_from_the_bubble() {
        let data = json!({"decision": {"requestId": "r1", "kind": "edit", "tool": "Edit", "name": "shop", "choices": null, "masked": true,
            "lines": [{"text": "a.rs", "tone": "muted"}, {"text": "x", "tone": "removed"}, {"text": "y", "tone": "added"}, {"text": "z", "tone": "odd"}, {"tone": "plain"}]}});
        let read = decision(&data).expect("a decision");
        assert_eq!(
            (
                read.request_id.as_str(),
                read.kind.as_str(),
                read.tool.as_str(),
                read.name.as_str(),
                read.masked
            ),
            ("r1", "edit", "Edit", "shop", true)
        );
        assert_eq!(
            read.lines.iter().map(|line| line.tone).collect::<Vec<_>>(),
            [Tone::Muted, Tone::Removed, Tone::Added, Tone::Plain]
        );
        assert_eq!(
            read.lines[0],
            CardLine {
                text: "a.rs".into(),
                tone: Tone::Muted
            }
        );
        assert_eq!(read.choices, [] as [String; 0]);
        assert!(!read.truncated);
        let cut = decision(&json!({"decision": {"requestId": "r3", "kind": "command", "lines": [], "truncated": true}})).unwrap();
        assert!(cut.truncated, "a cut card is known to the bubble");
        let question = decision(&json!({"decision": {"requestId": "r2", "kind": "question", "lines": [], "choices": ["Oui", "Non", 3]}})).unwrap();
        assert_eq!(question.choices, ["Oui", "Non"]);
        assert!(decision(&json!({"decision": null})).is_none());
        assert!(decision(&json!({"decision": {"kind": "edit"}})).is_none());
    }

    #[test]
    fn a_decision_bubble_registers_its_controls() {
        let (labels, _) = drawn(&decision_bubble(1, false));
        for label in ["Valider", "Refuser", "Vu"] {
            assert!(
                labels.iter().any(|known| known == label),
                "{label} in {labels:?}"
            );
        }
        let (labels, _) = drawn(&decision_bubble(12, false));
        assert!(
            labels.iter().any(|known| known == "Tout voir"),
            "{labels:?}"
        );
    }

    #[test]
    fn a_huge_card_stays_within_the_bubble_height() {
        let (_, closed) = drawn(&decision_bubble(40, false));
        let (_, open) = drawn(&decision_bubble(40, true));
        assert!(closed > 0.0 && closed < open, "{closed} {open}");
        assert!(open <= 320.0, "open card: {open} px");
    }

    #[test]
    fn the_tail_covers_the_whole_bottom_border() {
        let frame = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 100.0));
        let base = tail_base(frame);
        assert_eq!(base, 98.0, "the frame ends above its outer margin");
        let [left, right, tip] = tail_points(frame, 150.0);
        assert!(
            left.y <= base - 3.0 && right.y <= base - 3.0,
            "the tail covers the border and a little paper: {left:?} {right:?}"
        );
        assert_eq!(tip.y, base + TAIL);
        assert_eq!((left.x, right.x, tip.x), (141.0, 159.0, 153.0));
        let [left, _, tip] = tail_points(frame, -50.0);
        assert_eq!(
            (left.x, tip.x),
            (17.0, 29.0),
            "kept inside the rounded corner"
        );
        let [_, right, _] = tail_points(frame, 900.0);
        assert_eq!(right.x, 283.0);
    }

    #[test]
    fn at_the_wall_it_rises_then_stays() {
        let tilt = tilt_toward(None, None, Some(true), 1.0).expect("a turn");
        assert!(tilt.right, "the right wall");
        assert_eq!(tilt.weight(1.0), 0.0, "it starts standing");
        let middle = tilt.weight(1.0 + TILT_UP / 2.0);
        assert!(middle > 0.3 && middle < 0.7, "{middle}");
        assert_eq!(tilt.weight(1.0 + TILT_UP), 1.0, "then against the wall");
    }

    #[test]
    fn at_the_foot_of_the_wall_it_turns_back_onto_its_feet() {
        let tilt = tilt_toward(None, Some(false), None, 2.0).expect("a turn");
        assert!(!tilt.right, "the left wall");
        assert_eq!(tilt.weight(2.0), 1.0, "it starts against the wall");
        assert_eq!(tilt.weight(2.0 + TILT_DOWN), 0.0, "then standing");
        const { assert!(TILT_DOWN <= 0.25) };
    }

    #[test]
    fn an_interrupted_turn_resumes_from_where_it_is() {
        let up = tilt_toward(None, None, Some(true), 0.0).unwrap();
        let halfway = up.weight(TILT_UP / 2.0);
        let down = tilt_toward(Some(&up), Some(true), None, TILT_UP / 2.0).unwrap();
        assert!(
            (down.weight(TILT_UP / 2.0) - halfway).abs() < 1e-6,
            "no jump"
        );
        assert!(down.seconds < TILT_DOWN, "it has less way to go");
        assert_eq!(down.weight(TILT_UP / 2.0 + down.seconds), 0.0);
    }

    #[test]
    fn without_a_wall_change_no_new_turn() {
        assert_eq!(tilt_toward(None, Some(true), Some(true), 0.0), None);
        assert_eq!(tilt_toward(None, None, None, 0.0), None);
        let up = tilt_toward(None, None, Some(false), 0.0).unwrap();
        assert_eq!(
            tilt_toward(Some(&up), Some(false), Some(false), 0.1),
            Some(up),
            "the current turn goes on"
        );
    }

    #[test]
    fn the_turn_ends_exactly_on_the_poses_on_either_side() {
        let (scale, ground) = (0.38, 330.0);
        let stand = egui::pos2(900.0, 1100.0);
        let wall = egui::pos2(1920.0, 1020.0);
        for right in [false, true] {
            assert_eq!(
                leaning(stand, wall, right, 1.0, scale, ground),
                wall_placement(wall, right, scale, ground)
            );
            for w in [0.0, 0.25, 0.5, 1.0] {
                let (view, rect) = leaning(stand, wall, right, w, scale, ground);
                let pivot =
                    rect.min + egui::vec2(view.dx + MIDDLE * scale, view.dy + ground * scale);
                let expected = stand.lerp(wall, w);
                assert!(
                    (pivot - expected).length() < 1e-3,
                    "{w}: {pivot:?} vs {expected:?}"
                );
                assert_eq!(view.turn, w * if right { -90.0 } else { 90.0 });
                assert_eq!(view.flip, right, "facing its wall all along");
                assert!(
                    (rect.width() - CLING_SIDE * scale).abs() < 1e-3,
                    "{}",
                    rect.width()
                );
            }
        }
        let (_, rect) = wall_placement(wall, false, scale, ground);
        assert!(
            (rect.min - (wall - egui::vec2(CLING_PAD * scale, CLING_UP * scale))).length() < 1e-3,
            "{:?}",
            rect.min
        );
    }

    #[test]
    fn a_game_refused_by_the_brain_does_not_block_the_next_ones() {
        use serde_json::json;
        let accepted = [
            json!({"type": "pose", "name": "stand"}),
            json!({"type": "playing"}),
        ];
        assert!(!offer_refused(true, &accepted, "playing"));
        assert!(
            offer_refused(true, &[json!({"type": "pose", "name": "stand"})], "playing"),
            "no \"playing\": refused"
        );
        assert!(offer_refused(true, &[], "playing"));
        assert!(!offer_refused(false, &[], "playing"), "nothing was offered");
    }

    #[test]
    fn a_yarn_game_refused_by_the_brain_does_not_block_the_next_ones() {
        use serde_json::json;
        let accepted = [
            json!({"type": "pose", "name": "stand"}),
            json!({"type": "yarnPlaying"}),
        ];
        assert!(!offer_refused(true, &accepted, "yarnPlaying"));
        assert!(
            offer_refused(true, &[json!({"type": "playing"})], "yarnPlaying"),
            "a laser answer is not a yarn answer"
        );
        assert!(offer_refused(true, &[], "yarnPlaying"));
        assert!(
            !offer_refused(false, &[], "yarnPlaying"),
            "nothing was offered"
        );
    }

    #[test]
    fn the_badge_takes_clicks_where_it_is_drawn() {
        let model = pacha_puppet::skin::Model::parse(
            pacha_puppet::builtin::RIG,
            pacha_puppet::builtin::MOVES,
        )
        .unwrap();
        let values = model.pose("stand").unwrap();
        let head = model.part("head").unwrap();
        let (x, y) =
            pacha_puppet::paint::locate(&model, values, head, pacha_puppet::paint::BADGE_AT);
        for flip in [false, true] {
            let drawn = pacha_puppet::paint::View::framed(0.38, TOP, RIGHT, flip);
            let pixels = pacha_puppet::paint::View::framed(0.38 * 2.0, TOP, RIGHT, flip);
            let spot = (drawn.x(&model, x) * 2.0, (drawn.dy + y * drawn.scale) * 2.0);
            let (left, top, width, height) = badge_square(&model, values, &pixels, 20.0).unwrap();
            assert!(
                (left + width / 2.0 - spot.0).abs() < 1.0
                    && (top + height / 2.0 - spot.1).abs() < 1.0,
                "flipped {flip}: square at {:?}, badge drawn at {spot:?}",
                (left + width / 2.0, top + height / 2.0)
            );
        }
    }

    #[test]
    fn where_the_whole_window_takes_clicks_a_click_beside_the_cat_ends_the_yarn_game() {
        assert!(
            ends_the_yarn_game(true, false, false),
            "no input shape: the click is the cat's"
        );
        assert!(
            !ends_the_yarn_game(true, false, true),
            "with an input shape, beside the cat is not the cat"
        );
        assert!(ends_the_yarn_game(true, true, true));
        assert!(!ends_the_yarn_game(false, true, false), "no click, no end");
    }

    #[test]
    fn the_eyes_look_at_the_ball_during_a_yarn_game() {
        let look = yarn_look(
            egui::pos2(1500.0, 740.0),
            egui::pos2(1300.0, 600.0),
            egui::pos2(0.0, 0.0),
        );
        assert_eq!(look, egui::pos2(200.0, 140.0));
        let shifted = yarn_look(
            egui::pos2(1500.0, 740.0),
            egui::pos2(1300.0, 600.0),
            egui::pos2(4.0, 2.0),
        );
        assert_eq!(shifted, egui::pos2(204.0, 142.0));
    }

    #[test]
    fn no_ball_is_shown_before_the_brain_throws_it() {
        let areas = vec![Area {
            name: "one".into(),
            left: 0.0,
            top: 0.0,
            width: 1920.0,
            height: 1080.0,
            primary: true,
        }];
        let strip = terrain(&areas).unwrap();
        let (left, floor) = (strip.left, strip.top + strip.base);
        let scale = 0.38;
        let mut yarn = Yarn::offered(strip, areas, 700.0, 0.0);
        assert_eq!(yarn.ball_center(None, 1.0, scale), None, "not thrown yet");
        yarn.roll(1.0, vec![]);
        yarn.roll(1.0, vec![(f64::NAN, 750.0, 0.0)]);
        assert_eq!(
            yarn.ball_center(None, 1.0, scale),
            None,
            "nothing to follow"
        );
        yarn.roll(1.0, vec![(0.0, 750.0, 0.0), (40.0, 760.0, 0.0)]);
        for (at, x) in [(1.0, 750.0), (1.04, 760.0)] {
            let center = yarn.ball_center(None, at, scale).expect("a thrown ball");
            let expected = egui::pos2(left + x, floor - (BELOW + BALL_RADIUS) * scale);
            assert!(center.distance(expected) < 1e-3, "{center:?} {expected:?}");
        }
        yarn.roll(2.0, vec![(0.0, 760.0, 0.0), (40.0, 750.0, 0.0)]);
        assert_eq!(yarn.ball.as_ref().map(|ball| ball.travel(3.0)), Some(0.0));
    }

    #[test]
    fn a_game_whose_window_is_not_the_play_strip_stops() {
        assert!(
            stalled(true, false, false),
            "game, window not the strip, veil lifted"
        );
        assert!(
            !stalled(true, false, true),
            "under the veil, it is changing"
        );
        assert!(!stalled(true, true, false), "the strip: the game goes on");
        assert!(!stalled(false, false, false), "no game");
    }

    #[test]
    fn at_the_wall_the_paws_are_at_the_height_of_the_core() {
        assert_eq!(cling_support(0.0, 0.5), 110.0);
        assert_eq!(cling_support(500.0, 0.5), 460.0);
    }

    #[test]
    fn the_work_area_removes_the_four_edges() {
        let screen = work_screen(
            (0, 0),
            (1280, 720),
            Insets {
                left: 0,
                top: 27,
                right: 0,
                bottom: 0,
            },
            1.0,
        );
        assert_eq!(
            (screen.left, screen.top, screen.width, screen.height),
            (0.0, 27.0, 1280.0, 693.0)
        );
        let screen = work_screen(
            (100, 0),
            (2560, 1440),
            Insets {
                left: 80,
                top: 0,
                right: 0,
                bottom: 60,
            },
            2.0,
        );
        assert_eq!(
            (screen.left, screen.top, screen.width, screen.height),
            (90.0, 0.0, 1240.0, 690.0)
        );
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn gnome_work_areas_are_taken_screen_by_screen() {
        use super::reserved;
        let announced = [
            (1969, 32, 1871, 1048),
            (3840, 0, 1920, 1200),
            (0, 0, 1920, 1080),
            (0, 32, 5760, 1168),
        ];
        assert_eq!(
            reserved((1920, 0), (1920, 1080), 1.0, &announced),
            Insets {
                left: 49,
                top: 32,
                right: 0,
                bottom: 0
            },
            "the dock and the bar"
        );
        assert_eq!(
            reserved((0, 0), (1920, 1080), 1.0, &announced),
            Insets::default()
        );
        assert_eq!(
            reserved((3840, 0), (1920, 1200), 1.0, &announced),
            Insets::default()
        );
        assert_eq!(
            reserved((0, 0), (1920, 1080), 1.0, &[(0, 32, 5760, 1168)]),
            Insets {
                left: 0,
                top: 32,
                right: 0,
                bottom: 0
            }
        );
        assert_eq!(
            reserved((0, 0), (1280, 720), 1.0, &[(0, 27, 1280, 693)]),
            Insets {
                left: 0,
                top: 27,
                right: 0,
                bottom: 0
            }
        );
        assert_eq!(reserved((0, 0), (1280, 720), 1.0, &[]), Insets::default());
    }

    #[test]
    fn a_held_or_moved_press_grabs_the_cat() {
        assert!(
            !grip_after(10.0, 10.299, 5.0),
            "299 ms and 5 points: still a click"
        );
        assert!(grip_after(10.0, 10.3, 0.0), "300 ms: grabbed");
        assert!(grip_after(10.0, 10.05, 6.0), "6 points: grabbed");
    }

    #[test]
    fn a_fall_speeds_up() {
        let drop = fall((100.0, 500.0), 100.0, 2.0);
        assert!(
            (drop.seconds - (2.0 * 400.0 / 2500.0_f64).sqrt()).abs() < 1e-6,
            "{}",
            drop.seconds
        );
        let (x, y) = drop.at(2.0 + drop.seconds / 2.0);
        assert!(
            (x - 100.0).abs() < 1e-3 && (y - 400.0).abs() < 0.5,
            "halfway through, a quarter of the height: ({x}, {y})"
        );
        assert_eq!(drop.at(2.0 + drop.seconds + 0.01), (100.0, 100.0));
        assert!(drop.gliding(2.0 + drop.seconds / 2.0) && !drop.gliding(2.0 + drop.seconds + 0.01));
    }

    #[test]
    fn dropped_below_its_floor_it_lands_at_once() {
        let drop = fall((2500.0, 50.0), 120.0, 0.0);
        assert_eq!(drop.at(0.0), (2500.0, 120.0));
        assert!(!drop.gliding(0.0));
    }

    #[test]
    fn a_leap_follows_a_parabola() {
        let leap = Motion {
            from: (100.0, 0.0),
            to: (300.0, 0.0),
            peak: 80.0,
            start: 10.0,
            seconds: 1.0,
            fall: false,
        };
        let (x, y) = leap.at(10.5);
        assert!(
            (x - 200.0).abs() <= 1.0 && (y - 80.0).abs() <= 1.0,
            "({x}, {y})"
        );
        assert_eq!(leap.at(11.0), (300.0, 0.0));
        assert_eq!(leap.at(9.0), (100.0, 0.0));
        let drop = Motion {
            from: (0.0, 200.0),
            to: (0.0, 0.0),
            peak: 0.0,
            start: 0.0,
            seconds: 1.0,
            fall: false,
        };
        assert_eq!(drop.at(0.5), (0.0, 100.0));
        assert!(leap.gliding(10.5) && !leap.gliding(11.0));
    }

    #[test]
    fn the_closing_steps() {
        assert_eq!(CLOSE_CHOICES.len(), 8);
        assert_eq!(CLOSE_CHOICES[0], Some(5000));
        assert_eq!(CLOSE_CHOICES[7], None);
        let (fr, en, ja) = (Texts::new("fr"), Texts::new("en"), Texts::new("ja"));
        assert_eq!(
            [
                close_label(&fr, Some(5000)),
                close_label(&fr, Some(60_000)),
                close_label(&fr, None)
            ],
            ["5 s", "1 min", "Jamais"]
        );
        assert_eq!(
            [
                close_label(&en, Some(30_000)),
                close_label(&en, Some(180_000)),
                close_label(&en, None)
            ],
            ["30 s", "3 min", "Never"]
        );
        assert_eq!(
            [
                close_label(&ja, Some(5000)),
                close_label(&ja, Some(120_000)),
                close_label(&ja, None)
            ],
            ["5秒", "2分", "しない"]
        );
        assert_eq!(close_index(Some(10_000)), 1);
        assert_eq!(close_index(None), 7);
        assert_eq!(close_index(Some(12_345)), 1, "a value off the steps: 10 s");
    }

    #[test]
    fn closing_in_the_prefs() {
        let coats = pacha_puppet::coat::Coats::parse(pacha_puppet::builtin::COATS).unwrap();
        assert_eq!(
            Prefs::from(&serde_json::json!({"closeMs": null}), &coats).close_ms,
            None
        );
        assert_eq!(
            Prefs::from(&serde_json::json!({"closeMs": 60000}), &coats).close_ms,
            Some(60_000)
        );
        assert_eq!(
            Prefs::from(&serde_json::json!({}), &coats).close_ms,
            Some(10_000)
        );
    }

    #[test]
    fn a_startup_request_without_effect_is_said() {
        let fr = Texts::new("fr");
        assert_eq!(startup_note(&fr, true, true, Ok("launched".into())), None);
        assert_eq!(startup_note(&fr, false, false, Ok("nothing".into())), None);
        assert_eq!(
            startup_note(&fr, true, false, Err("refused".into())).as_deref(),
            Some("refused")
        );
        let silent =
            startup_note(&Texts::new("fr"), true, false, Ok("launched".into())).expect("a note");
        assert!(silent.contains("pas pris"), "{silent}");
        let silent =
            startup_note(&Texts::new("en"), true, false, Ok("launched".into())).expect("a note");
        assert!(silent.contains("did not accept"), "{silent}");
    }
    use pacha_puppet::builtin;
    use pacha_puppet::coat::Coats;
    use serde_json::json;

    #[test]
    fn damaged_prefs_give_the_defaults() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        let prefs = Prefs::from(
            &json!({"coat": "zebra", "pattern": null, "volume": 300}),
            &coats,
        );
        assert_eq!(
            (
                prefs.coat.as_str(),
                prefs.pattern.as_str(),
                prefs.sound,
                prefs.volume
            ),
            ("taupe", "spots", true, 50)
        );
        let prefs = Prefs::from(
            &json!({"coat": "ginger", "pattern": "tabby", "sound": false, "volume": 30}),
            &coats,
        );
        assert_eq!(
            (
                prefs.coat.as_str(),
                prefs.pattern.as_str(),
                prefs.sound,
                prefs.volume
            ),
            ("ginger", "tabby", false, 30)
        );
        let prefs = Prefs::from(&serde_json::Value::Null, &coats);
        assert_eq!(
            (
                prefs.coat.as_str(),
                prefs.pattern.as_str(),
                prefs.sound,
                prefs.volume
            ),
            ("taupe", "spots", true, 50)
        );
    }

    #[test]
    fn the_quota_line_takes_a_plain_dash() {
        assert_eq!(
            quota_line(&Texts::new("fr"), Some(8.0), Some(78.0)).as_deref(),
            Some("Quota - 5 h : 8 % · 7 j : 78 %")
        );
        assert_eq!(
            quota_line(&Texts::new("en"), Some(8.0), None).as_deref(),
            Some("Quota - 5h: 8%")
        );
        assert_eq!(
            quota_line(&Texts::new("ja"), None, Some(78.4)).as_deref(),
            Some("利用枠 - 7日：78%")
        );
        assert_eq!(quota_line(&Texts::new("fr"), None, None), None);
    }

    #[test]
    fn the_language_is_read_from_the_prefs() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        let prefs = Prefs::from(
            &json!({"language": "en", "languageShown": "en", "languageSystem": "ja"}),
            &coats,
        );
        assert_eq!(
            (
                prefs.language.as_str(),
                prefs.language_shown.as_str(),
                prefs.language_system.as_str()
            ),
            ("en", "en", "ja")
        );
        let prefs = Prefs::from(&json!({"language": "klingon", "languageShown": 3}), &coats);
        assert_eq!(
            (
                prefs.language.as_str(),
                prefs.language_shown.as_str(),
                prefs.language_system.as_str()
            ),
            ("en", "en", "en")
        );
    }

    #[test]
    fn the_claude_code_character_follows_its_logo() {
        assert_eq!(
            CLAUDE_MASCOT.len(),
            5,
            "two character rows for the body, half a row for the legs"
        );
        assert!(
            CLAUDE_MASCOT.iter().all(|row| row.len() == 18),
            "nine characters of two pixels"
        );
        for row in CLAUDE_MASCOT {
            assert_eq!(
                row.chars().rev().collect::<String>().as_str(),
                row,
                "symmetric: {row}"
            );
        }
        let count = |mark: char| {
            CLAUDE_MASCOT
                .iter()
                .map(|row| row.chars().filter(|c| *c == mark).count())
                .sum::<usize>()
        };
        assert_eq!(count('o'), 2, "two eyes");
        assert_eq!(
            CLAUDE_MASCOT[4].chars().filter(|c| *c == '#').count(),
            4,
            "four legs"
        );
        assert_eq!(
            CLAUDE_MASCOT[2].chars().position(|c| c == '#'),
            Some(1),
            "the arms stick out of the body"
        );
    }

    #[test]
    fn the_character_is_painted_without_seams() {
        let pixmap = mascot_pixmap(24).expect("painted");
        assert_eq!(pixmap.height(), 24);
        assert_eq!(pixmap.width(), 44, "18 columns of 2.4 pixels, rounded up");
        for x in 3..40 {
            let alpha = pixmap.pixel(x, 12).unwrap().alpha();
            assert!(alpha > 230, "seam at x = {x} (opacity {alpha})");
        }
        let eye = pixmap.pixel((5.5 * 2.4) as u32, 7).unwrap().demultiply();
        assert!(eye.red() < 120, "eye: {eye:?}");
        let body = pixmap.pixel(20, 7).unwrap().demultiply();
        assert!(body.red() > 180 && body.blue() < 120, "body: {body:?}");
    }

    #[test]
    fn every_coat_and_every_pattern_has_its_name_in_every_language() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        for code in ["fr", "en", "ja"] {
            let texts = Texts::new(code);
            for id in coats.names() {
                assert!(texts.has(&format!("coat.{id}")), "{code} coat.{id}");
            }
            for (id, _, _) in builtin::PATTERNS {
                assert!(texts.has(&format!("pattern.{id}")), "{code} pattern.{id}");
            }
        }
    }

    #[test]
    fn a_japanese_line_wraps_in_the_bubble() {
        let ctx = egui::Context::default();
        let line = "お邪魔してすみません。セッションが許可をお待ちです。ターミナルに戻らなくても、ここから確認できます。";
        let mut size = egui::Vec2::ZERO;
        let mut rows = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let galley = ui.ctx().fonts_mut(|fonts| {
                fonts.layout(
                    line.to_string(),
                    egui::FontId::proportional(15.0),
                    egui::Color32::BLACK,
                    240.0,
                )
            });
            size = galley.size();
            rows = galley.rows.len();
        });
        output.textures_delta.clear();
        assert!(rows > 1, "{rows} line(s)");
        assert!(size.x <= 241.0, "width {}", size.x);
    }

    #[test]
    fn the_hookup_is_read_from_the_prefs() {
        let coats = Coats::parse(builtin::COATS).unwrap();
        assert_eq!(
            Prefs::from(&json!({"hooked": false}), &coats).hooked,
            Some(false)
        );
        assert_eq!(
            Prefs::from(&json!({"hooked": true}), &coats).hooked,
            Some(true)
        );
        assert_eq!(Prefs::from(&json!({"hooked": null}), &coats).hooked, None);
        assert_eq!(Prefs::from(&json!({}), &coats).hooked, None);
    }

    #[test]
    fn the_answers_of_a_bubble_are_read() {
        let data = json!({"choices": [
            {"label": "Hook up", "action": {"type": "hookup"}},
            {"label": "Later", "action": {"type": "hookupLater"}},
            {"label": 3, "action": {"type": "x"}},
            {"label": "Unknown", "action": {"type": "seenAll"}},
            {"label": "No action"},
        ]});
        let read = choices(&data);
        assert_eq!(
            read,
            [
                ("Hook up".to_string(), Action::Hookup),
                ("Later".to_string(), Action::HookupLater)
            ]
        );
        assert_eq!(
            choices(&json!({"choices": null})),
            [] as [(String, Action); 0]
        );
    }

    #[test]
    fn a_closed_bubble_is_named_by_its_brain_id() {
        let alone = read_bubble(&json!({"id": 9_007_199_254_740_993_u64, "lines": []}));
        assert_eq!(alone.id, 9_007_199_254_740_993);
        assert_eq!(
            close_action(&alone),
            Action::BubbleClosed {
                id: Some(9_007_199_254_740_993)
            }
        );
        let seen = read_bubble(&json!({"id": 9_007_199_254_740_993_u64, "sessionId": "s1"}));
        assert_eq!(
            close_action(&seen),
            Action::Seen {
                session_id: "s1".into()
            }
        );
    }

    fn seen_clicked(mut bubble: Bubble, pressed: f64, released: f64) -> Vec<Action> {
        let texts = Texts::new("fr");
        let seen = texts.get("bubble.seen");
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let appeared = 10.0;
        bubble.armed_since = Some(appeared);
        let mut spot = egui::Pos2::ZERO;
        let mut actions = Vec::new();
        for (step, later) in [(0, 0.0), (1, pressed), (2, released)] {
            let events = match step {
                1 => press(spot, true),
                2 => press(spot, false),
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                time: Some(appeared + later),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let outcome = speech(ui, &bubble, 150.0, &texts, &icons);
                spot = outcome
                    .controls
                    .iter()
                    .find(|(label, _)| *label == seen)
                    .expect("seen")
                    .1
                    .center();
                bubble.pressed_at = outcome.bubble_pressed.or(bubble.pressed_at);
                actions.extend(outcome.actions);
            });
            output.textures_delta.clear();
        }
        actions
    }

    #[test]
    fn a_click_on_seen_meant_for_the_bubble_before_a_card_is_ignored() {
        let card = decision_bubble(1, false);
        let seen = close_action(&card);
        assert_eq!(seen_clicked(card.clone(), 0.2, 0.25), []);
        assert_eq!(seen_clicked(card.clone(), 0.4, 0.6), []);
        assert_eq!(seen_clicked(card, 0.5, 0.55), [seen]);
    }

    #[test]
    fn seen_acts_at_once_on_a_bubble_without_a_card() {
        let mut plain = decision_bubble(1, false);
        plain.decision = None;
        let seen = close_action(&plain);
        assert_eq!(seen_clicked(plain, 0.2, 0.25), [seen]);
    }

    #[test]
    fn a_card_scrolls_as_soon_as_it_holds_more_than_it_shows() {
        assert!(!card_scrolls(CARD_CLOSED, false));
        assert!(card_scrolls(CARD_CLOSED + 1, false));
        assert!(card_scrolls(CARD_OPEN, false));
        assert!(!card_scrolls(CARD_OPEN, true));
        assert!(card_scrolls(CARD_OPEN + 1, true));
    }

    fn wheeled(bubble: &Bubble, delta: f32) -> Option<CardScroll> {
        let texts = Texts::new("fr");
        let ctx = egui::Context::default();
        let (_handles, icons) = panel_icons(&ctx, 2.0).expect("panel icons");
        let mut scroll: Option<CardScroll> = None;
        for step in 0..60 {
            let events = match (step, scroll) {
                (1, Some(card)) => vec![egui::Event::PointerMoved(card.area.center())],
                (2, Some(_)) => vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, delta),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::default(),
                }],
                _ => Vec::new(),
            };
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    scroll = speech(ui, bubble, 150.0, &texts, &icons).card_scroll;
                },
            );
            output.textures_delta.clear();
        }
        scroll
    }

    #[test]
    fn the_wheel_scrolls_a_card_closed_or_open_down_to_its_end() {
        assert_eq!(wheeled(&decision_bubble(1, false), -40.0), None);
        let closed =
            wheeled(&decision_bubble(12, false), -40.0).expect("a closed card that scrolls");
        assert!(
            closed.offset > 0.0 && closed.offset < closed.room,
            "{closed:?}"
        );
        let end =
            wheeled(&decision_bubble(12, false), -100_000.0).expect("a closed card that scrolls");
        assert!(
            end.room > 0.0 && (end.room - end.offset).abs() < 1.0,
            "{end:?}"
        );
        let open = wheeled(&decision_bubble(40, true), -40.0).expect("an open card that scrolls");
        assert!(open.offset > 0.0 && open.offset < open.room, "{open:?}");
    }

    #[test]
    fn a_closed_card_that_scrolls_still_shows_three_rows() {
        let frame = 16.0;
        let open = wheeled(&decision_bubble(40, true), 0.0).expect("an open card that scrolls");
        let closed = wheeled(&decision_bubble(40, false), 0.0).expect("a closed card that scrolls");
        let row = (open.area.height() - frame) / CARD_OPEN as f32;
        let expected = CARD_CLOSED as f32 * row + frame;
        assert!(
            (closed.area.height() - expected).abs() < 1.5,
            "closed {} px, expected {expected} px",
            closed.area.height()
        );
    }

    #[test]
    fn the_fade_of_a_closed_card_goes_once_its_end_is_reached() {
        assert!(more_below(160.0, 0.0, 48.0));
        assert!(more_below(160.0, 60.0, 48.0));
        assert!(!more_below(160.0, 112.0, 48.0));
        assert!(!more_below(48.0, 0.0, 48.0));
    }

    #[test]
    fn the_core_window_settings_agree_with_the_window_look() {
        for raw in [
            json!({}),
            json!({"height": 1000, "marginRight": -5, "marginBottom": -1}),
            json!({"height": 10, "marginRight": -0.5}),
            json!({"height": "200", "marginRight": true, "marginBottom": null}),
        ] {
            let map = raw.as_object().expect("an object");
            let core = pacha_core::brain::WindowSettings::read(map);
            let sent = serde_json::to_value(core).expect("settings serialize");
            assert_eq!(super::Look::from(&sent), super::Look::from(&raw), "{raw}");
        }
    }
}
