use pacha_core::engine::{Action, BubbleClose, Command, Engine, EnvironmentChange, Verdict};
use pacha_core::reader::{HookEvent, Limit, ProcStat, ProcState, RegistryEntry, Status};
use pacha_core::time::Millis;
use pacha_oracle::Draw;
use serde_json::{Map, Value, json};

const HOUR: i64 = 3_600_000;

const SECRET: &str = "SECRETWORD";

const SESSIONS: [Sample; 5] = [
    Sample {
        id: "11111111-0000-4000-8000-000000000001",
        pid: 101,
    },
    Sample {
        id: "22222222-0000-4000-8000-000000000002",
        pid: 102,
    },
    Sample {
        id: "33333333-0000-4000-8000-000000000003",
        pid: 103,
    },
    Sample {
        id: "44444444-0000-4000-8000-000000000004",
        pid: 104,
    },
    Sample {
        id: "55555555-0000-4000-8000-000000000005",
        pid: 105,
    },
];

const EVENTS: [&str; 9] = [
    "UserPromptSubmit",
    "PermissionRequest",
    "Notification",
    "Stop",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SessionStart",
    "FutureEvent",
];

const MESSAGES: [Option<&str>; 7] = [
    Some("I am done SECRETWORD."),
    Some("Shall we go on with SECRETWORD?"),
    Some("There.\n\nDo you approve? (yes/no)"),
    Some("Plan:\n- a\n- b\n\nWhich option SECRETWORD?\n- 1\n- 2"),
    Some(""),
    None,
    Some("```\ncode\n```"),
];

const NOTIFICATIONS: [&str; 6] = [
    "permission_prompt",
    "idle_prompt",
    "elicitation_dialog",
    "agent_needs_input",
    "auth_success",
    "unknown",
];

const ERRORS: [&str; 3] = ["rate_limit", "server_error", "other"];

const STATUSES: [&str; 4] = ["busy", "idle", "waiting", "future-status"];

const WAITS: [Option<&str>; 4] = [
    Some("dialog open"),
    Some("input needed"),
    Some("permission prompt"),
    None,
];

const FOLDERS: [Option<&str>; 8] = [
    None,
    Some(""),
    Some("/"),
    Some("/home/u/session"),
    Some("C:\\Users\\u\\pacha"),
    Some("/home/u/pacha"),
    Some("/home/u/pacha/"),
    Some("/srv/notes"),
];

const NAMES: [&str; 5] = ["pacha", "pacha-2", "pacha-10", "notes-3", "session-1"];

const START_TIMES: [&str; 3] = ["1000", "1000", "9"];

const PROCESS_STATES: [ProcState; 3] = [ProcState::Running, ProcState::Stopped, ProcState::Missing];

const COMMANDS: [Option<Command>; 10] = [
    Some(Command::Test),
    Some(Command::Hello),
    None,
    Some(Command::Sick),
    None,
    Some(Command::Hookup),
    Some(Command::HookupUpdate),
    Some(Command::HookupLater),
    Some(Command::HookupDone),
    Some(Command::HookupFailed),
];

#[derive(Clone, Copy)]
struct Sample {
    id: &'static str,
    pid: u64,
}

pub(crate) enum Step {
    Hook(HookEvent),
    Record(RegistryEntry),
    Gone(u64),
    Sync(Vec<u64>),
    Process(u64, Option<ProcStat>),
    Status(Option<Status>),
    Act(Action),
    Command(Command, Vec<(String, String)>),
    Environment(EnvironmentChange),
    Refresh,
    BeginReplay,
    EndReplay,
    Tick,
}

impl Step {
    pub(crate) fn javascript(&self, at: Millis) -> Value {
        let mut op = match self {
            Step::Hook(event) => json!({"op": "hook", "event": event}),
            Step::Record(record) => json!({"op": "record", "record": record}),
            Step::Gone(pid) => json!({"op": "gone", "pid": pid}),
            Step::Sync(pids) => json!({"op": "sync", "pids": pids}),
            Step::Process(pid, info) => json!({"op": "process", "pid": pid, "info": info}),
            Step::Status(info) => json!({"op": "status", "info": info}),
            Step::Act(action) => json!({"op": "act", "action": action_object(action)}),
            Step::Command(command, vars) => json!({
                "op": "command",
                "name": command_name(*command),
                "vars": vars_object(vars),
            }),
            Step::Environment(change) => {
                json!({"op": "environment", "change": environment_object(change)})
            }
            Step::Refresh => json!({"op": "refresh"}),
            Step::BeginReplay => json!({"op": "beginReplay"}),
            Step::EndReplay => json!({"op": "endReplay"}),
            Step::Tick => json!({"op": "tick"}),
        };
        if let Some(object) = op.as_object_mut() {
            object.insert("at".to_owned(), json!(at));
        }
        op
    }

