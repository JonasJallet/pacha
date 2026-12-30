use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::texts::Texts;
use eframe::egui;
use pacha_core::brain::{Output, Probe};
use pacha_core::conductor;
use pacha_core::director::CatCommand;
use pacha_desk::lock::LOCK;
use pacha_desk::paths::Paths;
use pacha_desk::setup::{Wiring, wiring};
use pacha_desk::startup::Startup;
use serde_json::Value;

use super::press;
use crate::floor::{Area, Home, home_after, terrain};
use crate::stage::board::Renaming;
use crate::stage::cat::Spot;
use crate::stage::games::{Game, Yarn};
use crate::stage::motion::Motion;
use crate::stage::theme::Theme;
use crate::stage::window::{BESIDE, Screen};
use crate::stage::{NOTES, Stage};
use crate::voice::Voice;

const PANEL: &str = "pacha-panel";
const EGUI_AHEAD: f64 = 100.0;

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let folder = std::env::temp_dir().join(format!(
            "pacha-live-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Panel {
    at: f64,
    found: Option<[f32; 4]>,
    events: RefCell<Vec<egui::Event>>,
    asked: Cell<Option<egui::Rect>>,
    density: f32,
    drawn: RefCell<Vec<egui::Shape>>,
}

impl Panel {
    fn draw(&self, ctx: &egui::Context, viewport: egui::ImmediateViewport<'_>) {
        let egui::ImmediateViewport {
            ids,
            builder,
            mut viewport_ui_cb,
        } = viewport;
        let place =
            egui::Rect::from_min_size(builder.position.unwrap(), builder.inner_size.unwrap());
        let mut events = Vec::new();
        let panel = ids.this == egui::ViewportId::from_hash_of(PANEL);
        if panel {
            events = self.events.take();
            self.asked.set(Some(place));
        }
        let found = self.found.map(|[left, top, width, height]| {
            egui::Rect::from_min_size(
                place.min + egui::vec2(left, top),
                place.size() + egui::vec2(width, height),
            )
        });
        let info = egui::ViewportInfo {
            parent: Some(ids.parent),
            inner_rect: found,
            native_pixels_per_point: Some(self.density),
            ..Default::default()
        };
        let input = egui::RawInput {
            viewport_id: ids.this,
            viewports: std::iter::once((ids.this, info)).collect(),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, place.size())),
            time: Some(self.at + EGUI_AHEAD),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| viewport_ui_cb(ui));
        output.textures_delta.clear();
        if panel {
            let shapes = output.shapes.into_iter().map(|clipped| clipped.shape);
            self.drawn.replace(shapes.collect());
        }
    }
}

pub(super) struct Live {
    pub(super) stage: Stage,
    pub(super) ctx: egui::Context,
    pub(super) window_stuck: bool,
    pub(super) panel_in_place: bool,
    pub(super) panel_off: [f32; 4],
    pub(super) panel_asked: Option<egui::Rect>,
    pub(super) panel_drawn: Vec<egui::Shape>,
    pub(super) density: f32,
    pub(super) cursor: egui::CursorIcon,
    pub(super) keyboard_asked: bool,
    pub(super) next: Duration,
    asked: Arc<Mutex<Vec<Duration>>>,
    at: f64,
    folder: Folder,
}

