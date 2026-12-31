use std::io::Write;
use std::time::{Duration, Instant};

use crate::texts::Texts;
use pacha_desk::cat::Cat;
use pacha_desk::paths::Paths;
use pacha_desk::startup::Startup;
use pacha_puppet::builtin;
use pacha_puppet::cat::{Marks, Outfit, Pattern};
use pacha_puppet::coat::{Coats, DEFAULT_COAT};
use pacha_puppet::error::PuppetError;
use pacha_puppet::tiny_skia::Pixmap;

use crate::floor::{Area, Home};
use eframe::egui;
use pacha_core::brain::{Board, Output, WindowSettings};
use pacha_core::director::CatCommand;
use serde_json::Value;

use crate::veil::Veil;
use crate::voice::Voice;
use crate::yarn::BallView;

mod actor;
mod board;
mod bubble;
mod card;
mod cat;
mod clock;
mod commands;
mod games;
mod input;
mod launch;
mod letters;
mod motion;
#[cfg(all(unix, not(target_os = "macos")))]
mod outline;
mod panel;
mod place;
mod prefs;
mod settings;
mod tempo;
mod theme;
mod widgets;
mod window;

use actor::Actor;
use board::{Renaming, bubble_waits};
use bubble::{Bubble, read_bubble};
use clock::Clock;
use games::{Game, Yarn, offer_refused};
use input::{Pass, Rub};
#[cfg(all(unix, not(target_os = "macos")))]
use outline::Outline;
use panel::Parting;
use place::WorkAreas;
use prefs::Prefs;
use tempo::Tempo;
use theme::SystemTheme;
use widgets::PanelIcons;
use window::{Look, Screen};

pub(crate) use launch::run;

const SMOOTH: f64 = 1.0 / 60.0;
const SOONEST: f64 = 0.001;

#[cfg(test)]
thread_local! {
    static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn note(text: &str) {
    #[cfg(test)]
    NOTES.with_borrow_mut(|notes| notes.push(text.to_string()));
    let _ = writeln!(std::io::stderr(), "[pacha] {text}");
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of one frame, not the phases of one thing"
)]
struct Stage {
    _lock: std::fs::File,
    version: &'static str,
    cat: Cat,
    actor: Actor,
    outfit: Outfit,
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
    work_cache: Option<WorkAreas>,
    asked: [u32; 3],
    look: Look,
    pixmap: Option<Pixmap>,
    picture: Option<egui::TextureHandle>,
    sent: bool,
    density: f32,
    near: Option<egui::Pos2>,
    in_sight: bool,
    system: SystemTheme,
    parting: Option<Parting>,
    born: Option<f64>,
    dirty: bool,
    clock: Clock,
    #[cfg(all(unix, not(target_os = "macos")))]
    outline: Outline,
    rendered: Option<(u32, u32)>,
    drawn_at: f64,
    tempo: Tempo,
    shown: Option<(Marks, egui::Vec2)>,
    safe: bool,
    placed_for: Option<String>,
    anchor: Option<egui::Rect>,
    home_corner: Option<(i32, i32)>,
    screen: Option<Screen>,
    screen_name: Option<String>,
    areas: Vec<Area>,
    home: Option<Home>,
    game: Option<Game>,
    offered: Option<Game>,
    play_wanted: bool,
    board: Option<Board>,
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
    badge_noted: Option<(usize, i32, i32)>,
    pressed: Option<(f64, egui::Pos2)>,
    quit: bool,
    trace: bool,
    #[cfg(all(unix, not(target_os = "macos")))]
    shaper: Option<crate::platform::x11::Shaper>,
    #[cfg(all(unix, not(target_os = "macos")))]
    monitors: Option<crate::platform::x11::Monitors>,
    #[cfg(all(unix, not(target_os = "macos")))]
    monitor_list: Option<(Vec<crate::platform::x11::Monitor>, f64)>,
    #[cfg(unix)]
    clear_tries: u8,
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

fn in_sight(frame: &eframe::Frame) -> bool {
    frame.winit_window().is_none_or(|window| {
        window.is_visible() != Some(false) && window.is_minimized() != Some(true)
    })
}

fn seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |now| now.subsec_nanos())
}

