use pacha_core::director::{
    Animation, Attitude, CatCommand, Cue, CueKind, CueMood, DirectorSettings, Ease, Field, Life,
    Pose, Scene, Side, Sound, YarnPoints, sound_for,
};
use pacha_core::engine::{
    self, Badge, BadgeTone, Bubble, BubbleKind, Mood, QuotaView, SessionLine, SessionState, View,
};
use pacha_core::time::Millis;
use pacha_core::yarn::{Floor, Point};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn field() -> Field {
    Field {
        x: 1000.0,
        min: 100.0,
        max: 1200.0,
        scale: 0.5,
        top: None,
        left: None,
        right: None,
        floors: Vec::new(),
        yarn_points: None,
    }
}

pub(super) fn floor(left: f64, right: f64, ground: f64, top: f64) -> Floor {
    Floor {
        left,
        right,
        ground,
        top,
    }
}

fn points() -> YarnPoints {
    YarnPoints {
        near: [-60.0, 40.0],
        far: [-66.0, 44.0],
        belly: [-70.0, 0.0],
    }
}

fn line(state: SessionState) -> SessionLine {
    SessionLine {
        id: String::new(),
        pid: None,
        name: String::new(),
        nickname: None,
        folder: String::new(),
        state,
        label: String::new(),
        since: Millis(0),
        since_text: String::new(),
        seen: false,
        tracked: false,
        suspended: false,
        uncertain: false,
        detail: String::new(),
        background: 0,
        context_pct: None,
        rank: 0,
    }
}

pub(super) fn bubble(id: u64, kind: BubbleKind, mood: Mood) -> Bubble {
    Bubble {
        id,
        kind,
        session_id: None,
        stage: 0,
        lines: Vec::new(),
        mood,
        sticky: false,
        actions: false,
        hide_at: None,
        choices: None,
        decision: None,
    }
}

pub(super) fn view(mood: Mood, sick: bool) -> View {
    View {
        sessions: vec![line(SessionState::Busy), line(SessionState::Done)],
        badge: Some(Badge {
            count: 1,
            tone: BadgeTone::Info,
        }),
        pose: engine::Pose::Peek,
        mood,
        quota: QuotaView {
            five_hour: None,
            seven_day: None,
        },
        quiet: false,
        discreet: false,
        sick,
    }
}

fn keys(table: &Value) -> BTreeSet<String> {
    table
        .as_object()
        .map_or_default(|table| table.keys().cloned().collect())
}

fn names<T: serde::Serialize>(items: &[T]) -> BTreeSet<String> {
    items
        .iter()
        .filter_map(|item| match serde_json::to_value(item) {
            Ok(Value::String(name)) => Some(name),
            _ => None,
        })
        .collect()
}

fn pose_rank(pose: Pose) -> usize {
    match pose {
        Pose::Loaf => 0,
        Pose::Sit => 1,
        Pose::Alert => 2,
        Pose::Sad => 3,
        Pose::Wave => 4,
        Pose::Scream => 5,
        Pose::Happy => 6,
        Pose::Stand => 7,
        Pose::Held => 8,
        Pose::Crouch => 9,
        Pose::SitPlay => 10,
        Pose::Belly => 11,
        Pose::Curious => 12,
    }
}

fn animation_rank(name: Animation) -> usize {
    match name {
        Animation::Plop => 0,
        Animation::Droop => 1,
        Animation::Talk => 2,
        Animation::Nod => 3,
        Animation::Waving => 4,
        Animation::Hop => 5,
        Animation::Shake => 6,
        Animation::Purr => 7,
        Animation::Dangle => 8,
        Animation::Blink => 9,
        Animation::TailSwish => 10,
        Animation::EarTwitch => 11,
        Animation::EarTwitchL => 12,
        Animation::Look => 13,
        Animation::HeadTilt => 14,
        Animation::Snooze => 15,
        Animation::Sway => 16,
        Animation::Stretch => 17,
        Animation::Run => 18,
        Animation::Walk => 19,
        Animation::Wiggle => 20,
        Animation::Pounce => 21,
        Animation::Turn => 22,
        Animation::Swat => 23,
        Animation::SwatUp => 24,
        Animation::Nibble => 25,
    }
}

