use eframe::egui;
use pacha_core::brain::Output;
use pacha_core::director::{Animation, CatCommand, Ease, Side, Sound};
use pacha_puppet::anim::Player;
use pacha_puppet::skin;

use super::live::{Live, untimed};
use super::samples::{
    ball, board, bubble, climb, creation, leap, played, prefs, run, settings, sit,
};
use crate::floor::Home;
use crate::stage::motion::Motion;
use crate::stage::view_trace;
use crate::stage::window::Look;
use crate::yarn::BallView;

const LOST: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
const ROLL: [[f64; 3]; 3] = [[0.0, 10.0, 0.0], [100.0, 20.0, 30.0], [200.0, 30.0, 60.0]];

#[test]
fn every_output_leaves_the_same_trace_line() {
    assert_eq!(view_trace(&Output::View(board())), None);
    assert_eq!(
        view_trace(&Output::Cat(CatCommand::Wall { side: None })),
        None
    );
    assert_eq!(view_trace(&Output::Stopped), None);
    for (output, line) in [
        (Output::StartPlay, "view: startPlay null"),
        (Output::StartYarn, "view: startYarn null"),
        (Output::ResetHome, "view: resetHome null"),
        (Output::Destroy, "view: destroy null"),
        (Output::HideBubble(7), "view: hideBubble 7"),
        (
            Output::Settings(settings(130.0, 48.0, 0.0)),
            r#"view: applySettings {"height":130,"marginRight":48,"marginBottom":0}"#,
        ),
        (
            Output::Prefs(prefs("siamese")),
            r#"view: applyPrefs {"coat":"siamese","pattern":null,"sound":true,"volume":50,"closeMs":null,"language":"auto","hooked":true,"outdated":false,"discreet":false,"languageShown":"fr","#,
        ),
        (
            Output::Create(creation(settings(130.0, 48.0, 0.0), false, "siamese")),
            r#"view: create {"settings":{"height":130,"marginRight":48,"marginBottom":0},"safe":false,"home":{"screen":null,"fraction":0.5},"prefs":{"coat":"siamese","pattern":null,"sound""#,
        ),
        (
            Output::ShowBubble(bubble(7)),
            r#"view: showBubble {"type":"bubble","id":7,"kind":"done","sessionId":"s1","stage":0,"lines":["shop"],"mood":"happy","sticky":false,"actions":true,"hideAt":null,"choices":null,"dec"#,
        ),
    ] {
        assert_eq!(view_trace(&output).as_deref(), Some(line));
    }

    let mut live = Live::new();
    let sent = creation(settings(200.0, 30.0, 7.0), true, "ginger");
    live.show(Output::Create(sent));
    let home = Home {
        screen: None,
        fraction: 0.5,
    };
    assert!(live.stage.safe);
    assert_eq!(live.stage.home, Some(home));
    assert_eq!(live.stage.prefs.coat, "ginger");
    assert_eq!(live.stage.look.height, 200.0);
    live.stage.placed_for = Some("DP-1".into());
    live.show(Output::ResetHome);
    assert_eq!(live.stage.home, None);
    assert_eq!(live.stage.placed_for, None);
    assert!(!live.stage.quit);
    live.show(Output::Destroy);
    assert!(live.stage.quit);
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

fn runs_and_leaps_with_their_numbers(live: &mut Live, start: fn(&mut Live, (f32, f32))) {
    let lost = f64::NAN;
    for (command, to, peak, seconds) in [
        (run(500.0, 80.0, 0.5), (500.0, 80.0), 0.0, 0.5),
        (run(500.0, lost, 0.5), (500.0, 0.0), 0.0, 0.5),
        (run(500.0, -5.0, -0.5), (500.0, 0.0), 0.0, 0.0),
        (leap(500.0, 80.0, 0.5, 40.0), (500.0, 80.0), 40.0, 0.5),
        (leap(lost, lost, lost, 40.0), (400.0, 0.0), 40.0, 0.0),
        (leap(500.0, 80.0, 0.5, -40.0), (500.0, 80.0), 0.0, 0.5),
    ] {
        start(live, (400.0, 120.0));
        live.order(command.clone(), 1.0);
        let motion = Motion {
            from: (400.0, 120.0),
            to,
            peak,
            start: 1.0,
            seconds,
            fall: false,
        };
        assert_eq!(live.motion(), motion, "{command:?}");
    }
}

#[test]
fn a_run_without_a_number_stays_on_the_spot() {
    let mut live = Live::new();
    runs_and_leaps_without_a_number(&mut live, Live::play, "game");
    runs_and_leaps_with_their_numbers(&mut live, Live::play);
}

#[test]
fn a_negative_zero_is_obeyed_as_zero() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.order(run(-0.0, -0.0, -0.0), 1.0);
    assert_eq!(
        live.notes(),
        ["game: runs from (400, 0) to (0, 0) in 0.00 s"]
    );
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
    runs_and_leaps_with_their_numbers(&mut live, Live::spin);
    for command in [
        run(500.0, 0.0, 0.5),
        leap(500.0, 0.0, 0.5, 40.0),
        climb(80.0, 0.5),
        ball(ROLL),
    ] {
        live.spin((400.0, 0.0));
        live.stage.dirty = false;
        live.order(command.clone(), 1.0);
        assert!(!live.stage.dirty, "{command:?}, only the window moves");
        live.play((400.0, 0.0));
        live.order(command.clone(), 1.0);
        assert!(live.stage.dirty, "{command:?}, inside the play strip");
    }
    for command in [sit(0.2, Ease::Inout), CatCommand::Face { right: true }] {
        live.spin((400.0, 0.0));
        live.stage.dirty = false;
        live.order(command.clone(), 1.0);
        assert!(live.stage.dirty, "{command:?}, the drawing changes");
    }
}

