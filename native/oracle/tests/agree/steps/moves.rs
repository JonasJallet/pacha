use super::damage::{Damage, damages};
use super::samples::{
    ALL_COMMANDS, CLOSE_CHOICES, COMMANDS, DAY, DONE_MESSAGES, ERRORS, EVENTS, FIVE_HOURS, FOLDERS,
    HOUR, LABELS, MESSAGES, NAMES, NICKNAMES, NOTIFICATIONS, PROCESS_STATES, REQUEST_IDS,
    REQUEST_KINDS, SECRET, SESSIONS, START_TIMES, STATUSES, Sample, TITLES, TONES, TOOLS, WAITS,
    WIDER_EVENTS, WRONG_REQUEST,
};
use super::step::Step;
use super::world::{Library, World, draw_format, draw_phrases, draw_settings, retouched_text};
use pacha_core::engine::{Action, BubbleClose, Command, EnvironmentChange, Verdict};
use pacha_core::reader::{
    HookEvent, Limit, Line, ProcStat, Question, RegistryEntry, Request, RequestKind, Status,
};
use pacha_core::time::Millis;
use pacha_oracle::Draw;

#[expect(
    clippy::large_enum_variant,
    reason = "a move is drawn, played once and dropped, so its size costs nothing"
)]
pub(crate) enum Move {
    Call(Millis, Step),
    Restore(Millis),
    Damaged(Millis, Vec<Damage>),
}

const SOON: u32 = 8000;

pub(crate) struct Plan<'a> {
    pub(crate) library: &'a Library,
    pub(crate) untimed: bool,
}

pub(crate) fn draw_moves(draw: &mut Draw, world: &World) -> (Millis, Vec<Move>) {
    let jump = if draw.chance(10) {
        draw.below(8 * 3_600_000)
    } else {
        draw.below(240_000)
    };
    let at = world.at + Millis(i64::from(jump) + 1);
    let session = *draw.pick(&SESSIONS);
    let step = match draw.below(100) {
        0..34 => Step::Hook(hook(draw, session)),
        34..52 => Step::Record(record(draw, session, at)),
        52..57 => process(draw, session),
        57..62 => registry(draw, session),
        62..72 => status(draw, session, at),
        72..82 => Step::Act(act(draw, session)),
        82..90 => Step::Environment(switch(draw, world)),
        90..93 => command(draw),
        93..96 => Step::Refresh,
        _ => return (at, restore(draw, world, at)),
    };
    let at = if matches!(step, Step::Act(Action::BubbleClosed)) {
        world.at + Millis(i64::from(jump % SOON) + 1)
    } else {
        at
    };
    (at, vec![Move::Call(at, step)])
}

pub(crate) fn draw_wider_moves(draw: &mut Draw, world: &World, plan: &Plan) -> (Millis, Vec<Move>) {
    let jump = if draw.chance(10) {
        draw.below(8 * 3_600_000)
    } else {
        draw.below(240_000)
    };
    let at = world.at + Millis(i64::from(jump) + 1);
    let session = *draw.pick(&SESSIONS);
    let step = match draw.below(100) {
        0..24 => Step::Hook(wider_hook(draw, session)),
        24..34 => Step::Record(record(draw, session, at)),
        34..37 => process(draw, session),
        37..40 => registry(draw, session),
        40..48 => wider_status(draw, session, at, plan.untimed),
        48..56 => Step::Act(wider_act(draw, session)),
        56..61 => Step::Environment(wider_switch(draw, world)),
        61..64 => wider_command(draw),
        64 => Step::Refresh,
        65..68 => return (at, burst(draw, at)),
        68..71 => nickname(draw, session),
        71..74 => return (at, titles(draw, session, at)),
        74..77 => return (at, watch(draw, session, at, plan.untimed)),
        77 => configure(draw, plan.library),
        78..80 => return (at, replay_block(draw, world, at, None, wider_hook)),
        80..87 => return (at, ask(draw, world, session, at)),
        87..91 => return (at, peek(draw, session, at)),
        91..95 => {
            let restored = at + Millis(i64::from(draw.below(4 * 3_600_000)));
            let head = Move::Restore(restored);
            return (
                at,
                replay_block(draw, world, restored, Some(head), wider_hook),
            );
        }
        _ => {
            let restored = at + Millis(i64::from(draw.below(4 * 3_600_000)));
            let head = Move::Damaged(restored, damages(draw));
            return (
                at,
                replay_block(draw, world, restored, Some(head), wider_hook),
            );
        }
    };
    (at, vec![Move::Call(at, step)])
}

