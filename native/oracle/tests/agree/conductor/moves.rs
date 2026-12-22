use super::state::State;
use super::texts::{
    LABELS, Request, command, cut, hook, pending, personal_language, record, status, unreadable,
    user_settings,
};
use super::world::{
    DURABLE, FAULTS, ODD_SESSION, ago, names, some_hookup, some_process, some_session, some_wiring,
};
use pacha_core::brain::{Action, Point};
use pacha_core::director::{Field, Gesture, YarnPoints};
use pacha_core::host::{ChangeKind, Hookup, Wiring};
use pacha_core::memory::{Memory, Operation};
use pacha_core::reader::{ProcStat, ProcState};
use pacha_core::time::Millis;
use pacha_core::yarn::Floor;
use pacha_oracle::Draw;
use pacha_oracle::desk::paths;
use serde_json::{Value, json};

const NICKNAMES: [&str; 7] = [
    "minou",
    "🐱 chat",
    "  Félix  ",
    "",
    "   ",
    "Le chat 🐱 de la maison au nom bien trop long pour tenir",
    "tab\u{9}cat",
];

const SCREENS: [Option<&str>; 5] = [
    None,
    None,
    Some("HDMI-1"),
    Some(""),
    Some("a-screen-name-that-is-far-too-long-to-be-kept-as-a-home-screen-x"),
];

const POINTS: YarnPoints = YarnPoints {
    near: [-60.0, 40.0],
    far: [-66.0, 44.0],
    belly: [-70.0, 0.0],
};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Class {
    Hook,
    Truncated,
    Partial,
    Unreadable,
    Command(String),
    Left,
}

