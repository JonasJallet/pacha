use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pacha_desk::cat::Cat;
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::startup::Startup;
use pacha_puppet::anim::Player;
use pacha_puppet::builtin;
use pacha_puppet::coat::Coats;
use pacha_puppet::paint::{Painter, Sprites};
use pacha_puppet::skin::Model;
use pacha_puppet::sound;
use pacha_puppet::texts::Texts;
use pacha_puppet::tiny_skia::Pixmap;

use crate::floor::{Area, Home};
use eframe::egui;
use serde_json::Value;

use crate::veil::Veil;
use crate::voice::Voice;
use crate::yarn::BallView;

mod board;
mod bubble;
mod cat;
mod commands;
mod games;
mod input;
mod motion;
mod panel;
mod place;
mod prefs;
mod settings;
mod widgets;
mod window;

use board::{Renaming, bubble_waits};
use bubble::{Bubble, read_bubble};
use games::{Game, Yarn, offer_refused};
use input::Rub;
use prefs::Prefs;
use widgets::{LASER, PanelIcons};
use window::{Look, Screen, overlay};

#[cfg(test)]
thread_local! {
    static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn note(text: &str) {
    #[cfg(test)]
    NOTES.with_borrow_mut(|notes| notes.push(text.to_string()));
    let _ = writeln!(std::io::stderr(), "[pacha] {text}");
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

#[cfg(test)]
mod tests;