fn stamp(at: Millis) -> f64 {
    at.to_f64()
}

fn percent(draw: &mut Draw) -> f64 {
    f64::from(draw.below(10_001)) / 100.0
}

fn context_percent(draw: &mut Draw) -> f64 {
    match draw.below(10) {
        0 | 1 => 95.0 + f64::from(draw.below(501)) / 100.0,
        2 | 3 => 70.0 + f64::from(draw.below(2500)) / 100.0,
        _ => percent(draw),
    }
}

fn rising(draw: &mut Draw, at: Millis, span: i64) -> f64 {
    if draw.chance(15) {
        return percent(draw);
    }
    let elapsed = at.0.rem_euclid(span);
    let hundredths = elapsed * 10_000 / span + i64::from(draw.below(500));
    f64::from(u32::try_from(hundredths.min(10_000)).unwrap_or(0)) / 100.0
}

fn hook(draw: &mut Draw, session: Sample) -> HookEvent {
    let event = *draw.pick(&EVENTS);
    let cwd = draw.pick(&FOLDERS).map(str::to_owned);
    let title = draw.chance(30).then(|| format!("Title {SECRET}"));
    let tool_detail = if draw.chance(50) {
        format!("command {SECRET} {}", draw.below(3))
    } else {
        String::new()
    };
    HookEvent {
        event: event.to_owned(),
        session_id: session.id.to_owned(),
        cwd,
        title,
        source: None,
        reason: None,
        notification_type: Some((*draw.pick(&NOTIFICATIONS)).to_owned()),
        message: Some(format!("message {SECRET}")),
        tool: Some("Bash".to_owned()),
        tool_detail,
        last_message: draw.pick(&MESSAGES).map(str::to_owned),
        background_tasks: draw.below(3),
        background_agents: 0,
        error: Some((*draw.pick(&ERRORS)).to_owned()),
        error_details: None,
        partial: draw.chance(10),
        request_id: None,
        request: None,
    }
}

fn wider_hook(draw: &mut Draw, session: Sample) -> HookEvent {
    let event = *draw.pick(&WIDER_EVENTS);
    let mut hook = hook(draw, session);
    event.clone_into(&mut hook.event);
    hook.tool = draw.pick(&TOOLS).map(str::to_owned);
    hook.background_agents = draw.below(3);
    if event == "PermissionRequest" {
        hook.request_id = draw
            .chance(75)
            .then(|| (*draw.pick(&REQUEST_IDS)).to_owned());
        hook.request = draw.chance(85).then(|| request(draw));
    } else if event == "RequestEnd" {
        hook.request_id = match draw.below(10) {
            0..7 => Some((*draw.pick(&REQUEST_IDS)).to_owned()),
            7 => Some(WRONG_REQUEST.to_owned()),
            _ => None,
        };
    }
    hook
}

fn request(draw: &mut Draw) -> Request {
    let kind = if draw.chance(30) {
        RequestKind::Question
    } else {
        *draw.pick(&REQUEST_KINDS)
    };
    let lines = (0..draw.below(4))
        .map(|_| Line {
            text: draw.text(20),
            tone: *draw.pick(&TONES),
        })
        .collect();
    let count = match draw.below(10) {
        0 | 1 => 0,
        2..8 => 1,
        _ => 2,
    };
    let questions = (0..count).map(|_| question(draw)).collect();
    Request {
        kind,
        lines,
        questions,
        truncated: draw.chance(20),
    }
}

