use pacha_core::brain::{Board, Creation, WindowSettings};
use pacha_core::conductor::{self, ViewPrefs};
use pacha_core::director::{CatCommand, Ease, Pose};
use pacha_core::engine::{
    self, Badge, BadgeTone, BubbleKind, Choice, ChoiceAction, DecisionCard, Mood, QuotaView,
    SessionLine, SessionState, View,
};
use pacha_core::reader::{Label, Line, RequestKind, Tone};
use pacha_core::time::Millis;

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

pub(super) fn label(text: &str) -> Label {
    Label {
        shown: text.into(),
        sent: text.into(),
    }
}

fn asked(
    kind: RequestKind,
    choices: Option<Vec<Label>>,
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
            folder: None,
            lines: (0..lines).map(line).collect(),
            choices,
            masked,
            truncated: false,
            fields_at: None,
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
    let labels = labels.iter().map(|text| label(text)).collect();
    asked(RequestKind::Question, Some(labels), false, 0)
}

pub(super) fn line(id: &str, name: &str, state: SessionState, seen: bool) -> SessionLine {
    SessionLine {
        id: id.into(),
        pid: None,
        name: name.into(),
        nickname: None,
        folder: "/home/demo/shop".into(),
        state,
        label: state.name().into(),
        since: Millis(0),
        since_text: "12 s".into(),
        seen,
        tracked: true,
        suspended: false,
        uncertain: false,
        detail: String::new(),
        background: 0,
        context_pct: None,
        rank: 0,
    }
}

pub(super) fn board_of(sessions: Vec<SessionLine>) -> Board {
    let mut board = board();
    board.view.sessions = sessions;
    board.health = String::new();
    board
}

pub(super) fn waiting_board() -> Board {
    let session = SessionLine {
        label: "attend ta permission".into(),
        ..line("s1", "shop", SessionState::Permission, false)
    };
    let mut board = board();
    board.view.sessions = vec![session];
    board.view.badge = Some(Badge {
        count: 1,
        tone: BadgeTone::Urgent,
    });
    board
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
