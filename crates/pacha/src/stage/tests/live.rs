use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use pacha_core::brain::{Board, Call, Creation, Output, WindowSettings};
use pacha_core::conductor::{self, ViewPrefs};
use pacha_core::director::{CatCommand, Ease, Pose};
use pacha_core::engine::{self, BubbleKind, Mood, QuotaView, View};
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::startup::Startup;
use pacha_puppet::builtin;
use pacha_puppet::skin::Model;
use serde_json::Value;

use crate::floor::{Area, Home, home_after, terrain};
use crate::stage::board::Renaming;
use crate::stage::games::{Game, Yarn};
use crate::stage::motion::{MIDDLE, Motion};
use crate::stage::{NOTES, Stage, view_trace};
use crate::voice::Voice;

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

pub(super) struct Live {
    pub(super) stage: Stage,
    pub(super) ctx: egui::Context,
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
        std::fs::create_dir_all(&paths.state).unwrap();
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
        let mut live = Live { stage, ctx, folder };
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

    pub(super) fn saved_home(&self) -> Option<Home> {
        let file = self.folder.0.join("config").join("prefs.json");
        let text = std::fs::read_to_string(file).ok()?;
        let prefs: Value = serde_json::from_str(&text).unwrap();
        Home::from(&prefs["home"])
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
