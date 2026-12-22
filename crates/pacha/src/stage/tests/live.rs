use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui;
use pacha_core::brain::{Board, Call, Creation, Output, Probe, WindowSettings};
use pacha_core::conductor::{self, ViewPrefs};
use pacha_core::director::{CatCommand, Ease, Pose};
use pacha_core::engine::{
    self, Badge, BadgeTone, BubbleKind, Choice, ChoiceAction, DecisionCard, Mood, QuotaView,
    SessionLine, SessionState, View,
};
use pacha_core::reader::{Line, RequestKind, Tone};
use pacha_core::time::Millis;
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::startup::Startup;
use pacha_puppet::builtin;
use pacha_puppet::skin::Model;
use pacha_puppet::texts::Texts;
use serde_json::Value;

use super::press;
use crate::floor::{Area, Home, home_after, terrain};
use crate::stage::board::Renaming;
use crate::stage::games::{Game, Yarn};
use crate::stage::motion::{MIDDLE, Motion};
use crate::stage::{NOTES, Stage, view_trace};
use crate::voice::Voice;

const PANEL: &str = "pacha-panel";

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
        if ids.this == egui::ViewportId::from_hash_of(PANEL) {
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
            ..Default::default()
        };
        let input = egui::RawInput {
            viewport_id: ids.this,
            viewports: std::iter::once((ids.this, info)).collect(),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, place.size())),
            time: Some(self.at),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| viewport_ui_cb(ui));
        output.textures_delta.clear();
    }
}