#[test]
fn commands_are_written_with_the_keys_of_the_javascript() {
    let cases = [
        (
            CatCommand::Pose {
                name: Pose::SitPlay,
                seconds: 0.3,
                ease: Ease::Out,
            },
            json!({"type": "pose", "name": "sitPlay", "seconds": 0.3, "ease": "out"}),
        ),
        (
            CatCommand::Play {
                name: Animation::Wiggle,
            },
            json!({"type": "play", "name": "wiggle"}),
        ),
        (
            CatCommand::Stop {
                name: Animation::EarTwitchL,
            },
            json!({"type": "stop", "name": "earTwitchL"}),
        ),
        (
            CatCommand::Sound {
                name: Sound::MeowDouble,
            },
            json!({"type": "sound", "name": "meowDouble"}),
        ),
        (CatCommand::Hush, json!({"type": "hush"})),
        (CatCommand::Playing, json!({"type": "playing"})),
        (CatCommand::YarnPlaying, json!({"type": "yarnPlaying"})),
        (
            CatCommand::Face { right: true },
            json!({"type": "face", "right": true}),
        ),
        (
            CatCommand::Wall { side: None },
            json!({"type": "wall", "side": null}),
        ),
        (
            CatCommand::Wall {
                side: Some(Side::Right),
            },
            json!({"type": "wall", "side": "right"}),
        ),
        (
            CatCommand::Move {
                x: 400.0,
                y: 48.0,
                seconds: 1.5,
            },
            json!({"type": "move", "x": 400, "y": 48, "seconds": 1.5}),
        ),
        (
            CatCommand::Leap {
                x: 600.0,
                y: 0.0,
                seconds: 0.32,
                peak: 24.0,
            },
            json!({"type": "leap", "x": 600, "y": 0, "seconds": 0.32, "peak": 24}),
        ),
        (
            CatCommand::Climb {
                y: 260.0,
                seconds: 0.45,
            },
            json!({"type": "climb", "y": 260, "seconds": 0.45}),
        ),
        (
            CatCommand::Played {
                catches: 2,
                x: -1001.0,
            },
            json!({"type": "played", "catches": 2, "x": -1001}),
        ),
        (
            CatCommand::YarnPlayed { x: 812.5 },
            json!({"type": "yarnPlayed", "x": 812.5}),
        ),
        (
            CatCommand::Ball {
                path: vec![[0.0, 500.0, 0.0], [40.0, 512.5, 0.0]],
            },
            json!({"type": "ball", "path": [[0, 500, 0], [40, 512.5, 0]]}),
        ),
    ];
    for (command, expected) in cases {
        assert_eq!(serde_json::to_value(&command).unwrap(), expected);
    }
    assert_eq!(
        serde_json::to_value([Attitude::PurrAsleep, Attitude::YarnNap]).unwrap(),
        json!(["purrAsleep", "yarnNap"])
    );
}

#[test]
fn every_ease_side_sound_and_attitude_is_written_with_its_javascript_name() {
    assert_eq!(
        serde_json::to_value([Ease::Inout, Ease::Back, Ease::Out]).unwrap(),
        json!(["inout", "back", "out"])
    );
    assert_eq!(
        serde_json::to_value([Side::Left, Side::Right]).unwrap(),
        json!(["left", "right"])
    );
    assert_eq!(
        serde_json::to_value([
            Sound::Meow,
            Sound::MeowLong,
            Sound::MeowDouble,
            Sound::MeowSad,
            Sound::Mrrp,
            Sound::Purr,
        ])
        .unwrap(),
        json!(["meow", "meowLong", "meowDouble", "meowSad", "mrrp", "purr"])
    );
    assert_eq!(
        serde_json::to_value([
            Attitude::Sleep,
            Attitude::Watch,
            Attitude::Waiting,
            Attitude::Pleased,
            Attitude::Error,
            Attitude::Lament,
            Attitude::Sick,
            Attitude::Speak,
            Attitude::Call,
            Attitude::Insist,
            Attitude::Scream,
            Attitude::Joy,
            Attitude::Party,
            Attitude::Purr,
            Attitude::PurrAsleep,
            Attitude::Play,
            Attitude::YarnNap,
            Attitude::Held,
            Attitude::Landed,
        ])
        .unwrap(),
        json!([
            "sleep",
            "watch",
            "waiting",
            "pleased",
            "error",
            "lament",
            "sick",
            "speak",
            "call",
            "insist",
            "scream",
            "joy",
            "party",
            "purr",
            "purrAsleep",
            "play",
            "yarnNap",
            "held",
            "landed"
        ])
    );
}