fn question(draw: &mut Draw) -> Question {
    let count = match draw.below(10) {
        0 => 0,
        1 => 1,
        2..8 => 2 + draw.below(2),
        _ => 4,
    };
    Question {
        question: draw.text(20),
        labels: (0..count)
            .map(|_| (*draw.pick(&LABELS)).to_owned())
            .collect(),
        multi_select: draw.chance(20),
    }
}

fn record(draw: &mut Draw, session: Sample, at: Millis) -> RegistryEntry {
    let name_source = match draw.below(10) {
        0..7 => Some("derived"),
        7..9 => Some("user"),
        _ => None,
    };
    let back = if draw.chance(20) {
        draw.below(7_200_000)
    } else {
        draw.below(2000)
    };
    RegistryEntry {
        pid: session.pid,
        session_id: session.id.to_owned(),
        cwd: draw.pick(&FOLDERS).map(str::to_owned),
        name: Some((*draw.pick(&NAMES)).to_owned()),
        name_source: name_source.map(str::to_owned),
        status: Some((*draw.pick(&STATUSES)).to_owned()),
        waiting_for: draw.pick(&WAITS).map(str::to_owned),
        status_updated_at: Some(stamp(at - Millis(i64::from(back)))),
        proc_start: (!draw.chance(10)).then(|| "1000".to_owned()),
        kind: Some("interactive".to_owned()),
    }
}

fn process(draw: &mut Draw, session: Sample) -> Step {
    let state = *draw.pick(&PROCESS_STATES);
    let start_time = (*draw.pick(&START_TIMES)).to_owned();
    let info = (!draw.chance(5)).then_some(ProcStat {
        state,
        start_time,
        ppid: Some(1.0),
    });
    Step::Process(session.pid, info)
}

fn registry(draw: &mut Draw, session: Sample) -> Step {
    if draw.chance(50) {
        Step::Gone(session.pid)
    } else {
        Step::Sync(pids(draw, 70))
    }
}

fn some(draw: &mut Draw, percent: u32) -> Vec<Sample> {
    SESSIONS
        .into_iter()
        .filter(|_| draw.chance(percent))
        .collect()
}

fn pids(draw: &mut Draw, percent: u32) -> Vec<u64> {
    some(draw, percent)
        .into_iter()
        .map(|session| session.pid)
        .collect()
}

fn status(draw: &mut Draw, session: Sample, at: Millis) -> Step {
    let window = if draw.chance(80) {
        at + Millis(HOUR)
    } else {
        at - Millis(60_000)
    };
    let session_name = draw.chance(30).then(|| format!("Name {SECRET}"));
    let context_pct = draw.chance(80).then(|| context_percent(draw));
    let five_hour = draw.chance(80).then(|| Limit {
        pct: percent(draw),
        resets_at: draw.chance(50).then(|| stamp(window)),
    });
    let seven_day = draw.chance(50).then(|| Limit {
        pct: if draw.chance(20) {
            100.0
        } else {
            percent(draw)
        },
        resets_at: Some(stamp(Millis((at.0.div_euclid(DAY) + 1) * DAY))),
    });
    let info = Status {
        session_id: session.id.to_owned(),
        session_name,
        context_pct,
        five_hour,
        seven_day,
        cost: Some(1.0),
    };
    Step::Status((!draw.chance(5)).then_some(info))
}

