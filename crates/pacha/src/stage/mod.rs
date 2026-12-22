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
mod prefs;
mod settings;
mod widgets;
mod window;

use board::{Renaming, bubble_waits};
#[cfg(test)]
use board::{board_holds, keep_renaming, quota_line, table, tile_tips};
use bubble::{Bubble, read_bubble};
#[cfg(test)]
use bubble::{
    CARD_CLOSED, CARD_OPEN, CardLine, Tone, accepts, allow_enabled, answer_fits, armed,
    card_scrolls, card_view, choices, close_action, decision, header_widths, more_below, speech,
};
#[cfg(test)]
use cat::badge_square;
use games::{Game, Yarn, offer_refused};
#[cfg(test)]
use games::{stalled, yarn_look};
use input::Rub;
#[cfg(test)]
use input::{ends_the_yarn_game, grip_after, quiet_keys};
#[cfg(test)]
use motion::{
    CLING_PAD, CLING_SIDE, CLING_UP, MIDDLE, Motion, TILT_DOWN, TILT_UP, cling_support, fall,
    leaning, tilt_toward, wall_placement,
};
#[cfg(test)]
use panel::{CardScroll, PANEL_WIDTH, startup_note};
use prefs::Prefs;
#[cfg(test)]
use settings::{
    CLAUDE_MASCOT, CLOSE_CHOICES, PageView, close_index, close_label, close_step, mascot_pixmap,
    settings,
};
use widgets::{LASER, PanelIcons};
#[cfg(test)]
use widgets::{TAIL, icon_scale, panel_icons, tail_base, tail_points};
#[cfg(all(test, unix, not(target_os = "macos")))]
use window::reserved;
#[cfg(test)]
use window::{BELOW, Insets, RIGHT, TOP, work_screen};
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