    pub(crate) fn apply(&self, engine: &mut Engine, at: Millis) {
        match self {
            Step::Hook(event) => engine.hook_event(event, at),
            Step::Record(record) => engine.registry_record(record, at),
            Step::Gone(pid) => engine.registry_gone(*pid, at),
            Step::Sync(pids) => engine.registry_sync(pids, at),
            Step::Process(pid, info) => engine.process_info(*pid, info.as_ref(), at),
            Step::Status(info) => engine.status_info(info.as_ref(), &utc_offset, at),
            Step::Act(action) => engine.action(action, at),
            Step::Command(command, vars) => {
                let vars: Vec<(&str, &str)> = vars
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_str()))
                    .collect();
                engine.command(*command, &vars, at);
            }
            Step::Environment(change) => engine.set_environment(change, at),
            Step::Refresh => engine.request_refresh(at),
            Step::BeginReplay => engine.begin_replay(),
            Step::EndReplay => engine.end_replay(at),
            Step::Tick => engine.tick(at),
        }
    }
}

fn utc_offset(at: Millis) -> i32 {
    if at.0.div_euclid(3_600_000).rem_euclid(2) == 0 {
        330
    } else {
        -150
    }
}

fn action_object(action: &Action) -> Value {
    match action {
        Action::Seen { session_id } => json!({"type": "seen", "sessionId": session_id}),
        Action::SeenAll => json!({"type": "seenAll"}),
        Action::Decide { request_id, value } => json!({
            "type": "decide",
            "requestId": request_id,
            "value": match value {
                Verdict::Allow => "allow",
                Verdict::Deny => "deny",
            },
        }),
        Action::Answer { request_id, label } => {
            json!({"type": "answer", "requestId": request_id, "label": label})
        }
        Action::BubbleClosed => json!({"type": "bubbleClosed"}),
        Action::Pet => json!({"type": "pet"}),
        Action::BubbleHover { on } => json!({"type": "bubbleHover", "on": on}),
    }
}

fn command_name(command: Command) -> &'static str {
    match command {
        Command::Test => "test",
        Command::Hello => "hello",
        Command::Sick => "sick",
        Command::Hookup => "hookup",
        Command::HookupUpdate => "hookupUpdate",
        Command::HookupLater => "hookupLater",
        Command::HookupDone => "hookupDone",
        Command::HookupFailed => "hookupFailed",
    }
}

fn vars_object(vars: &[(String, String)]) -> Value {
    Value::Object(
        vars.iter()
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect(),
    )
}

fn environment_object(change: &EnvironmentChange) -> Value {
    let mut object = Map::new();
    let flags = [
        ("quiet", change.quiet),
        ("discreet", change.discreet),
        ("sick", change.sick),
    ];
    for (name, flag) in flags {
        if let Some(flag) = flag {
            object.insert(name.to_owned(), json!(flag));
        }
    }
    if let Some(close) = change.close {
        let close = match close {
            BubbleClose::Auto => json!("auto"),
            BubbleClose::Never => Value::Null,
            BubbleClose::After(after) => json!(after),
        };
        object.insert("closeMs".to_owned(), close);
    }
    Value::Object(object)
}

#[expect(
    clippy::large_enum_variant,
    reason = "a move is drawn, played once and dropped, so its size costs nothing"
)]
pub(crate) enum Move {
    Call(Millis, Step),
    Restore(Millis),
}

pub(crate) struct World {
    pub(crate) at: Millis,
    pub(crate) quiet: bool,
    pub(crate) discreet: bool,
    pub(crate) sick: bool,
}

impl World {
    pub(crate) fn follow(&mut self, step: &Step) {
        let Step::Environment(change) = step else {
            return;
        };
        if let Some(quiet) = change.quiet {
            self.quiet = quiet;
        }
        if let Some(discreet) = change.discreet {
            self.discreet = discreet;
        }
        if let Some(sick) = change.sick {
            self.sick = sick;
        }
    }

    pub(crate) fn environment(&self) -> EnvironmentChange {
        EnvironmentChange {
            quiet: Some(self.quiet),
            discreet: Some(self.discreet),
            sick: Some(self.sick),
            close: Some(BubbleClose::Auto),
        }
    }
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
    (at, vec![Move::Call(at, step)])
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the times of the draw stay far below 2^53, where a number is exact"
)]
fn stamp(at: Millis) -> f64 {
    at.0 as f64
}

fn percent(draw: &mut Draw) -> f64 {
    f64::from(draw.below(10_001)) / 100.0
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
    let context_pct = draw.chance(80).then(|| percent(draw));
    let five_hour = draw.chance(80).then(|| Limit {
        pct: percent(draw),
        resets_at: draw.chance(90).then(|| stamp(window)),
    });
    let seven_day = draw.chance(50).then(|| Limit {
        pct: if draw.chance(20) {
            100.0
        } else {
            percent(draw)
        },
        resets_at: Some(stamp(at + Millis(24 * HOUR))),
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

fn restore(draw: &mut Draw, world: &World, target: Millis) -> Vec<Move> {
    let at = target + Millis(i64::from(draw.below(4 * 3_600_000)));
    let mut moves = vec![
        Move::Restore(at),
        Move::Call(at, Step::BeginReplay),
        Move::Call(at, Step::Environment(world.environment())),
    ];
    for _ in 0..draw.below(6) {
        let session = *draw.pick(&SESSIONS);
        let when = at - Millis(i64::from(draw.below(3_600_000)));
        moves.push(Move::Call(when, Step::Hook(hook(draw, session))));
    }
    for other in some(draw, 60) {
        moves.push(Move::Call(at, Step::Record(record(draw, other, at))));
    }
    moves.push(Move::Call(at, Step::Sync(pids(draw, 80))));
    moves.push(Move::Call(at, Step::EndReplay));
    moves
}