fn wider_status(draw: &mut Draw, session: Sample, at: Millis, untimed: bool) -> Step {
    let window = if draw.chance(85) {
        Millis((at.0.div_euclid(FIVE_HOURS) + 1) * FIVE_HOURS)
    } else {
        at - Millis(60_000)
    };
    let week = if draw.chance(95) {
        Millis((at.0.div_euclid(DAY) + 1) * DAY)
    } else {
        at + Millis(3 * DAY)
    };
    let session_name = draw.chance(30).then(|| (*draw.pick(&TITLES)).to_owned());
    let context_pct = draw.chance(80).then(|| rising(draw, at, HOUR));
    let five_hour = draw.chance(80).then(|| Limit {
        pct: rising(draw, at, FIVE_HOURS),
        resets_at: (!untimed && draw.chance(90)).then(|| stamp(window)),
    });
    let seven_day = draw.chance(80).then(|| Limit {
        pct: if draw.chance(15) {
            *draw.pick(&[80.0, 100.0])
        } else {
            rising(draw, at, DAY)
        },
        resets_at: (!untimed).then(|| stamp(week)),
    });
    let info = Status {
        session_id: session.id.to_owned(),
        session_name,
        context_pct,
        five_hour,
        seven_day,
        cost: Some(f64::from(draw.below(500)) / 100.0),
    };
    Step::Status((!draw.chance(5)).then_some(info))
}

fn act(draw: &mut Draw, session: Sample) -> Action {
    match draw.below(4) {
        0 => Action::Seen {
            session_id: session.id.to_owned(),
        },
        1 => Action::SeenAll,
        2 => Action::BubbleClosed,
        _ => Action::Pet,
    }
}

fn request_reference(draw: &mut Draw) -> String {
    if draw.chance(90) {
        (*draw.pick(&REQUEST_IDS)).to_owned()
    } else {
        WRONG_REQUEST.to_owned()
    }
}

fn wider_act(draw: &mut Draw, session: Sample) -> Action {
    match draw.below(100) {
        0..12 => Action::Seen {
            session_id: session.id.to_owned(),
        },
        12..17 => Action::SeenAll,
        17..26 => Action::BubbleClosed,
        26..34 => Action::Pet,
        34..48 => Action::BubbleHover { on: true },
        48..56 => Action::BubbleHover { on: false },
        56..78 => Action::Decide {
            request_id: request_reference(draw),
            value: if draw.chance(50) {
                Verdict::Allow
            } else {
                Verdict::Deny
            },
        },
        _ => Action::Answer {
            request_id: request_reference(draw),
            label: if draw.chance(85) {
                (*draw.pick(&LABELS)).to_owned()
            } else {
                draw.text(6)
            },
        },
    }
}

fn switch(draw: &mut Draw, world: &World) -> EnvironmentChange {
    match draw.below(4) {
        0 | 1 => EnvironmentChange {
            quiet: Some(!world.quiet),
            ..EnvironmentChange::default()
        },
        2 => EnvironmentChange {
            discreet: Some(!world.discreet),
            ..EnvironmentChange::default()
        },
        _ => EnvironmentChange {
            sick: Some(!world.sick),
            ..EnvironmentChange::default()
        },
    }
}

fn close_choice(draw: &mut Draw) -> BubbleClose {
    match draw.below(10) {
        0..4 => BubbleClose::Auto,
        4 | 5 => BubbleClose::Never,
        _ => BubbleClose::After(Millis(*draw.pick(&CLOSE_CHOICES))),
    }
}

fn wider_switch(draw: &mut Draw, world: &World) -> EnvironmentChange {
    match draw.below(20) {
        0..4 => EnvironmentChange {
            quiet: Some(!world.quiet),
            ..EnvironmentChange::default()
        },
        4..9 => EnvironmentChange {
            discreet: Some(!world.discreet),
            ..EnvironmentChange::default()
        },
        9 | 10 => EnvironmentChange {
            sick: Some(!world.sick),
            ..EnvironmentChange::default()
        },
        _ => EnvironmentChange {
            close: Some(close_choice(draw)),
            ..EnvironmentChange::default()
        },
    }
}

fn command(draw: &mut Draw) -> Step {
    let Some(command) = *draw.pick(&COMMANDS) else {
        return Step::Tick;
    };
    let mut vars = vec![("n".to_owned(), "2".to_owned())];
    if draw.chance(80) {
        vars.push(("reason".to_owned(), draw.text(12)));
    }
    Step::Command(command, vars)
}