#[test]
fn numbers_in_commands_are_written_as_javascript_writes_them() {
    assert_eq!(
        serde_json::to_string(&CatCommand::Move {
            x: 400.0,
            y: -0.0,
            seconds: 1.833,
        })
        .unwrap(),
        r#"{"type":"move","x":400,"y":0,"seconds":1.833}"#
    );
    assert_eq!(
        serde_json::to_string(&CatCommand::Ball {
            path: vec![[0.0, f64::NAN, 0.0]],
        })
        .unwrap(),
        r#"{"type":"ball","path":[[0,null,0]]}"#
    );
    assert_eq!(
        serde_json::to_string(&Point {
            x: f64::INFINITY,
            y: 1.5,
        })
        .unwrap(),
        r#"{"x":null,"y":1.5}"#
    );
}

#[test]
fn every_pose_and_animation_is_one_of_the_skin() {
    let moves: Value =
        serde_json::from_str(include_str!("../../../../../skins/polite/moves.json")).unwrap();
    let poses = [
        Pose::Loaf,
        Pose::Sit,
        Pose::Alert,
        Pose::Sad,
        Pose::Wave,
        Pose::Scream,
        Pose::Happy,
        Pose::Stand,
        Pose::Held,
        Pose::Crouch,
        Pose::SitPlay,
        Pose::Belly,
        Pose::Curious,
    ];
    let animations = [
        Animation::Plop,
        Animation::Droop,
        Animation::Talk,
        Animation::Nod,
        Animation::Waving,
        Animation::Hop,
        Animation::Shake,
        Animation::Purr,
        Animation::Dangle,
        Animation::Blink,
        Animation::TailSwish,
        Animation::EarTwitch,
        Animation::EarTwitchL,
        Animation::Look,
        Animation::HeadTilt,
        Animation::Snooze,
        Animation::Sway,
        Animation::Stretch,
        Animation::Run,
        Animation::Walk,
        Animation::Wiggle,
        Animation::Pounce,
        Animation::Turn,
        Animation::Swat,
        Animation::SwatUp,
        Animation::Nibble,
    ];
    for (rank, pose) in poses.iter().enumerate() {
        assert_eq!(pose_rank(*pose), rank, "{pose:?}");
    }
    for (rank, name) in animations.iter().enumerate() {
        assert_eq!(animation_rank(*name), rank, "{name:?}");
    }
    assert_eq!(poses.len(), 13);
    assert_eq!(animations.len(), 26);
    assert_eq!(keys(&moves["poses"]).len(), 13);
    assert_eq!(keys(&moves["animations"]).len(), 26);
    assert_eq!(names(&poses), keys(&moves["poses"]));
    assert_eq!(names(&animations), keys(&moves["animations"]));
}

#[test]
fn sound_for_follows_the_kind_then_the_mood() {
    assert_eq!(
        sound_for(CueKind::Permission, CueMood::Waiting),
        Some(Sound::Meow)
    );
    assert_eq!(
        sound_for(CueKind::Permission, CueMood::Insisting),
        Some(Sound::MeowLong)
    );
    assert_eq!(
        sound_for(CueKind::Permission, CueMood::Shouting),
        Some(Sound::MeowDouble)
    );
    assert_eq!(
        sound_for(CueKind::Permission, CueMood::Happy),
        Some(Sound::Meow)
    );
    assert_eq!(
        sound_for(CueKind::Question, CueMood::Waiting),
        Some(Sound::Meow)
    );
    assert_eq!(
        sound_for(CueKind::Question, CueMood::Insisting),
        Some(Sound::MeowLong)
    );
    assert_eq!(
        sound_for(CueKind::Question, CueMood::Shouting),
        Some(Sound::MeowDouble)
    );
    assert_eq!(
        sound_for(CueKind::Question, CueMood::Other),
        Some(Sound::Meow)
    );
    assert_eq!(
        sound_for(CueKind::Failed, CueMood::Error),
        Some(Sound::MeowSad)
    );
    assert_eq!(sound_for(CueKind::Done, CueMood::Happy), Some(Sound::Mrrp));
    assert_eq!(
        sound_for(CueKind::DoneMany, CueMood::Party),
        Some(Sound::Mrrp)
    );
    assert_eq!(
        sound_for(CueKind::Test, CueMood::Waiting),
        Some(Sound::Mrrp)
    );
    assert_eq!(sound_for(CueKind::Other, CueMood::Waiting), None);
}

