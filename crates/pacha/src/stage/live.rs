use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui;
use pacha_core::brain::{Board, Call, Creation, Output, WindowSettings};
use pacha_core::conductor::{self, ViewPrefs};
use pacha_core::director::{Animation, CatCommand, Ease, Pose, Side, Sound};
use pacha_core::engine::{self, BubbleKind, Mood, QuotaView, View};
use pacha_desk::paths::{LOCK, Paths};
use pacha_desk::startup::Startup;
use pacha_puppet::anim::Player;
use pacha_puppet::builtin;
use pacha_puppet::skin::{self, Model};
use serde_json::Value;

use super::{Game, MIDDLE, Motion, NOTES, Renaming, Stage, Yarn, view_trace};
use crate::floor::{Area, Home, home_after, terrain};
use crate::voice::Voice;

const LOST: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        let folder = std::env::temp_dir().join(format!(
            "pacha-live-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Live {
    stage: Stage,
    ctx: egui::Context,
    folder: Folder,
}

impl Live {
    fn new() -> Live {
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
        let voice = Voice::new(paths.state.join("sounds"), None);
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

    fn laser(&self, from: (f32, f32)) -> Game {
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

    fn wool(&self, from: (f32, f32)) -> Yarn {
        let areas = self.stage.areas.clone();
        Yarn::offered(terrain(&areas).unwrap(), areas, from.0, from.1)
    }

    fn rest(&mut self) {
        self.stage.game = None;
        self.stage.yarn = None;
    }

    fn play(&mut self, from: (f32, f32)) {
        self.rest();
        self.stage.game = Some(self.laser(from));
    }

    fn spin(&mut self, from: (f32, f32)) {
        self.rest();
        self.stage.yarn = Some(self.wool(from));
    }

    fn name_a_session(&mut self) {
        self.stage.renaming = Some(Renaming {
            session: "s1".into(),
            draft: String::new(),
            fresh: false,
            held: false,
        });
    }

    fn order(&mut self, command: CatCommand, at: f64) {
        let command = serde_json::to_value(command).unwrap();
        self.stage.apply_command(&command, at, &self.ctx);
    }

    fn show(&mut self, output: Output) {
        let (method, data) = call(output);
        self.stage.apply_view(method, &data, &self.ctx);
    }

    #[expect(
        clippy::unused_self,
        reason = "the notes are those of this stage, the thread only keeps them"
    )]
    fn notes(&mut self) -> Vec<String> {
        NOTES.take()
    }

    fn motion(&self) -> Motion {
        let stage = &self.stage;
        let game = stage.game.as_ref().map(|game| game.motion);
        game.or(stage.yarn.as_ref().map(|yarn| yarn.motion))
            .unwrap()
    }

    fn home_at(&self, x: f32) -> Home {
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
}

fn call(output: Output) -> (&'static str, Value) {
    match output.into_call() {
        Call::View { method, data } => (method, data.unwrap_or(Value::Null)),
        other => panic!("not a view: {other:?}"),
    }
}

fn traced(output: Output) -> Option<String> {
    let (method, data) = call(output);
    view_trace(method, &data)
}

fn settings(height: f64) -> WindowSettings {
    WindowSettings {
        height,
        margin_right: 48.0,
        margin_bottom: 0.0,
    }
}

fn prefs() -> ViewPrefs {
    ViewPrefs {
        coat: Some("siamese".into()),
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

fn creation() -> Creation {
    Creation {
        settings: settings(130.0),
        safe: false,
        home: Some(conductor::Home {
            screen: None,
            fraction: 0.5,
        }),
        prefs: prefs(),
    }
}

fn board() -> Board {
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

fn bubble(id: u64) -> engine::Bubble {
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

fn sit(seconds: f64, ease: Ease) -> CatCommand {
    CatCommand::Pose {
        name: Pose::Sit,
        seconds,
        ease,
    }
}

fn run(x: f64, y: f64, seconds: f64) -> CatCommand {
    CatCommand::Move { x, y, seconds }
}

fn leap(x: f64, y: f64, seconds: f64, peak: f64) -> CatCommand {
    CatCommand::Leap {
        x,
        y,
        seconds,
        peak,
    }
}

fn climb(y: f64, seconds: f64) -> CatCommand {
    CatCommand::Climb { y, seconds }
}

fn played(x: f64) -> CatCommand {
    CatCommand::Played { catches: 2, x }
}

fn ball(middle: [f64; 3]) -> CatCommand {
    CatCommand::Ball {
        path: vec![[0.0, 10.0, 0.0], middle, [200.0, 30.0, 0.0]],
    }
}

fn untimed(notes: Vec<String>) -> Vec<String> {
    notes
        .into_iter()
        .filter(|line| !line.starts_with("veil: "))
        .collect()
}

#[test]
fn every_output_leaves_the_same_trace_line() {
    assert_eq!(traced(Output::View(board())), None);
    for (output, line) in [
        (Output::StartPlay, "view: startPlay null"),
        (Output::StartYarn, "view: startYarn null"),
        (Output::ResetHome, "view: resetHome null"),
        (Output::Destroy, "view: destroy null"),
        (Output::HideBubble(7), "view: hideBubble 7"),
        (
            Output::Settings(settings(130.0)),
            r#"view: applySettings {"height":130,"marginRight":48,"marginBottom":0}"#,
        ),
        (
            Output::Prefs(prefs()),
            r#"view: applyPrefs {"coat":"siamese","pattern":null,"sound":true,"volume":50,"closeMs":null,"language":"auto","hooked":true,"outdated":false,"discreet":false,"languageShown":"fr","#,
        ),
        (
            Output::Create(creation()),
            r#"view: create {"settings":{"height":130,"marginRight":48,"marginBottom":0},"safe":false,"home":{"screen":null,"fraction":0.5},"prefs":{"coat":"siamese","pattern":null,"sound""#,
        ),
        (
            Output::ShowBubble(bubble(7)),
            r#"view: showBubble {"type":"bubble","id":7,"kind":"done","sessionId":"s1","stage":0,"lines":["shop"],"mood":"happy","sticky":false,"actions":true,"hideAt":null,"choices":null,"dec"#,
        ),
    ] {
        assert_eq!(traced(output).as_deref(), Some(line));
    }
}

fn runs_and_leaps_without_a_number(live: &mut Live, start: fn(&mut Live, (f32, f32)), who: &str) {
    for lost in LOST {
        start(live, (400.0, 0.0));
        live.order(run(lost, lost, lost), 1.0);
        assert_eq!(live.motion().at(1.0), (400.0, 0.0), "{lost}");
        live.order(leap(600.0, -5.0, 0.5, lost), 1.0);
        let motion = live.motion();
        assert_eq!(motion.to, (600.0, 0.0), "{lost}");
        assert_eq!((motion.peak, motion.seconds), (0.0, 0.5), "{lost}");
        assert_eq!(
            live.notes(),
            [
                format!("{who}: runs from (400, 0) to (400, 0) in 0.00 s"),
                format!("{who}: leaps from (400, 0) to (600, 0) in 0.50 s"),
            ],
            "{lost}"
        );
    }
}

#[test]
fn a_run_without_a_number_stays_on_the_spot() {
    let mut live = Live::new();
    runs_and_leaps_without_a_number(&mut live, Live::play, "game");
}

#[test]
fn a_climb_without_a_height_keeps_its_own() {
    let mut live = Live::new();
    for start in [Live::play, Live::spin] {
        for (y, height) in LOST
            .map(|lost| (lost, 120.0))
            .into_iter()
            .chain([(-3.0, 0.0)])
        {
            start(&mut live, (400.0, 120.0));
            live.order(climb(y, 0.3), 1.0);
            let notes = live.notes();
            assert_eq!(live.motion().to, (400.0, height), "{y}, {notes:?}");
        }
    }
}

#[test]
fn the_yarn_run_follows_the_same_numbers() {
    let mut live = Live::new();
    runs_and_leaps_without_a_number(&mut live, Live::spin, "yarn");
    for command in [
        run(500.0, 0.0, 0.5),
        leap(500.0, 0.0, 0.5, 40.0),
        climb(80.0, 0.5),
        ball([100.0, 20.0, 0.0]),
    ] {
        live.spin((400.0, 0.0));
        live.stage.dirty = false;
        live.order(command.clone(), 1.0);
        assert!(!live.stage.dirty, "{command:?}, only the window moves");
        live.play((400.0, 0.0));
        live.order(command.clone(), 1.0);
        assert!(live.stage.dirty, "{command:?}, inside the play strip");
    }
}

#[test]
fn a_ball_path_drops_the_points_without_a_number() {
    let mut live = Live::new();
    for lost in [
        [f64::NAN, 20.0, 0.0],
        [100.0, f64::NAN, 0.0],
        [100.0, 90.0, f64::NAN],
    ] {
        live.spin((400.0, 0.0));
        live.order(ball(lost), 1.0);
        let ball = live.stage.yarn.as_ref().unwrap().ball.as_ref().unwrap();
        assert_eq!(ball.at(1.1), (20.0, 0.0), "{lost:?}");
        assert_eq!(ball.at(1.2), (30.0, 0.0), "{lost:?}");
        assert_eq!(live.notes(), ["ball: rolls for 0.20 s"], "{lost:?}");
    }
}

#[test]
fn a_pose_without_a_time_takes_a_quarter_second() {
    let mut live = Live::new();
    for lost in LOST {
        live.stage.safe = false;
        live.order(sit(lost, Ease::Inout), 1.0);
        assert!(live.stage.player.moving(1.2), "{lost}");
        assert!(!live.stage.player.moving(1.3), "{lost}");
        live.stage.safe = true;
        live.order(sit(lost, Ease::Inout), 1.0);
        assert!(!live.stage.player.moving(1.0), "{lost}, safe mode");
    }
}

#[test]
fn an_accepted_game_starts_and_a_refused_one_is_forgotten() {
    let mut live = Live::new();
    live.stage.offered = Some(live.laser((400.0, 0.0)));
    live.stage.menu = true;
    live.order(CatCommand::Playing, 1.0);
    assert!(live.stage.game.is_some() && live.stage.offered.is_none());
    assert!(!live.stage.menu);
    assert_eq!(untimed(live.notes()), ["game: started"]);
    live.stage.offered = Some(live.laser((400.0, 0.0)));
    live.stage.step(&live.ctx);
    assert!(live.stage.offered.is_none());
    assert!(
        live.notes()
            .contains(&"game: the brain did not take the game".to_string())
    );

    live.rest();
    live.stage.yarn_offered = Some(live.wool((400.0, 0.0)));
    live.stage.menu = true;
    live.order(CatCommand::YarnPlaying, 1.0);
    assert!(live.stage.yarn.is_some() && live.stage.yarn_offered.is_none());
    assert!(!live.stage.menu);
    assert_eq!(live.notes(), ["yarn: started"]);
    live.stage.yarn_offered = Some(live.wool((400.0, 0.0)));
    live.stage.step(&live.ctx);
    assert!(live.stage.yarn_offered.is_none());
    assert!(
        live.notes()
            .contains(&"yarn: the brain did not take the game".to_string())
    );
}

#[test]
fn the_end_of_a_run_remembers_the_new_place() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.order(run(900.0, 0.0, 0.0), 1.0);
    live.notes();
    live.order(played(900.0), 1.0);
    assert_eq!(live.stage.home, Some(live.home_at(900.0)));
    assert!(live.stage.game.as_ref().is_some_and(|game| game.over));
    assert_eq!(
        untimed(live.notes()),
        ["game: over, 2 catch(es), cat at 900"]
    );

    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.order(played(400.0), 1.0);
    assert_eq!(live.stage.home, None);
    assert!(live.stage.game.as_ref().is_some_and(|game| game.over));
    assert_eq!(
        untimed(live.notes()),
        ["game: over, 2 catch(es), cat at 400 (it did not move)"]
    );
}

#[test]
fn the_wall_turns_the_cat_and_the_trace_says_so() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    let mut lean = |side: Option<Side>, at: f64, wall: Option<bool>, lines: [&str; 2]| {
        live.order(CatCommand::Wall { side }, at);
        assert_eq!(live.stage.game.as_ref().unwrap().wall, wall, "{side:?}");
        assert_eq!(live.notes(), lines, "{side:?}");
    };
    let (right, left) = (Some(Side::Right), Some(Side::Left));
    let against = "game: turns against the wall in 0.20 s";
    let upright = "game: turns onto its feet in 0.25 s";
    lean(right, 1.0, Some(true), [r#"game: wall "right""#, against]);
    lean(None, 2.0, None, ["game: wall null", upright]);
    lean(left, 3.0, Some(false), [r#"game: wall "left""#, against]);
}

#[test]
fn a_size_change_waits_for_the_end_of_the_run() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.stage.placed_for = Some("DP-1".into());
    live.show(Output::Settings(settings(200.0)));
    assert_eq!(live.stage.look.height, 200.0);
    assert_eq!(live.stage.placed_for, None);
    assert_eq!(live.stage.veil, None, "the play strip keeps its size");

    let mut live = Live::new();
    live.show(Output::Settings(settings(200.0)));
    let size = live.stage.look.window(&live.stage.model);
    assert_eq!(
        live.stage.veil.as_ref().map(|veil| veil.size),
        Some((size.x, size.y))
    );
}

#[test]
fn a_new_bubble_closes_the_board_unless_a_name_is_typed() {
    let mut live = Live::new();
    live.stage.menu = true;
    live.stage.bubble_hover = true;
    live.show(Output::ShowBubble(bubble(7)));
    assert!(!live.stage.menu);
    assert!(!live.stage.bubble_hover);

    live.stage.menu = true;
    live.stage.bubble_hover = true;
    live.name_a_session();
    live.show(Output::ShowBubble(bubble(8)));
    assert!(live.stage.menu);
    assert!(!live.stage.bubble_hover);
}

#[test]
fn only_the_bubble_shown_can_be_hidden() {
    let mut live = Live::new();
    live.show(Output::ShowBubble(bubble(7)));
    live.show(Output::HideBubble(6));
    assert_eq!(live.stage.bubble.as_ref().map(|shown| shown.id), Some(7));
    live.show(Output::HideBubble(7));
    assert!(live.stage.bubble.is_none());
}

#[derive(Debug, Clone, Copy)]
enum Scene {
    Rest,
    Laser,
    Wool,
}

fn told(command: &CatCommand, scene: Scene) -> &'static [&'static str] {
    use Scene::{Laser, Rest, Wool};
    match (command, scene) {
        (CatCommand::Pose { .. }, _) => &["cat: pose sit at 1.0 s"],
        (CatCommand::Play { .. }, _) => &["cat: play run at 1.0 s"],
        (CatCommand::Stop { .. }, _) => &["cat: stop talk at 1.0 s"],
        (CatCommand::Sound { name: Sound::Purr }, _) => &["sound: purr"],
        (CatCommand::Sound { .. }, _) => &["sound: mrrp"],
        (CatCommand::Face { right: true }, Wool) => &["yarn: faces right at 1.000 s"],
        (CatCommand::Face { right: false }, Wool) => &["yarn: faces left at 1.000 s"],
        (CatCommand::Wall { .. }, Laser) => &[
            r#"game: wall "right""#,
            "game: turns against the wall in 0.20 s",
        ],
        (CatCommand::Move { .. }, Laser) => &["game: runs from (400, 0) to (500, 0) in 0.50 s"],
        (CatCommand::Move { .. }, Wool) => &["yarn: runs from (400, 0) to (500, 0) in 0.50 s"],
        (CatCommand::Leap { .. }, Laser) => &["game: leaps from (400, 0) to (500, 0) in 0.50 s"],
        (CatCommand::Leap { .. }, Wool) => &["yarn: leaps from (400, 0) to (500, 0) in 0.50 s"],
        (CatCommand::Climb { .. }, Laser) => &["game: climbs from (400, 0) to (400, 80) in 0.50 s"],
        (CatCommand::Climb { .. }, Wool) => &["yarn: climbs from (400, 0) to (400, 80) in 0.50 s"],
        (CatCommand::Played { .. }, Laser) => {
            &["game: over, 2 catch(es), cat at 400 (it did not move)"]
        }
        (CatCommand::YarnPlayed { .. }, Wool) => &["yarn: over, cat at 400"],
        (CatCommand::Ball { .. }, Wool) => &["ball: rolls for 0.20 s"],
        (CatCommand::Hush | CatCommand::Playing | CatCommand::YarnPlaying, _)
        | (
            CatCommand::Face { .. } | CatCommand::YarnPlayed { .. } | CatCommand::Ball { .. },
            Rest | Laser,
        )
        | (CatCommand::Wall { .. } | CatCommand::Played { .. }, Rest | Wool)
        | (CatCommand::Move { .. } | CatCommand::Leap { .. } | CatCommand::Climb { .. }, Rest) => {
            &[]
        }
    }
}

#[test]
fn every_command_leaves_the_same_trace_line() {
    let commands = [
        sit(0.2, Ease::Inout),
        CatCommand::Play {
            name: Animation::Run,
        },
        CatCommand::Stop {
            name: Animation::Talk,
        },
        CatCommand::Sound { name: Sound::Purr },
        CatCommand::Sound { name: Sound::Mrrp },
        CatCommand::Hush,
        CatCommand::Playing,
        CatCommand::YarnPlaying,
        CatCommand::Face { right: true },
        CatCommand::Face { right: false },
        CatCommand::Wall {
            side: Some(Side::Right),
        },
        run(500.0, 0.0, 0.5),
        leap(500.0, 0.0, 0.5, 40.0),
        climb(80.0, 0.5),
        played(400.0),
        CatCommand::YarnPlayed { x: 400.0 },
        ball([100.0, 20.0, 0.0]),
    ];
    let mut live = Live::new();
    for scene in [Scene::Rest, Scene::Laser, Scene::Wool] {
        for command in &commands {
            match scene {
                Scene::Rest => live.rest(),
                Scene::Laser => live.play((400.0, 0.0)),
                Scene::Wool => live.spin((400.0, 0.0)),
            }
            live.order(command.clone(), 1.0);
            let mut lines = untimed(live.notes());
            for line in &mut lines {
                if line.starts_with("sound: mrrp") {
                    line.truncate("sound: mrrp".len());
                }
            }
            assert_eq!(lines, told(command, scene), "{command:?}, {scene:?}");
        }
    }

    live.rest();
    for (safe, end) in [(false, ""), (true, " (safe mode: refused)")] {
        live.stage.safe = safe;
        live.show(Output::StartPlay);
        live.show(Output::StartYarn);
        assert_eq!(
            live.notes(),
            [
                "view: startPlay null".to_string(),
                format!("game: requested{end}"),
                "view: startYarn null".to_string(),
                format!("yarn: requested{end}"),
            ]
        );
        assert_eq!(live.stage.play_wanted, !safe);
        assert_eq!(live.stage.yarn_wanted, !safe);
    }
}

#[test]
fn every_ease_of_the_brain_is_an_ease_of_the_puppet() {
    let mut live = Live::new();
    let mut lying = Player::new(live.stage.model.clone());
    assert!(lying.set_pose("loaf", 0.0, 0.0, skin::Ease::Lin));
    let halfway = [
        (Ease::Inout, skin::Ease::InOut),
        (Ease::Back, skin::Ease::Back),
        (Ease::Out, skin::Ease::Out),
    ]
    .map(|(ease, drawn)| {
        live.stage.player = lying.clone();
        live.order(sit(1.0, ease), 1.0);
        let mut player = lying.clone();
        assert!(player.set_pose("sit", 1.0, 1.0, drawn));
        let values = live.stage.player.values(1.5);
        assert_eq!(values, player.values(1.5), "{ease:?}");
        values
    });
    assert_ne!(halfway[0], halfway[1]);
    assert_ne!(halfway[1], halfway[2]);
    assert_ne!(halfway[0], halfway[2]);
}

#[test]
fn the_end_of_a_yarn_game_remembers_the_new_place() {
    let mut live = Live::new();
    live.spin((400.0, 0.0));
    live.stage.placed_for = Some("DP-1".into());
    live.order(run(900.0, 0.0, 0.0), 1.0);
    live.notes();
    live.order(CatCommand::YarnPlayed { x: 900.0 }, 1.0);
    assert!(live.stage.yarn.is_none());
    assert_eq!(live.stage.placed_for, None);
    assert_eq!(live.stage.home, Some(live.home_at(900.0)));
    assert_eq!(live.notes(), ["yarn: over, cat at 900"]);

    let mut live = Live::new();
    live.spin((400.0, 0.0));
    live.order(CatCommand::YarnPlayed { x: 400.0 }, 1.0);
    assert_eq!(live.stage.home, None);
    assert_eq!(live.notes(), ["yarn: over, cat at 400"]);
}