impl Live {
    pub(super) fn new() -> Live {
        let folder = Folder::new();
        let paths = Paths {
            runtime: folder.0.join("run"),
            config: folder.0.join("config"),
            state: folder.0.join("state"),
            registry: folder.0.join("claude").join("sessions"),
            volatile: true,
        };
        for made in [&paths.runtime, &paths.state] {
            std::fs::create_dir_all(made).unwrap();
        }
        let instance = std::fs::File::create(paths.state.join(LOCK)).unwrap();
        let ctx = super::context();
        #[cfg(all(unix, not(target_os = "macos")))]
        let voice = Voice::in_memory(paths.state.join("sounds"));
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        let voice = Voice::new(
            paths.state.join("sounds"),
            Some(pacha_desk::sound::Reader::Custom(
                folder.0.join("no-player"),
            )),
        );
        let stage = Stage::new(&ctx, &paths, "0.0.0", instance, voice).unwrap();
        let mut live = Live {
            stage,
            ctx,
            window_stuck: false,
            panel_in_place: true,
            panel_off: [0.0; 4],
            panel_asked: None,
            panel_drawn: Vec::new(),
            density: 1.0,
            cursor: egui::CursorIcon::Default,
            keyboard_asked: false,
            next: Duration::MAX,
            asked: Arc::default(),
            at: 0.0,
            folder,
        };
        live.ctx.set_embed_viewports(false);
        let asked = live.asked.clone();
        live.ctx
            .set_repaint_observer(move |request| asked.lock().unwrap().push(request.delay));
        live.stage.texts = Texts::new("fr");
        live.stage.prefs.theme = Theme::Light;
        live.stage.system.prefers_dark = || None;
        live.stage.screen = Some(Screen {
            left: 0.0,
            top: 0.0,
            width: 1920.0,
            height: 1080.0,
        });
        live.stage.startup = Startup {
            home: live.folder.0.clone(),
            config_home: None,
            data_home: None,
            system: Vec::new(),
        };
        live.stage.trace = true;
        live.stage.areas = vec![Area {
            name: "DP-1".into(),
            left: 0.0,
            top: 0.0,
            width: 1920.0,
            height: 1080.0,
            primary: true,
        }];
        live.stage.cat.take_views();
        live.stage.cat.take_commands();
        live.notes();
        live
    }

    fn window(&self) -> egui::Rect {
        let stage = &self.stage;
        let playing = stage.game.as_ref().is_some_and(|game| !game.over);
        if playing && !self.window_stuck {
            let strip = terrain(&stage.areas).unwrap();
            return egui::Rect::from_min_size(
                egui::pos2(strip.left, strip.top),
                egui::vec2(strip.width, strip.height),
            );
        }
        let screen = &stage.areas[0];
        let size = stage.look.window();
        let corner = egui::pos2(
            screen.right() - stage.look.margin_right,
            screen.bottom() - stage.look.margin_bottom,
        );
        egui::Rect::from_min_size(corner - size, size)
    }