pub(super) struct Live {
    pub(super) stage: Stage,
    pub(super) ctx: egui::Context,
    pub(super) window_stuck: bool,
    pub(super) panel_in_place: bool,
    pub(super) panel_off: [f32; 4],
    pub(super) panel_asked: Option<egui::Rect>,
    pub(super) cursor: egui::CursorIcon,
    pub(super) keyboard_asked: bool,
    pub(super) next: Duration,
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
        let ctx = egui::Context::default();
        let model = Arc::new(Model::parse(builtin::RIG, builtin::MOVES).unwrap());
        #[cfg(all(unix, not(target_os = "macos")))]
        let voice = Voice::in_memory(paths.state.join("sounds"));
        #[cfg(not(all(unix, not(target_os = "macos"))))]
        let voice = Voice::new(
            paths.state.join("sounds"),
            Some(pacha_puppet::sound::Reader::Custom(
                folder.0.join("no-player"),
            )),
        );
        let stage = Stage::new(&ctx, &paths, "0.0.0", instance, model, voice).unwrap();
        let mut live = Live {
            stage,
            ctx,
            window_stuck: false,
            panel_in_place: true,
            panel_off: [0.0; 4],
            panel_asked: None,
            cursor: egui::CursorIcon::Default,
            keyboard_asked: false,
            next: Duration::MAX,
            at: 0.0,
            folder,
        };
        live.ctx.set_embed_viewports(false);
        live.stage.texts = Texts::new("fr");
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
        let size = stage.look.window(&stage.model);
        let corner = egui::pos2(
            screen.right() - stage.look.margin_right,
            screen.bottom() - stage.look.margin_bottom,
        );
        egui::Rect::from_min_size(corner - size, size)
    }

    pub(super) fn frame(&mut self, at: f64, cat: Vec<egui::Event>, panel: Vec<egui::Event>) {
        let window = self.window();
        self.stage.anchor = Some(window);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, window.size())),
            time: Some(at),
            events: cat,
            ..Default::default()
        };
        let panel = Rc::new(Panel {
            at,
            found: self.panel_in_place.then_some(self.panel_off),
            events: RefCell::new(panel),
            asked: Cell::new(None),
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
        self.cursor = output.platform_output.cursor_icon;
        self.next = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        self.keyboard_asked = output
            .viewport_output
            .get(&egui::ViewportId::from_hash_of(PANEL))
            .is_some_and(|panel| panel.commands.contains(&egui::ViewportCommand::Focus));
        self.at = at;
    }

    pub(super) fn on_cat(&self) -> egui::Pos2 {
        let pixmap = self.stage.pixmap.as_ref().unwrap();
        let (width, height) = (pixmap.width(), pixmap.height());
        let opaque = |x: u32, y: u32| pixmap.pixel(x, y).is_some_and(|pixel| pixel.alpha() == 255);
        let inside =
            |x: u32, y: u32| (0..9).all(|down| (0..9).all(|right| opaque(x + right, y + down)));
        let (x, y) = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .find(|&(x, y)| inside(x, y))
            .unwrap();
        egui::pos2(x as f32 + 4.5, y as f32 + 4.5)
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

    pub(super) fn answers(&mut self) -> Vec<String> {
        let commands = self.stage.cat.take_commands();
        let text = |command: &Value, key: &str| command[key].as_str().map(String::from);
        commands
            .iter()
            .map(|command| {
                let words = [text(command, "type"), text(command, "name")];
                words.into_iter().flatten().collect::<Vec<_>>().join(" ")
            })
            .collect()
    }

    pub(super) fn views(&mut self) -> Vec<&'static str> {
        let views = self.stage.cat.take_views();
        views.into_iter().map(|(method, _)| method).collect()
    }

    pub(super) fn step(&mut self) {
        self.stage.step(&self.ctx);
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
            right: false,
            dot: None,
            sent: 0.0,
            unsent: None,
            over: false,
            carried: None,
            falling: false,
            hand: egui::Pos2::ZERO,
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

    pub(super) fn order(&mut self, command: CatCommand, at: f64) {
        let command = serde_json::to_value(command).unwrap();
        self.stage.apply_command(&command, at, &self.ctx);
    }

    pub(super) fn show(&mut self, output: Output) {
        let (method, data) = call(output);
        self.stage.apply_view(method, &data, &self.ctx);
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
            MIDDLE * stage.look.scale(&stage.model),
            stage.look.window(&stage.model).x,
        )
        .unwrap()
    }

    fn saved_prefs(&self) -> Option<Value> {
        let file = self.folder.0.join("config").join("prefs.json");
        let text = std::fs::read_to_string(file).ok()?;
        Some(serde_json::from_str(&text).unwrap())
    }

    pub(super) fn saved_home(&self) -> Option<Home> {
        Home::from(&self.saved_prefs()?["home"])
    }

    pub(super) fn saved(&self, gesture: &str) -> bool {
        let told: Value = serde_json::from_str(gesture.trim_start_matches("gesture: ")).unwrap();
        let key = told["type"].as_str().unwrap();
        self.saved_prefs()
            .is_some_and(|prefs| prefs.get(key) == told.get("value"))
    }
}

fn call(output: Output) -> (&'static str, Value) {
    match output.into_call() {
        Call::View { method, data } => (method, data.unwrap_or(Value::Null)),
        other => panic!("not a view: {other:?}"),
    }
}

pub(super) fn traced(output: Output) -> Option<String> {
    let (method, data) = call(output);
    view_trace(method, &data)
}

pub(super) fn settings(height: f64, margin_right: f64, margin_bottom: f64) -> WindowSettings {
    WindowSettings {
        height,
        margin_right,
        margin_bottom,
    }
}

pub(super) fn prefs(coat: &str) -> ViewPrefs {
    ViewPrefs {
        coat: Some(coat.into()),
        pattern: None,
        sound: true,
        volume: 50.0,
        close_ms: None,
        language: "auto".into(),
        hooked: Some(true),
        outdated: false,
        discreet: false,
        language_shown: "fr".into(),
        language_system: "fr".into(),
    }
}

pub(super) fn creation(settings: WindowSettings, safe: bool, coat: &str) -> Creation {
    Creation {
        settings,
        safe,
        home: Some(conductor::Home {
            screen: None,
            fraction: 0.5,
        }),
        prefs: prefs(coat),
    }
}