#[derive(Debug, Clone)]
pub(super) struct Dropped {
    pub(super) name: String,
    pub(super) text: String,
    pub(super) class: Class,
    pub(super) request: Option<Request>,
    pub(super) full: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) enum Edit {
    Put(String, String, Millis),
    Delete(String),
    Heal,
    Fail(Operation, &'static str),
}

#[derive(Debug, Clone)]
pub(super) enum Move {
    Drop(Vec<Dropped>),
    Complete(String, String),
    Ignored(String, String, ChangeKind),
    Record(String, Option<String>),
    Status(String, String),
    Config(String, Option<String>),
    Process(u64, Option<ProcStat>),
    Fault(Option<(Operation, &'static str)>),
    Wiring(Result<Wiring, String>),
    Hookup(Result<Hookup, String>),
    Action(Action),
    Gesture(Gesture),
    Pointer(Option<Point>),
    Play(Option<Field>),
    Yarn(Option<Field>),
    Carry(bool),
    Gone(String),
    Advance(Millis),
    Sleep(Millis),
    Stop,
    Start(Vec<Edit>),
}

impl Move {
    pub(super) fn shown(&self) -> Value {
        json!({"move": format!("{self:?}")})
    }

    pub(super) fn time_after(&self, now: Millis) -> Millis {
        match self {
            Move::Advance(target) | Move::Sleep(target) => *target,
            _ => now,
        }
    }

    pub(super) fn timed(&self) -> bool {
        matches!(self, Move::Advance(_) | Move::Sleep(_))
    }
}

fn name(state: &State, offset: u64) -> String {
    format!("e{}.json", state.serial.saturating_add(offset))
}

fn draw_drop(draw: &mut Draw, state: &State, offset: u64) -> Dropped {
    let request_id = format!("req-{}", state.serial.saturating_add(offset));
    let roll = draw.below(100);
    let (text, class, request, full) = match roll {
        0..=44 => {
            let (event, request) = hook(draw, &request_id, &state.requests);
            (event.to_string(), Class::Hook, request, None)
        }
        45..=66 => {
            let (event, request) = hook(draw, &request_id, &state.requests);
            let full = event.to_string();
            let class = if roll < 60 {
                Class::Truncated
            } else {
                Class::Partial
            };
            (cut(draw, &full), class, request, Some(full))
        }
        67..=74 => (unreadable(draw), Class::Unreadable, None, None),
        75..=96 => {
            let (command, text) = command(draw);
            (text, Class::Command(command), None, None)
        }
        _ => (command(draw).1, Class::Left, None, None),
    };
    Dropped {
        name: name(state, offset),
        text,
        class,
        request,
        full,
    }
}

fn draw_burst(draw: &mut Draw, state: &State) -> Move {
    let files = (0..21 + draw.below(5))
        .map(|index| {
            let session = some_session(draw);
            let message = if draw.chance(50) { "Done." } else { "Shall we?" };
            let event = json!({
                "session_id": session.id, "hook_event_name": "Stop", "last_assistant_message": message,
            });
            Dropped {
                name: name(state, u64::from(index)),
                text: event.to_string(),
                class: Class::Hook,
                request: None,
                full: None,
            }
        })
        .collect();
    Move::Drop(files)
}

fn span(draw: &mut Draw) -> u32 {
    match draw.below(100) {
        0..=44 => 1 + draw.below(500),
        45..=74 => 500 + draw.below(30_000),
        75..=94 => 30_000 + draw.below(570_000),
        _ => 600_000 + draw.below(600_000),
    }
}

fn nap(draw: &mut Draw) -> u32 {
    match draw.below(100) {
        0..=39 => 1000 + draw.below(60_000),
        40..=69 => 60_000 + draw.below(1_740_000),
        _ => 1_800_000 + draw.below(23_400_000),
    }
}

fn target(draw: &mut Draw, now: Millis, ms: u32) -> Millis {
    let target = now + Millis(i64::from(ms));
    if draw.chance(40) {
        Millis((target.0 + 99) / 100 * 100)
    } else {
        target
    }
}

fn draw_time(draw: &mut Draw, state: &State) -> Move {
    if draw.chance(80) {
        let ms = span(draw);
        Move::Advance(target(draw, state.now, ms))
    } else {
        let ms = nap(draw);
        Move::Sleep(target(draw, state.now, ms))
    }
}

fn draw_record(draw: &mut Draw, state: &State) -> Move {
    let session = some_session(draw);
    let name = format!("{}.json", session.pid);
    if draw.chance(25) {
        Move::Record(name, None)
    } else {
        Move::Record(name, Some(record(draw, &session, state.now)))
    }
}

fn draw_config(draw: &mut Draw, state: &State) -> Move {
    match draw.below(100) {
        0..=44 => {
            let text = (!draw.chance(10)).then(|| user_settings(draw));
            Move::Config("settings.json".to_owned(), text)
        }
        45..=79 => {
            let code = if draw.chance(75) && !state.language.is_empty() {
                state.language.clone()
            } else {
                (*draw.pick(&["fr", "en", "ja"])).to_owned()
            };
            let text = (!draw.chance(10)).then(|| personal_language(draw));
            Move::Config(format!("language-{code}.json"), text)
        }
        80..=86 => Move::Config("stop".to_owned(), Some(String::new())),
        _ => Move::Config("notes.txt".to_owned(), Some("x".to_owned())),
    }
}

fn draw_fault(draw: &mut Draw, state: &State) -> Move {
    match draw.below(100) {
        0..=44 if state.fault => Move::Fault(None),
        0..=69 => Move::Fault(Some(*draw.pick(&FAULTS))),
        70..=84 => Move::Wiring(some_wiring(draw)),
        _ => Move::Hookup(some_hookup(draw)),
    }
}

fn session_id(draw: &mut Draw, state: &State) -> String {
    if draw.chance(8) {
        ODD_SESSION.to_owned()
    } else if state.sessions.is_empty() || draw.chance(15) {
        some_session(draw).id.to_owned()
    } else {
        draw.pick(&state.sessions).clone()
    }
}

fn request_id(draw: &mut Draw, state: &State, question: bool) -> String {
    let held: Vec<&Request> = state
        .requests
        .iter()
        .filter(|request| request.question == question)
        .collect();
    if held.is_empty() || draw.chance(12) {
        "req-none".to_owned()
    } else {
        draw.pick(&held).id.clone()
    }
}

fn text(draw: &mut Draw, values: &[&str]) -> String {
    (*draw.pick(values)).to_owned()
}

fn draw_preference(draw: &mut Draw) -> Action {
    match draw.below(9) {
        0 => Action::Quiet {
            value: draw.chance(50),
        },
        1 => Action::Discreet {
            value: draw.chance(50),
        },
        2 => Action::Language {
            value: text(draw, &["auto", "fr", "en", "ja", "de", ""]),
        },
        3 => Action::Coat {
            value: text(
                draw,
                &["tabby", "black-white", "ginger", "Tabby", "7up", ""],
            ),
        },
        4 => Action::Pattern {
            value: text(
                draw,
                &[
                    "stripes",
                    "socks",
                    "Spots!",
                    "abcdefghijklmnopqrstuvwxyzabcdefg",
                ],
            ),
        },
        5 => Action::Sound {
            value: draw.chance(50),
        },
        6 => Action::Volume {
            value: *draw.pick(&[0.0, 20.0, 100.0, 101.0, 33.5, -1.0]),
        },
        7 => Action::CloseMs {
            value: *draw.pick(&[Some(5000.0), Some(60000.0), None, Some(7000.0), Some(-1.0)]),
        },
        _ => Action::Home {
            screen: draw.pick(&SCREENS).map(str::to_owned),
            fraction: *draw.pick(&[0.0, 0.5, 1.0, 0.25, 2.0, -0.5]),
        },
    }
}

fn draw_action(draw: &mut Draw, state: &State) -> Action {
    match draw.below(100) {
        0..=5 => Action::Seen {
            session_id: session_id(draw, state),
        },
        6..=9 => Action::SeenAll,
        10..=15 => {
            let id = match draw.below(3) {
                0 => None,
                1 => state.bubble.or(Some(1)),
                _ => Some(u64::from(draw.below(6))),
            };
            Action::BubbleClosed { id }
        }
        16..=19 => Action::BubbleHover {
            on: draw.chance(60),
        },
        20..=22 => Action::Pet,
        23..=31 => Action::Decide {
            request_id: request_id(draw, state, false),
            value: text(draw, &["allow", "deny", "allow", "later", ""]),
        },
        32..=36 => Action::Answer {
            request_id: request_id(draw, state, true),
            label: text(draw, &[LABELS[0], LABELS[1], "Maybe"]),
        },
        37..=43 => Action::Rename {
            session_id: session_id(draw, state),
            name: text(draw, &NICKNAMES),
        },
        44..=71 => draw_preference(draw),
        72..=74 => Action::Play,
        75..=78 => Action::Yarn,
        79..=81 => Action::ResetHome,
        82..=89 => Action::MenuOpened,
        90..=95 => Action::Hookup,
        _ => Action::HookupLater,
    }
}

fn field(draw: &mut Draw) -> Field {
    let scale = *draw.pick(&[0.5, 1.0, 0.75]);
    let width = *draw.pick(&[1280.0, 1920.0]);
    let left = *draw.pick(&[0.0, -1920.0]);
    let screens = 1 + draw.below(2);
    let right = left + width * f64::from(screens);
    let ground = *draw.pick(&[0.0, 48.0]);
    let top = ground + *draw.pick(&[600.0, 700.0]);
    let floors = (0..screens)
        .map(|screen| Floor {
            left: left + width * f64::from(screen),
            right: left + width * f64::from(screen + 1),
            ground,
            top,
        })
        .collect();
    let min = left + 50.0 * scale;
    let max = right - 50.0 * scale;
    let x = (min + (max - min) * f64::from(draw.below(1001)) / 1000.0).round();
    Field {
        x,
        min,
        max,
        scale,
        top: draw.chance(85).then_some(top),
        left: draw.chance(85).then_some(left),
        right: draw.chance(85).then_some(right),
        floors: if draw.chance(75) { floors } else { Vec::new() },
        yarn_points: draw.chance(70).then_some(POINTS),
    }
}

fn draw_pointer(draw: &mut Draw) -> Move {
    Move::Pointer(draw.chance(85).then(|| Point {
        x: f64::from(draw.below(3000)) - 500.0,
        y: f64::from(draw.below(900)),
    }))
}

fn draw_director(draw: &mut Draw, state: &State) -> Move {
    let free = !state.landing();
    match draw.below(100) {
        0..=39 => draw_pointer(draw),
        40..=59 => Move::Play((free && draw.chance(75)).then(|| field(draw))),
        60..=79 => Move::Yarn(draw.chance(75).then(|| field(draw))),
        _ => Move::Carry(if draw.chance(75) {
            !state.carried
        } else {
            state.carried
        }),
    }
}

fn draw_other(draw: &mut Draw, state: &State) -> Move {
    let p = paths();
    match draw.below(100) {
        0..=34 => Move::Gesture(if draw.chance(50) {
            Gesture::Pet
        } else {
            Gesture::Hover
        }),
        35..=79 => {
            let name = state
                .truncated
                .first()
                .map_or_else(|| "e0.json".to_owned(), |(name, _)| name.clone());
            let kind = *draw.pick(&[ChangeKind::Changed, ChangeKind::Deleted]);
            Move::Ignored(p.events, name, kind)
        }
        _ => Move::Gone(draw.pick(&[p.registry, p.config, p.events]).clone()),
    }
}

fn drops(draw: &mut Draw, state: &State) -> Move {
    let count = 1 + draw.below(3);
    Move::Drop(
        (0..count)
            .map(|offset| draw_drop(draw, state, u64::from(offset)))
            .collect(),
    )
}

pub(super) fn draw_move(draw: &mut Draw, state: &State) -> Move {
    if let Some((name, full)) = state.truncated.first().filter(|_| draw.chance(35)) {
        return Move::Complete(name.clone(), full.clone());
    }
    if state.doomed && draw.chance(40) {
        return Move::Action(Action::MenuOpened);
    }
    if let Some(pid) = state.shown_pid().filter(|_| draw.chance(4)) {
        return Move::Process(
            pid,
            Some(ProcStat {
                state: ProcState::Missing,
                start_time: String::new(),
                ppid: Some(1.0),
            }),
        );
    }
    if state.game && draw.chance(40) {
        return draw_pointer(draw);
    }
    if state.durable && draw.chance(80) {
        return if draw.chance(65) {
            drops(draw, state)
        } else {
            Move::Advance(state.now + Millis(i64::from(1 + draw.below(5000))))
        };
    }
    match draw.below(1000) {
        0..=159 => Move::Drop(vec![draw_drop(draw, state, 0)]),
        160..=199 => drops(draw, state),
        200..=219 if state.fast && state.alive => draw_burst(draw, state),
        200..=269 => draw_record(draw, state),
        270..=309 => {
            let session = some_session(draw);
            Move::Status(session.id.to_owned(), status(draw, session.id))
        }
        310..=349 => draw_config(draw, state),
        350..=384 => {
            let pids: Vec<u64> = state.pids.values().copied().collect();
            let pid = if pids.is_empty() || draw.chance(30) {
                some_session(draw).pid
            } else {
                *draw.pick(&pids)
            };
            Move::Process(pid, some_process(draw))
        }
        385..=419 if !state.durable => draw_fault(draw, state),
        420..=619 => Move::Action(draw_action(draw, state)),
        620..=699 => draw_director(draw, state),
        700..=739 => draw_other(draw, state),
        _ => draw_time(draw, state),
    }
}

pub(super) fn durable(draw: &mut Draw) -> (Operation, &'static str) {
    *draw.pick(&DURABLE)
}

pub(super) fn between(draw: &mut Draw, state: &State, world: &Memory) -> Vec<Edit> {
    let p = paths();
    let mut edits = Vec::new();
    let prefix = format!("b{}-", state.serial);
    if draw.chance(50) {
        for (name, text, mtime) in pending(draw, state.now, &prefix) {
            edits.push(Edit::Put(format!("{}/{name}", p.events), text, mtime));
        }
    }
    if draw.chance(20) {
        edits.push(Edit::Put(p.overflow.clone(), String::new(), state.now));
    }
    if draw.chance(25) {
        let at = ago(state.now, draw.below(60_000));
        edits.push(Edit::Put(p.marker.clone(), at.0.to_string(), state.now));
    }
    if world.has(&p.stop) && draw.chance(70) {
        edits.push(Edit::Delete(p.stop.clone()));
    } else if draw.chance(5) {
        edits.push(Edit::Put(p.stop.clone(), String::new(), state.now));
    }
    if draw.chance(25) {
        edits.push(Edit::Put(
            p.names.clone(),
            names(draw, state.now),
            state.now,
        ));
    }
    if !state.durable {
        if state.fault && draw.chance(50) {
            edits.push(Edit::Heal);
        } else if draw.chance(10) {
            let (operation, prefix) = *draw.pick(&FAULTS);
            edits.push(Edit::Heal);
            edits.push(Edit::Fail(operation, prefix));
        }
    }
    edits
}