#[test]
fn a_ball_path_drops_the_points_without_a_number() {
    let mut live = Live::new();
    for (point, end, seconds) in [
        (1, (30.0, 60.0), "0.20"),
        (2, (20.0, 30.0), "0.10"),
        (0, (30.0, 60.0), "0.20"),
    ] {
        for number in 0..3 {
            let mut path = ROLL;
            path[point][number] = f64::NAN;
            live.spin((400.0, 0.0));
            live.order(ball(path), 1.0);
            let rolling = live.stage.yarn.as_ref().unwrap().ball.as_ref().unwrap();
            assert_eq!(rolling.at(1.1), (20.0, 30.0), "{path:?}");
            assert_eq!(rolling.at(1.2), end, "{path:?}");
            let told = [format!("ball: rolls for {seconds} s")];
            assert_eq!(live.notes(), told, "{path:?}");
        }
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
    let veil = live.stage.veil.as_ref().map(|veil| veil.size);
    assert_eq!(veil, Some((1920.0, 1080.0)), "playing: the whole strip");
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
    live.stage.ball_angle = 2.0;
    live.stage.ball_mark = Some(3.0);
    live.stage.ball_view = Some(BallView {
        window: egui::pos2(100.0, 200.0),
        offset: egui::vec2(3.0, 4.0),
    });
    live.order(CatCommand::YarnPlaying, 1.0);
    assert_eq!(live.stage.ball_angle, 0.0, "yarnPlaying: a ball at rest");
    assert_eq!(live.stage.ball_mark, None, "yarnPlaying: a ball at rest");
    assert_eq!(live.stage.ball_view, None, "yarnPlaying: a ball at rest");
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
    let right = Some(Side::Right);
    live.order(CatCommand::Wall { side: right }, 1.0);
    live.stage.offered = Some(live.laser((400.0, 0.0)));
    let game = live.stage.game.as_mut().unwrap();
    game.dot = Some(egui::pos2(100.0, 200.0));
    assert!(game.wall.is_some() && game.tilt.is_some());
    live.notes();
    live.order(played(700.0), 1.0);
    let game = live.stage.game.as_ref().unwrap();
    assert_eq!(game.wall, None, "played: off the wall");
    assert_eq!(game.tilt, None, "played: on its feet");
    assert_eq!(game.dot, None, "played: no dot left");
    assert!(live.stage.offered.is_none(), "played: nothing offered");
    let size = live.stage.look.window(&live.stage.model);
    let veil = live.stage.veil.as_ref().map(|veil| veil.size);
    assert_eq!(veil, Some((size.x, size.y)), "played: the small window");
    assert_eq!(live.stage.home, Some(live.home_at(900.0)));
    assert_eq!(live.saved_home(), Some(live.home_at(900.0)));
    assert!(live.stage.game.as_ref().is_some_and(|game| game.over));
    assert_eq!(
        untimed(live.notes()),
        ["game: over, 2 catch(es), cat at 900"]
    );

    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.order(played(700.0), 1.0);
    assert_eq!(live.stage.home, None);
    assert_eq!(live.saved_home(), None);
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
fn a_run_that_is_over_obeys_no_more() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.order(leap(600.0, 300.0, 1.0, 400.0), 1.0);
    let height = live.motion().at(1.5).1;
    assert!(height > 100.0, "in the air: {height}");
    live.order(played(500.0), 1.5);
    let ground = Motion::still((500.0, 0.0));
    assert_eq!(live.motion(), ground, "put on the ground");
    live.notes();
    let wall = CatCommand::Wall {
        side: Some(Side::Right),
    };
    for command in [run(900.0, 0.0, 0.5), wall, played(500.0)] {
        live.order(command.clone(), 1.6);
        assert_eq!(live.motion(), ground, "{command:?} after the end");
        let game = live.stage.game.as_ref().unwrap();
        assert_eq!((game.wall, game.tilt), (None, None), "{command:?}");
        assert_eq!(live.notes(), [""; 0], "{command:?} after the end");
    }
}

#[test]
fn a_size_change_waits_for_the_end_of_the_run() {
    let mut live = Live::new();
    live.play((400.0, 0.0));
    live.stage.placed_for = Some("DP-1".into());
    live.show(Output::Settings(settings(200.0, 30.0, 7.0)));
    let look = Look {
        height: 200.0,
        margin_right: 30.0,
        margin_bottom: 7.0,
    };
    assert_eq!(live.stage.look, look);
    assert_eq!(live.stage.placed_for, None);
    assert_eq!(live.stage.veil, None, "the play strip keeps its size");

    let mut live = Live::new();
    live.show(Output::Settings(settings(200.0, 30.0, 7.0)));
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
#[cfg(all(unix, not(target_os = "macos")))]
fn the_clicks_follow_the_cat_of_a_yarn_game_at_once() {
    let pose = sit(0.2, Ease::Inout);
    let turn = CatCommand::Face { right: true };
    for yarn in [true, false] {
        for command in [&pose, &turn] {
            let mut live = Live::new();
            if yarn {
                live.spin((400.0, 0.0));
            } else {
                live.play((400.0, 0.0));
            }
            live.stage.shape_at = 5.0;
            live.order(command.clone(), 6.0);
            let wanted = if yarn { f64::NEG_INFINITY } else { 5.0 };
            assert_eq!(live.stage.shape_at, wanted, "{command:?}, yarn {yarn}");
        }
    }
}

fn commands_act_beside_their_trace(live: &mut Live) {
    live.play((400.0, 0.0));
    for right in [true, false] {
        let command = CatCommand::Face { right };
        live.order(command.clone(), 1.0);
        let turned = live.stage.game.as_ref().map(|game| game.right);
        assert_eq!(turned, Some(right), "{command:?}, laser");
    }
    live.spin((400.0, 0.0));
    for right in [true, false] {
        let command = CatCommand::Face { right };
        live.order(command.clone(), 1.0);
        let turned = live.stage.yarn.as_ref().map(|yarn| yarn.right);
        assert_eq!(turned, Some(right), "{command:?}, yarn");
    }

    live.stage.player = Player::new(live.stage.model.clone());
    let name = Animation::Run;
    for safe in [true, false] {
        live.stage.safe = safe;
        let command = CatCommand::Play { name };
        live.order(command.clone(), 1.0);
        assert_eq!(
            live.stage.player.is_playing("run"),
            !safe,
            "{command:?}, safe mode {safe}"
        );
    }
    let command = CatCommand::Stop { name };
    live.order(command.clone(), 1.0);
    assert!(!live.stage.player.is_playing("run"), "{command:?}");

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut live = Live::new();
        let purr = CatCommand::Sound { name: Sound::Purr };
        live.order(purr.clone(), 1.0);
        assert_eq!(live.stage.voice.status(), (0, true, true), "{purr:?}");
        let command = CatCommand::Hush;
        live.order(command.clone(), 1.0);
        assert_eq!(live.stage.voice.status(), (0, true, false), "{command:?}");
        let mrrp = CatCommand::Sound { name: Sound::Mrrp };
        live.order(mrrp.clone(), 1.0);
        assert_eq!(
            live.stage.voice.heard(),
            ["purr", "mrrp"],
            "{mrrp:?} after {purr:?}"
        );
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
        ball(ROLL),
    ];
    let in_memory = cfg!(all(unix, not(target_os = "macos")));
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
                if !in_memory && line.starts_with("sound: mrrp") {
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
    commands_act_beside_their_trace(&mut live);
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
    live.order(CatCommand::YarnPlayed { x: 700.0 }, 1.0);
    assert!(live.stage.yarn.is_none());
    assert_eq!(live.stage.placed_for, None);
    assert_eq!(live.stage.home, Some(live.home_at(900.0)));
    assert_eq!(live.saved_home(), Some(live.home_at(900.0)));
    assert_eq!(live.notes(), ["yarn: over, cat at 900"]);

    let mut live = Live::new();
    live.spin((400.0, 0.0));
    live.stage.placed_for = Some("DP-1".into());
    live.order(CatCommand::YarnPlayed { x: 700.0 }, 1.0);
    assert_eq!(live.stage.placed_for, None, "it did not move");
    assert_eq!(live.stage.home, None);
    assert_eq!(live.saved_home(), None);
    assert_eq!(live.notes(), ["yarn: over, cat at 400"]);

    live.stage.yarn_offered = Some(live.wool((400.0, 0.0)));
    live.order(CatCommand::YarnPlayed { x: 400.0 }, 1.0);
    let offered = live.stage.yarn_offered.is_some();
    assert!(!offered, "an offer that ends before it starts");
    assert!(live.stage.yarn.is_none());
}