fn wider_command(draw: &mut Draw) -> Step {
    let command = *draw.pick(&ALL_COMMANDS);
    let mut vars = Vec::new();
    if draw.chance(85) {
        vars.push(("reason".to_owned(), retouched_text(draw)));
    }
    if draw.chance(50) {
        vars.push(("n".to_owned(), draw.below(10).to_string()));
    }
    if draw.chance(15) {
        vars.push(("name".to_owned(), "🐱".to_owned()));
    }
    Step::Command(command, vars)
}

fn burst(draw: &mut Draw, at: Millis) -> Vec<Move> {
    let mut left = SESSIONS.to_vec();
    let mut moves = Vec::new();
    for _ in 0..2 + draw.below(4) {
        let count = u32::try_from(left.len()).unwrap_or(1);
        let index = usize::try_from(draw.below(count)).unwrap_or(0);
        let session = left.remove(index);
        let mut stop = hook(draw, session);
        "Stop".clone_into(&mut stop.event);
        stop.last_message = draw.pick(&DONE_MESSAGES).map(str::to_owned);
        stop.partial = false;
        moves.push(Move::Call(at, Step::Hook(stop)));
    }
    moves
}

fn ask(draw: &mut Draw, world: &World, session: Sample, at: Millis) -> Vec<Move> {
    let id = (*draw.pick(&REQUEST_IDS)).to_owned();
    let mut event = hook(draw, session);
    "PermissionRequest".clone_into(&mut event.event);
    event.tool = draw.pick(&TOOLS).map(str::to_owned);
    event.request_id = Some(id.clone());
    event.request = draw.chance(90).then(|| request(draw));
    let offered: Vec<String> = event
        .request
        .as_ref()
        .and_then(|request| request.questions.first())
        .map_or_else(Vec::new, |first| first.labels.clone());
    let mut moves = vec![Move::Call(at, Step::Hook(event.clone()))];
    if draw.chance(30) {
        let other = *draw.pick(&SESSIONS);
        let mut stop = hook(draw, other);
        "Stop".clone_into(&mut stop.event);
        moves.push(Move::Call(at, Step::Hook(stop)));
        let mut again = event;
        if draw.chance(50) {
            again.request_id = Some((*draw.pick(&REQUEST_IDS)).to_owned());
        }
        let soon = at + Millis(i64::from(draw.below(4000)));
        moves.push(Move::Call(soon, Step::Hook(again)));
    }
    let mut later = at + Millis(i64::from(6500 + draw.below(6000)));
    moves.push(Move::Call(later, Step::Tick));
    if draw.chance(30) {
        later = later + Millis(i64::from(draw.below(5000)));
        moves.push(Move::Call(
            later,
            Step::Act(Action::BubbleHover { on: true }),
        ));
    }
    if draw.chance(25) {
        later = later + Millis(i64::from(draw.below(5000)));
        let change = EnvironmentChange {
            discreet: Some(!world.discreet),
            ..EnvironmentChange::default()
        };
        moves.push(Move::Call(later, Step::Environment(change)));
    }
    later = later + Millis(i64::from(draw.below(60_000)));
    let target = if draw.chance(90) {
        id
    } else {
        WRONG_REQUEST.to_owned()
    };
    let last = match draw.below(10) {
        0..5 => Step::Act(Action::Decide {
            request_id: target,
            value: if draw.chance(50) {
                Verdict::Allow
            } else {
                Verdict::Deny
            },
        }),
        5..8 => Step::Act(Action::Answer {
            request_id: target,
            label: if !offered.is_empty() && draw.chance(80) {
                draw.pick(&offered).clone()
            } else {
                (*draw.pick(&LABELS)).to_owned()
            },
        }),
        _ => {
            let mut end = hook(draw, session);
            "RequestEnd".clone_into(&mut end.event);
            end.request_id = draw.chance(70).then_some(target);
            Step::Hook(end)
        }
    };
    moves.push(Move::Call(later, last));
    moves
}