fn view_trace(output: &Output) -> Option<String> {
    let method = match output {
        Output::Create(_) => "create",
        Output::ShowBubble(_) => "showBubble",
        Output::HideBubble(_) => "hideBubble",
        Output::StartPlay => "startPlay",
        Output::StartYarn => "startYarn",
        Output::ResetHome => "resetHome",
        Output::Settings(_) => "applySettings",
        Output::Prefs(_) => "applyPrefs",
        Output::Destroy => "destroy",
        Output::View(_) | Output::Cat(_) | Output::Stopped => return None,
    };
    let data = serde_json::to_value(output).unwrap_or_default();
    Some(format!(
        "view: {method} {}",
        data.get("value")
            .unwrap_or(&Value::Null)
            .to_string()
            .chars()
            .take(160)
            .collect::<String>()
    ))
}

impl Stage {
    fn new(
        ctx: &egui::Context,
        paths: &Paths,
        version: &'static str,
        instance: std::fs::File,
        voice: Voice,
    ) -> Result<Stage, PuppetError> {
        let coats = Coats::parse(builtin::COATS)?;
        let waker = ctx.clone();
        let cat = Cat::start(move || waker.request_repaint(), paths, version);
        let outfit = coats
            .outfit(DEFAULT_COAT, Pattern::default())
            .ok_or(PuppetError::NoCoat)?;
        Ok(Stage {
            _lock: instance,
            version,
            cat,
            actor: Actor::new(seed()),
            outfit,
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
            look: Look::from(&WindowSettings::default()),
            pixmap: None,
            picture: None,
            sent: false,
            density: 1.0,
            near: None,
            in_sight: true,
            system: SystemTheme::default(),
            parting: None,
            born: None,
            dirty: true,
            clock: Clock::start(),
            #[cfg(all(unix, not(target_os = "macos")))]
            outline: Outline::default(),
            rendered: None,
            drawn_at: f64::NEG_INFINITY,
            tempo: Tempo::default(),
            shown: None,
            safe: false,
            placed_for: None,
            anchor: None,
            home_corner: None,
            screen: None,
            screen_name: None,
            areas: Vec::new(),
            home: None,
            game: None,
            offered: None,
            play_wanted: false,
            board: None,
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
            #[cfg(unix)]
            clear_tries: 3,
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
        self.clock.now()
    }

    fn apply_view(&mut self, output: Output, ctx: &egui::Context) {
        if let Some(line) = self.trace.then(|| view_trace(&output)).flatten() {
            note(&line);
        }
        match output {
            Output::Create(creation) => {
                self.safe = creation.safe;
                self.actor.be_still(creation.settings.still, creation.safe);
                self.home = creation.home.as_ref().map(Home::from);
                self.apply_prefs(&creation.prefs, ctx);
                self.apply_look(Look::from(&creation.settings), ctx);
            }
            Output::Settings(settings) => self.apply_look(Look::from(&settings), ctx),
            Output::View(board) => {
                self.board = Some(board);
                self.dirty = true;
            }
            Output::ShowBubble(bubble) => {
                self.bubble = Some(read_bubble(bubble));
                self.bubble_hover = false;
                self.actor.stay();
                if !bubble_waits(self.renaming.as_ref()) {
                    self.menu = false;
                }
            }
            Output::HideBubble(id) => {
                if self.bubble.as_ref().is_some_and(|bubble| bubble.id == id) {
                    self.bubble = None;
                }
            }
            Output::StartPlay => {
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
            Output::StartYarn => {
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
            Output::ResetHome => {
                self.home = None;
                self.placed_for = None;
                self.actor.is_home();
            }
            Output::Prefs(prefs) => self.apply_prefs(&prefs, ctx),
            Output::Destroy => self.quit = true,
            Output::Cat(_) | Output::Stopped => {}
        }
    }

    fn apply_look(&mut self, look: Look, ctx: &egui::Context) {
        if look == self.look {
            return;
        }
        self.look = look;
        self.actor.be_still(look.still, self.safe);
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
            self.resize(ctx, look.window());
        }
    }
}

impl Stage {
    fn frame_ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.in_sight = in_sight(frame);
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
        self.density = ctx.pixels_per_point();
        let spot = self.cat_spot(whole, at);
        self.render(self.density, spot, at);
        #[cfg(all(unix, not(target_os = "macos")))]
        self.keep_the_outline(frame, wide, at, &ctx);
        self.was_wide = wide;
        self.interact(
            ui,
            &Pass {
                ctx: &ctx,
                whole,
                spot,
                at,
                wide,
                playing,
            },
        );
        self.look_around(whole, spot, at);
        #[cfg(all(unix, not(target_os = "macos")))]
        self.dress_new_windows(frame);
        #[cfg(target_os = "macos")]
        self.settle_new_windows();
        if self.veil.is_some() {
            return;
        }
        let spot = self.cat_spot(whole, at);
        self.paint_cat(ui, spot);
        if self
            .game
            .as_ref()
            .is_none_or(|game| game.lean(at).is_none())
        {
            self.badge(ui, spot);
        }
        self.paint_dot(ui);
    }

    fn count_and_report_the_wakes(&mut self) {
        self.wakes += 1;
        let now = self.time();
        if now - self.wakes_since >= 5.0 {
            note(&format!(
                "wakes at {now:.1} s: {} in {:.0} s \
                 (asked by animation {}, near deadline {}, voice {}, \
                 menu: {}, bubble: {}, voice {:?})",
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
                "drawing at {now:.1} s: {} cats drawn, {:.2} ms each, \
                 {} passes through ui, {:.2} ms each",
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

    fn live_until(&mut self, at: f64) {
        let scale = self.look.scale();
        let feet = if let Some(yarn) = &self.yarn {
            Some(yarn.motion.at(at))
        } else {
            self.game
                .as_ref()
                .filter(|game| !game.over)
                .map(|game| game.feet(at, scale, self.actor.rise()))
        };
        if let Some((x, y)) = feet {
            self.actor
                .carry_to(f64::from(x / scale), f64::from(y / scale));
        }
        self.actor.advance(at);
    }

    fn next_frame(&self, at: f64) -> Option<f64> {
        let gliding = self.game.as_ref().is_some_and(|game| game.gliding(at))
            || self.yarn.as_ref().is_some_and(|yarn| {
                yarn.motion.gliding(at) || yarn.ball.as_ref().is_some_and(|ball| ball.moving(at))
            });
        if gliding || self.actor.is_away() {
            return Some(SMOOTH);
        }
        self.actor
            .next_change(f64::from(self.look.scale() * self.density))
    }

    fn step(&mut self, ctx: &egui::Context) {
        if self.trace {
            self.count_and_report_the_wakes();
        }
        self.cat.pump();
        for output in self.cat.take_views() {
            self.apply_view(output, ctx);
        }
        let at = self.time();
        self.live_until(at);
        let commands = self.cat.take_commands();
        let refused = offer_refused(self.offered.is_some(), &commands, &CatCommand::Playing);
        let yarn_refused = offer_refused(
            self.yarn_offered.is_some(),
            &commands,
            &CatCommand::YarnPlaying,
        );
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
        self.live_until(at);
        if let Some(wait) = self.next_frame(at) {
            let left = self.tempo.next(at, wait) - self.time();
            ctx.request_repaint_after(Duration::from_secs_f64(left.max(SOONEST)));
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