    pub(super) fn frame(&mut self, at: f64, cat: Vec<egui::Event>, panel: Vec<egui::Event>) {
        let settings = self.folder.0.join("claude").join("settings.json");
        assert_eq!(
            wiring(&settings, |_| true),
            Wiring::Absent,
            "with a Claude Code folder, « Brancher » would replace the installed program"
        );
        let before = self.at;
        assert!(at >= before, "time goes back from {before} s to {at} s");
        let window = self.window();
        self.stage.anchor = Some(window);
        let info = egui::ViewportInfo {
            native_pixels_per_point: Some(self.density),
            ..Default::default()
        };
        let input = egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, info)).collect(),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, window.size())),
            time: Some(at + EGUI_AHEAD),
            events: cat,
            ..Default::default()
        };
        let panel = Rc::new(Panel {
            at,
            found: self.panel_in_place.then_some(self.panel_off),
            events: RefCell::new(panel),
            asked: Cell::new(None),
            density: self.density,
            drawn: RefCell::new(Vec::new()),
        });
        let drawn = panel.clone();
        egui::Context::set_immediate_viewport_renderer(move |ctx, viewport| {
            drawn.draw(ctx, viewport);
        });
        let mut frame = eframe::Frame::_new_kittest();
        self.stage.epoch = Instant::now()
            .checked_sub(Duration::from_secs_f64(at))
            .unwrap();
        let mut output = self
            .ctx
            .run_ui(input, |ui| self.stage.frame_ui(ui, &mut frame));
        output.textures_delta.clear();
        let missed = panel.events.take();
        assert!(missed.is_empty(), "no panel at {at} s to take {missed:?}");
        self.panel_asked = panel.asked.get();
        self.panel_drawn = panel.drawn.take();
        self.cursor = output.platform_output.cursor_icon;
        self.next = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        self.keyboard_asked = output
            .viewport_output
            .get(&egui::ViewportId::from_hash_of(PANEL))
            .is_some_and(|panel| panel.commands.contains(&egui::ViewportCommand::Focus));
        self.at = at;
    }

    pub(super) fn on_cat(&self) -> egui::Pos2 {
        let look = self.stage.look;
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, look.window());
        let (x, y) = self.stage.actor.head();
        Spot::at_home(window, look.scale()).stand() + egui::vec2(x as f32, y as f32) * look.scale()
    }

    pub(super) fn dock(&mut self) {
        let area = &mut self.stage.areas[0];
        (area.left, area.top) = (49.0, 32.0);
        (area.width, area.height) = (1871.0, 1048.0);
    }

    pub(super) fn corner(&self) -> egui::Pos2 {
        self.stage.anchor.unwrap().min
    }

    pub(super) fn click_cat(&mut self, button: egui::PointerButton, spot: egui::Pos2, at: f64) {
        self.frame(at, press(button, spot, true), Vec::new());
        self.frame(at + 0.1, press(button, spot, false), Vec::new());
    }

    pub(super) fn later(&mut self, seconds: f64) {
        self.frame(self.at + seconds, Vec::new(), Vec::new());
    }

    pub(super) fn unveil(&mut self) {
        for _ in 0..20 {
            self.later(0.1);
            if self.stage.veil.is_none() && self.stage.panel_veil.is_none() {
                self.stage.born = Some(f64::NEG_INFINITY);
                self.later(0.0);
                self.later(0.0);
                return;
            }
        }
        panic!("still under a veil at {} s", self.at);
    }

    pub(super) fn told(&mut self, starts: &[&str]) -> Vec<String> {
        starting(self.notes(), starts)
    }

    pub(super) fn press_panel(&mut self, spot: egui::Pos2, pressed: bool) {
        let button = press(egui::PointerButton::Primary, spot, pressed);
        self.frame(self.at + 0.05, Vec::new(), button);
    }

    pub(super) fn touch(&mut self, label: &str, pressed: bool) {
        self.press_panel(self.control(label), pressed);
    }

    pub(super) fn click(&mut self, label: &str) -> Vec<String> {
        self.notes();
        self.touch(label, true);
        self.touch(label, false);
        self.told(&["gesture: "])
    }

    fn commands(&mut self) -> Vec<Value> {
        self.stage
            .cat
            .take_commands()
            .iter()
            .map(|command| serde_json::to_value(command).unwrap())
            .collect()
    }

    pub(super) fn answers(&mut self) -> Vec<String> {
        let commands = self.commands();
        let text = |command: &Value, key: &str| command[key].as_str().map(String::from);
        commands
            .iter()
            .map(|command| {
                let words = [text(command, "type"), text(command, "name")];
                words.into_iter().flatten().collect::<Vec<_>>().join(" ")
            })
            .collect()
    }

    pub(super) fn targets(&mut self) -> Vec<f64> {
        let commands = self.commands();
        let moves = commands.iter().filter(|command| command["type"] == "move");
        moves
            .map(|command| command["x"].as_f64().unwrap())
            .collect()
    }

    pub(super) fn views(&mut self) -> Vec<&'static str> {
        let views = self.stage.cat.take_views();
        views.iter().map(method).collect()
    }

    pub(super) fn step(&mut self) {
        self.stage.step(&self.ctx);
    }

    pub(super) fn asked_by_a_step(&mut self) -> Vec<Duration> {
        self.asked.lock().unwrap().clear();
        self.step();
        std::mem::take(&mut *self.asked.lock().unwrap())
    }

    pub(super) fn wake(&mut self) {
        let started = Instant::now();
        while !matches!(self.stage.cat.probe(), Probe::Running { alive: true, .. }) {
            assert!(started.elapsed().as_secs() < 5, "the brain does not start");
            self.step();
        }
    }

    pub(super) fn control(&self, label: &str) -> egui::Pos2 {
        let noted = &self.stage.noted;
        let (_, [x, y, width, height]) = noted
            .iter()
            .find(|(known, _)| known == label)
            .unwrap_or_else(|| panic!("no « {label} » among {noted:?}"));
        egui::Rect::from_min_size(
            egui::pos2(*x as f32, *y as f32),
            egui::vec2(*width as f32, *height as f32),
        )
        .center()
    }

    pub(super) fn laser(&self, from: (f32, f32)) -> Game {
        Game {
            terrain: terrain(&self.stage.areas).unwrap(),
            areas: self.stage.areas.clone(),
            origin: from.0,
            motion: Motion::still(from),
            wall: None,
            tilt: None,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: None,
            under: 0.0,
            taken_at: 0.0,
            moved_at: 0.0,
            falling: false,
            hand: egui::Pos2::ZERO,
            taken_by: egui::Pos2::ZERO,
            abandoned: false,
        }
    }

    pub(super) fn wool(&self, from: (f32, f32)) -> Yarn {
        let areas = self.stage.areas.clone();
        Yarn::offered(terrain(&areas).unwrap(), areas, from.0, from.1)
    }

    pub(super) fn rest(&mut self) {
        self.stage.game = None;
        self.stage.yarn = None;
    }

    pub(super) fn play(&mut self, from: (f32, f32)) {
        self.rest();
        self.stage.game = Some(self.laser(from));
    }

    pub(super) fn spin(&mut self, from: (f32, f32)) {
        self.rest();
        self.stage.yarn = Some(self.wool(from));
    }

    pub(super) fn name_a_session(&mut self) {
        self.stage.renaming = Some(Renaming {
            session: "s1".into(),
            draft: String::new(),
            fresh: false,
            held: false,
        });
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "the tests build the command where they give it"
    )]
    pub(super) fn order(&mut self, command: CatCommand, at: f64) {
        self.stage.apply_command(&command, at, &self.ctx);
    }

    pub(super) fn show(&mut self, output: Output) {
        self.stage.apply_view(output, &self.ctx);
    }

    #[expect(
        clippy::unused_self,
        reason = "the notes are those of this stage, the thread only keeps them"
    )]
    pub(super) fn notes(&mut self) -> Vec<String> {
        NOTES.take()
    }

    pub(super) fn motion(&self) -> Motion {
        let stage = &self.stage;
        let game = stage.game.as_ref().map(|game| game.motion);
        game.or(stage.yarn.as_ref().map(|yarn| yarn.motion))
            .unwrap()
    }

    pub(super) fn home_at(&self, x: f32) -> Home {
        let stage = &self.stage;
        home_after(
            &terrain(&stage.areas).unwrap(),
            &stage.areas,
            x,
            BESIDE * stage.look.scale(),
        )
        .unwrap()
    }

    fn saved_prefs(&self) -> Option<Value> {
        let file = self.folder.0.join("config").join("prefs.json");
        let text = std::fs::read_to_string(file).ok()?;
        Some(serde_json::from_str(&text).unwrap())
    }

    pub(super) fn saved_home(&self) -> Option<Home> {
        let saved = &self.saved_prefs()?["home"];
        Some(Home::from(&conductor::Home {
            screen: saved["screen"].as_str().map(String::from),
            fraction: saved["fraction"].as_f64()?,
        }))
    }

    pub(super) fn saved(&self, gesture: &str) -> bool {
        let told: Value = serde_json::from_str(gesture.trim_start_matches("gesture: ")).unwrap();
        let key = told["type"].as_str().unwrap();
        self.saved_prefs()
            .is_some_and(|prefs| prefs.get(key) == told.get("value"))
    }
}

fn method(output: &Output) -> &'static str {
    match output {
        Output::Create(_) => "create",
        Output::View(_) => "update",
        Output::ShowBubble(_) => "showBubble",
        Output::HideBubble(_) => "hideBubble",
        Output::StartPlay => "startPlay",
        Output::StartYarn => "startYarn",
        Output::ResetHome => "resetHome",
        Output::Settings(_) => "applySettings",
        Output::Prefs(_) => "applyPrefs",
        Output::Destroy => "destroy",
        Output::Cat(_) | Output::Stopped => panic!("not a view: {output:?}"),
    }
}

pub(super) fn starting(notes: Vec<String>, starts: &[&str]) -> Vec<String> {
    notes
        .into_iter()
        .filter(|line| starts.iter().any(|start| line.starts_with(start)))
        .collect()
}

pub(super) fn untimed(notes: Vec<String>) -> Vec<String> {
    notes
        .into_iter()
        .filter(|line| !line.starts_with("veil: "))
        .collect()
}

pub(super) fn after_its_time(line: &str) -> String {
    line.split_once(" s: ")
        .map_or(line, |(_, event)| event)
        .into()
}