pub(super) fn board() -> Board {
    Board {
        view: View {
            sessions: Vec::new(),
            badge: None,
            pose: engine::Pose::Peek,
            mood: Mood::Calm,
            quota: QuotaView {
                five_hour: None,
                seven_day: None,
            },
            quiet: false,
            discreet: false,
            sick: false,
        },
        health: "ok".into(),
    }
}

pub(super) fn bubble(id: u64) -> engine::Bubble {
    engine::Bubble {
        id,
        kind: BubbleKind::Done,
        session_id: Some("s1".into()),
        stage: 0,
        lines: vec!["shop".into()],
        mood: Mood::Happy,
        sticky: false,
        actions: true,
        hide_at: None,
        choices: None,
        decision: None,
    }
}

pub(super) fn message(id: u64) -> engine::Bubble {
    engine::Bubble {
        session_id: None,
        actions: false,
        ..bubble(id)
    }
}

pub(super) fn later_choice(id: u64) -> engine::Bubble {
    engine::Bubble {
        choices: Some(vec![Choice {
            label: "Plus tard".into(),
            action: ChoiceAction::HookupLater,
        }]),
        ..message(id)
    }
}

fn asked(
    kind: RequestKind,
    choices: Option<Vec<String>>,
    masked: bool,
    lines: usize,
) -> engine::Bubble {
    let line = |index: usize| Line {
        text: format!("line {index}"),
        tone: Tone::Plain,
    };
    engine::Bubble {
        decision: Some(DecisionCard {
            request_id: "r1".into(),
            kind,
            tool: "Bash".into(),
            name: "shop".into(),
            lines: (0..lines).map(line).collect(),
            choices,
            masked,
            truncated: false,
        }),
        ..bubble(7)
    }
}

pub(super) fn card(lines: usize) -> engine::Bubble {
    asked(RequestKind::Command, None, false, lines)
}

pub(super) fn masked_card() -> engine::Bubble {
    asked(RequestKind::Command, None, true, 1)
}

pub(super) fn question(labels: &[&str]) -> engine::Bubble {
    let labels = labels.iter().map(ToString::to_string).collect();
    asked(RequestKind::Question, Some(labels), false, 0)
}

pub(super) fn waiting_board() -> Board {
    let session = SessionLine {
        id: "s1".into(),
        pid: None,
        name: "shop".into(),
        nickname: None,
        folder: "/home/demo/shop".into(),
        state: SessionState::Permission,
        label: "attend ta permission".into(),
        since: Millis(0),
        since_text: "12 s".into(),
        seen: false,
        tracked: true,
        suspended: false,
        uncertain: false,
        detail: String::new(),
        background: 0,
        context_pct: None,
        rank: 0,
    };
    let mut board = board();
    board.view.sessions = vec![session];
    board.view.badge = Some(Badge {
        count: 1,
        tone: BadgeTone::Urgent,
    });
    board
}

pub(super) fn starting(notes: Vec<String>, starts: &[&str]) -> Vec<String> {
    notes
        .into_iter()
        .filter(|line| starts.iter().any(|start| line.starts_with(start)))
        .collect()
}

pub(super) fn sit(seconds: f64, ease: Ease) -> CatCommand {
    CatCommand::Pose {
        name: Pose::Sit,
        seconds,
        ease,
    }
}

pub(super) fn run(x: f64, y: f64, seconds: f64) -> CatCommand {
    CatCommand::Move { x, y, seconds }
}

pub(super) fn leap(x: f64, y: f64, seconds: f64, peak: f64) -> CatCommand {
    CatCommand::Leap {
        x,
        y,
        seconds,
        peak,
    }
}

pub(super) fn climb(y: f64, seconds: f64) -> CatCommand {
    CatCommand::Climb { y, seconds }
}

pub(super) fn played(x: f64) -> CatCommand {
    CatCommand::Played { catches: 2, x }
}

pub(super) fn ball(path: [[f64; 3]; 3]) -> CatCommand {
    CatCommand::Ball {
        path: path.to_vec(),
    }
}

pub(super) fn untimed(notes: Vec<String>) -> Vec<String> {
    notes
        .into_iter()
        .filter(|line| !line.starts_with("veil: "))
        .collect()
}