fn peek(draw: &mut Draw, session: Sample, at: Millis) -> Vec<Move> {
    let first = match draw.below(4) {
        0 => Step::Command(Command::Test, Vec::new()),
        1 => wider_command(draw),
        2 => {
            let mut stop = hook(draw, session);
            "Stop".clone_into(&mut stop.event);
            stop.last_message = draw.pick(&DONE_MESSAGES).map(str::to_owned);
            Step::Hook(stop)
        }
        _ => Step::Tick,
    };
    let on = at + Millis(i64::from(draw.below(2000)));
    let off = on + Millis(i64::from(draw.below(30_000)));
    let last = if draw.chance(50) {
        Action::BubbleHover { on: false }
    } else {
        Action::BubbleClosed
    };
    vec![
        Move::Call(at, first),
        Move::Call(on, Step::Act(Action::BubbleHover { on: true })),
        Move::Call(off, Step::Act(last)),
    ]
}

fn nickname(draw: &mut Draw, session: Sample) -> Step {
    let name = match draw.below(6) {
        0 => String::new(),
        1 => draw.text(60),
        2 => draw.text(10),
        _ => (*draw.pick(&NICKNAMES)).to_owned(),
    };
    Step::Nickname(session.id.to_owned(), name)
}

fn titles(draw: &mut Draw, session: Sample, at: Millis) -> Vec<Move> {
    let title = if draw.chance(85) {
        (*draw.pick(&TITLES)).to_owned()
    } else {
        draw.text(40)
    };
    let mut moves = Vec::new();
    if draw.chance(40) {
        let again = Step::Title(session.id.to_owned(), title.clone());
        moves.push(Move::Call(at, again));
    }
    moves.push(Move::Call(at, Step::Title(session.id.to_owned(), title)));
    moves
}

fn watch(draw: &mut Draw, session: Sample, at: Millis, untimed: bool) -> Vec<Move> {
    let mut when = at;
    let mut moves = Vec::new();
    for _ in 0..2 + draw.below(3) {
        moves.push(Move::Call(when, wider_status(draw, session, when, untimed)));
        when = when + Millis(i64::from(120_000 + draw.below(480_000)));
    }
    moves
}

fn configure(draw: &mut Draw, library: &Library) -> Step {
    let settings = draw
        .chance(60)
        .then(|| draw_settings(draw, &library.defaults));
    let phrases = draw.chance(60).then(|| draw_phrases(draw, library));
    let format = draw.chance(50).then(|| draw_format(draw, &library.format));
    Step::Configure(settings, phrases, format)
}

fn restore(draw: &mut Draw, world: &World, target: Millis) -> Vec<Move> {
    let at = target + Millis(i64::from(draw.below(4 * 3_600_000)));
    replay_block(draw, world, at, Some(Move::Restore(at)), hook)
}

fn replay_block(
    draw: &mut Draw,
    world: &World,
    at: Millis,
    head: Option<Move>,
    late: fn(&mut Draw, Sample) -> HookEvent,
) -> Vec<Move> {
    let mut moves: Vec<Move> = head.into_iter().collect();
    moves.push(Move::Call(at, Step::BeginReplay));
    moves.push(Move::Call(at, Step::Environment(world.environment())));
    for _ in 0..draw.below(6) {
        let session = *draw.pick(&SESSIONS);
        let when = at - Millis(i64::from(draw.below(3_600_000)));
        moves.push(Move::Call(when, Step::Hook(late(draw, session))));
    }
    for other in some(draw, 60) {
        moves.push(Move::Call(at, Step::Record(record(draw, other, at))));
    }
    moves.push(Move::Call(at, Step::Sync(pids(draw, 80))));
    moves.push(Move::Call(at, Step::EndReplay));
    moves
}