#[test]
fn settings_fall_back_key_by_key() {
    assert_eq!(
        DirectorSettings::default(),
        DirectorSettings {
            life: Life::Lively,
            doze_ms: 20_000.0,
            play_idle_stop_ms: 30_000.0,
            play_max_ms: 120_000.0,
            yarn_awake_ms: 180_000.0,
        }
    );
    assert_eq!(
        DirectorSettings::read(json!({}).as_object().unwrap()),
        DirectorSettings::default()
    );
    assert_eq!(
        DirectorSettings::read(
            json!({"life": "calm", "dozeMs": 0, "playIdleStopMs": -1, "playMaxMs": "x", "yarnAwakeMs": 5})
                .as_object()
                .unwrap()
        ),
        DirectorSettings {
            life: Life::Calm,
            doze_ms: 0.0,
            play_idle_stop_ms: 30_000.0,
            play_max_ms: 120_000.0,
            yarn_awake_ms: 5.0,
        }
    );
    assert_eq!(
        DirectorSettings::read(json!({"life": "turbo", "dozeMs": -1}).as_object().unwrap()),
        DirectorSettings::default()
    );
    assert_eq!(
        DirectorSettings::read(
            json!({"life": "frozen", "dozeMs": null})
                .as_object()
                .unwrap()
        ),
        DirectorSettings {
            life: Life::Frozen,
            ..DirectorSettings::default()
        }
    );
}

#[test]
fn a_usable_field_has_finite_bounds_and_a_positive_scale() {
    assert!(field().usable());
    assert!(
        !Field {
            scale: 0.0,
            ..field()
        }
        .usable()
    );
    assert!(
        !Field {
            min: 10.0,
            max: 0.0,
            ..field()
        }
        .usable()
    );
    assert!(
        !Field {
            x: f64::NAN,
            ..field()
        }
        .usable()
    );
    assert!(
        !Field {
            x: f64::INFINITY,
            ..field()
        }
        .usable()
    );
}

#[test]
fn floors_are_kept_only_when_all_are_valid_and_come_sorted_by_left() {
    let floors = |floors: Vec<Floor>| Field { floors, ..field() }.valid_floors();
    assert_eq!(
        floors(vec![
            floor(1000.0, 2000.0, 48.0, 648.0),
            floor(0.0, 1000.0, 0.0, 600.0)
        ]),
        Some(vec![
            floor(0.0, 1000.0, 0.0, 600.0),
            floor(1000.0, 2000.0, 48.0, 648.0)
        ])
    );
    assert_eq!(
        floors(vec![
            floor(0.0, 500.0, 0.0, 600.0),
            floor(0.0, 900.0, 10.0, 600.0)
        ]),
        Some(vec![
            floor(0.0, 500.0, 0.0, 600.0),
            floor(0.0, 900.0, 10.0, 600.0)
        ])
    );
    assert_eq!(
        floors(vec![
            floor(0.0, 1000.0, 0.0, 600.0),
            floor(1000.0, 2000.0, 48.0, 40.0)
        ]),
        None
    );
    assert_eq!(
        floors(vec![
            floor(0.0, 1000.0, 0.0, 600.0),
            floor(1000.0, 1000.0, 0.0, 600.0)
        ]),
        None
    );
    assert_eq!(
        floors(vec![
            floor(0.0, 1000.0, 0.0, 600.0),
            floor(f64::NAN, 2000.0, 0.0, 600.0)
        ]),
        None
    );
    assert_eq!(floors(Vec::new()), None);
}

#[test]
fn yarn_points_need_three_pairs_of_finite_numbers() {
    assert_eq!(
        Field {
            yarn_points: Some(points()),
            ..field()
        }
        .points(),
        Some(points())
    );
    assert_eq!(
        Field {
            yarn_points: Some(YarnPoints {
                far: [-66.0, f64::NAN],
                ..points()
            }),
            ..field()
        }
        .points(),
        None
    );
    assert_eq!(field().points(), None);
}

#[test]
fn a_scene_reads_the_view_of_the_engine() {
    assert_eq!(
        Scene::from(&view(Mood::Happy, false)),
        Scene {
            sessions: vec![SessionState::Busy, SessionState::Done],
            badge: true,
            mood: Mood::Happy,
            sick: false,
        }
    );
}

#[test]
fn a_cue_reads_the_bubble_of_the_engine() {
    assert_eq!(
        Cue::from(&bubble(4, BubbleKind::Question, Mood::Insisting)),
        Cue {
            id: 4,
            kind: CueKind::Question,
            mood: CueMood::Insisting,
        }
    );
    assert_eq!(
        Cue::from(&bubble(5, BubbleKind::Quota5h, Mood::Quota)),
        Cue {
            id: 5,
            kind: CueKind::Other,
            mood: CueMood::Other,
        }
    );
    assert_eq!(
        Cue::from(&bubble(6, BubbleKind::DoneMany, Mood::Happy)),
        Cue {
            id: 6,
            kind: CueKind::DoneMany,
            mood: CueMood::Happy,
        }
    );
}
