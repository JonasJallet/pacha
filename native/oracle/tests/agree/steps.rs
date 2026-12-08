use crate::settings::{defaults, format, phrases};
use pacha_core::engine::{Action, BubbleClose, Command, Engine, EnvironmentChange, Verdict};
use pacha_core::reader::{
    HookEvent, Limit, Line, ProcStat, ProcState, Question, RegistryEntry, Request, RequestKind,
    Status, Tone,
};
use pacha_core::settings::{Phrases, Settings, merge_phrases, merge_settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use pacha_oracle::{Draw, any_value};
use serde_json::{Map, Value, json};

const HOUR: i64 = 3_600_000;

const FIVE_HOURS: i64 = 5 * HOUR;

const DAY: i64 = 24 * HOUR;

const T0: Millis = Millis(1_800_000_000_000);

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

const WIDER_EVENTS: [&str; 12] = [
    "UserPromptSubmit",
    "PermissionRequest",
    "PermissionRequest",
    "Notification",
    "Stop",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "SessionStart",
    "RequestEnd",
    "RequestEnd",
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

const DONE_MESSAGES: [Option<&str>; 4] = [
    Some("I am done SECRETWORD."),
    Some("All set 🐱, the build passes."),
    Some(""),
    None,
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

const ALL_COMMANDS: [Command; 8] = [
    Command::Test,
    Command::Hello,
    Command::Sick,
    Command::Hookup,
    Command::HookupUpdate,
    Command::HookupLater,
    Command::HookupDone,
    Command::HookupFailed,
];

const REQUEST_IDS: [&str; 4] = ["r1", "r2", "r3", "r4"];

const WRONG_REQUEST: &str = "r9";

const REQUEST_KINDS: [RequestKind; 6] = [
    RequestKind::Question,
    RequestKind::Plan,
    RequestKind::Command,
    RequestKind::Edit,
    RequestKind::Write,
    RequestKind::Other,
];

const TONES: [Tone; 4] = [Tone::Plain, Tone::Muted, Tone::Removed, Tone::Added];

const LABELS: [&str; 5] = ["Yes", "No", "Maybe 🐱", "", "Later"];

const TOOLS: [Option<&str>; 5] = [Some("Bash"), Some("Edit"), Some("Write 🐱"), Some(""), None];

const TITLES: [&str; 8] = [
    "",
    "  \n ",
    "Fix the build",
    "Fix the build",
    "First line\nsecond line",
    "Refactor 🐱 the cat",
    "\u{3000}spaced\u{a0}title ",
    "A rather long title that goes on and on 🐾 past the cut",
];

const NICKNAMES: [&str; 4] = [
    "🐱",
    "👍🏽🐾🐈\u{200d}⬛",
    "Le chat 🐱 de la maison au nom bien trop long pour la bulle",
    "minou",
];

const CLOSE_CHOICES: [i64; 7] = [5000, 10_000, 20_000, 30_000, 60_000, 120_000, 180_000];

const TONE_GROUPS: [&str; 2] = ["polite", "sober"];

const PLAIN_GROUPS: [&str; 3] = ["labels", "reasons", "buttons"];

const SETTING_RANGES: [(&str, u32, u32); 14] = [
    ("settleMs", 0, 2000),
    ("gapMs", 0, 3000),
    ("bubbleMs", 500, 10_000),
    ("bubbleMsPerChar", 0, 100),
    ("bubbleMaxMs", 500, 20_000),
    ("stickyMaxMs", 1000, 90_000),
    ("requestWaitMs", 1000, 600_000),
    ("decisionResultMs", 0, 3000),
    ("staleMs", 1000, 1_200_000),
    ("doneRestMs", 1000, 2_400_000),
    ("forgottenMs", 60_000, 7_200_000),
    ("forgottenGapMs", 0, 3_600_000),
    ("quotaHigh", 40, 100),
    ("contextHigh", 40, 100),
];

const SETTING_TONES: [&str; 4] = ["polite", "sober", "labels", "zz"];

const PIECES: [&str; 14] = [
    "{name}",
    "{n}",
    "{reason}",
    "{inconnu}",
    "{duration}",
    "{time}",
    "{pct}",
    "🐱",
    "👍🏽",
    "\u{a0}",
    "\u{3000}",
    "\u{2028}",
    " ",
    "{tool}",
];

const FORMAT_WORDS: [(&str, &[&str]); 7] = [
    ("now", &["à l'instant 🐱", "", "now"]),
    ("minutes", &["{m} min", "{m}′", "{m} 🐾", "{mm}{m}"]),
    ("hours", &["{h} h {mm}", "{h}:{mm}", "{h} 🐱 {mm}"]),
    ("dayHours", &["{d} j {h} h", "{d}d{h}h"]),
    ("days", &["{d} j", "{d} 🌙"]),
    ("list", &[", ", " · ", "、", " 🐱 ", ""]),
    ("detail", &[": ", " — ", " 🐾 ", ""]),
];

const QUOTES: [[&str; 2]; 4] = [
    ["🐱 ", " 🐾"],
    ["«\u{a0}", "\u{a0}»"],
    ["👉", "👈"],
    ["", ""],
];

const UNKNOWN_STATES: [&str; 5] = ["asleep", "Busy", "", "waiting", "gone"];

const TIME_KEYS: [&str; 9] = [
    "since",
    "lastEventAt",
    "dueAt",
    "createdAt",
    "resetsAt",
    "at",
    "quotaBackAt",
    "quotaBackDoneFor",
    "lastForgottenAt",
];

const COUNT_KEYS: [&str; 7] = [
    "background",
    "shown",
    "stage",
    "attentionPeak",
    "pid",
    "priority",
    "sequence",
];

const SHARE_KEYS: [&str; 5] = ["pct", "contextPct", "contextStep", "cost", "step"];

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
    Nickname(String, String),
    Title(String, String),
    Configure(
        Option<Map<String, Value>>,
        Option<Map<String, Value>>,
        Option<Map<String, Value>>,
    ),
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
            Step::Nickname(id, name) => json!({"op": "nickname", "sessionId": id, "name": name}),
            Step::Title(id, title) => json!({"op": "title", "sessionId": id, "title": title}),
            Step::Configure(settings, phrases, format) => json!({
                "op": "configure",
                "settings": settings,
                "phrases": phrases,
                "format": format,
            }),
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
            Step::Nickname(id, name) => engine.set_nickname(id, name),
            Step::Title(id, title) => engine.session_title(id, title, at),
            Step::Configure(settings, phrases, format) => engine.configure(
                settings.as_ref().and_then(Settings::read),
                phrases.as_ref().map(Phrases::read),
                format.as_ref().map(read_format),
            ),
        }
    }
}

pub(crate) fn read_format(format: &Map<String, Value>) -> Format {
    Format::read(&Value::Object(format.clone()))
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
    Damaged(Millis, Vec<Damage>),
}

pub(crate) struct World {
    pub(crate) at: Millis,
    pub(crate) quiet: bool,
    pub(crate) discreet: bool,
    pub(crate) sick: bool,
    pub(crate) close: BubbleClose,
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
        if let Some(close) = change.close {
            self.close = close;
        }
    }

    pub(crate) fn environment(&self) -> EnvironmentChange {
        EnvironmentChange {
            quiet: Some(self.quiet),
            discreet: Some(self.discreet),
            sick: Some(self.sick),
            close: Some(self.close),
        }
    }
}

pub(crate) struct Library {
    defaults: Map<String, Value>,
    phrases: Map<String, Value>,
    format: Map<String, Value>,
    keys: Vec<String>,
}

impl Library {
    pub(crate) fn shipped() -> Library {
        let phrases = phrases();
        let keys = phrases
            .get("sober")
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |group| group.keys().cloned().collect());
        Library {
            defaults: defaults(),
            phrases,
            format: format(),
            keys,
        }
    }

    pub(crate) fn keys(&self) -> &[String] {
        &self.keys
    }
}

pub(crate) struct Plan<'a> {
    pub(crate) library: &'a Library,
    pub(crate) untimed: bool,
}

pub(crate) struct Tables {
    pub(crate) settings: Map<String, Value>,
    pub(crate) phrases: Map<String, Value>,
    pub(crate) format: Map<String, Value>,
}

pub(crate) fn draw_world(draw: &mut Draw, library: &Library) -> Tables {
    let settings = draw_settings(draw, &library.defaults);
    let phrases = draw_phrases(draw, library);
    let format = draw_format(draw, &library.format);
    Tables {
        settings,
        phrases,
        format,
    }
}

fn ranged(draw: &mut Draw, low: u32, high: u32) -> u32 {
    low + draw.below(high - low + 1)
}

fn delays(draw: &mut Draw) -> Value {
    let mut list: Vec<u32> = (0..draw.below(5))
        .map(|_| ranged(draw, 1000, 600_000))
        .collect();
    if draw.chance(50) {
        list.sort_unstable();
    }
    json!(list)
}

fn steps(draw: &mut Draw) -> Value {
    let list: Vec<u32> = (0..draw.below(5)).map(|_| ranged(draw, 1, 100)).collect();
    json!(list)
}

fn draw_settings(draw: &mut Draw, defaults: &Map<String, Value>) -> Map<String, Value> {
    let mut user = Map::new();
    for (key, low, high) in SETTING_RANGES {
        if draw.chance(70) {
            user.insert(key.to_owned(), json!(ranged(draw, low, high)));
        }
    }
    if draw.chance(80) {
        user.insert("tone".to_owned(), json!(*draw.pick(&SETTING_TONES)));
    }
    if draw.chance(70) {
        let remind = json!({
            "permission": delays(draw),
            "question": delays(draw),
            "failed": delays(draw),
        });
        user.insert("remind".to_owned(), remind);
    }
    if draw.chance(60) {
        let quota_steps = json!({"fiveHour": steps(draw), "sevenDay": steps(draw)});
        user.insert("quotaSteps".to_owned(), quota_steps);
    }
    if draw.chance(60) {
        user.insert("contextSteps".to_owned(), steps(draw));
    }
    merge_settings(defaults, &Value::Object(user))
}

fn retouched_text(draw: &mut Draw) -> String {
    let mut text = String::new();
    for _ in 0..=draw.below(4) {
        if draw.chance(50) {
            text.push_str(draw.pick(&PIECES));
        } else {
            text.push_str(&draw.text(8));
        }
    }
    text
}

fn not_text(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => Value::Null,
        1 => json!(draw.below(10)),
        2 => json!(true),
        3 => json!([]),
        4 => json!({"a": "b"}),
        _ => json!(2.5),
    }
}

fn tone_item(draw: &mut Draw) -> Value {
    match draw.below(6) {
        0 => json!(""),
        1 => json!("  "),
        2 => not_text(draw),
        _ => json!(retouched_text(draw)),
    }
}

fn tone_value(draw: &mut Draw) -> Value {
    match draw.below(5) {
        0 | 1 => json!(retouched_text(draw)),
        2 | 3 => Value::Array((0..draw.below(4)).map(|_| tone_item(draw)).collect()),
        _ => not_text(draw),
    }
}

fn group_mut<'a>(
    phrases: &'a mut Map<String, Value>,
    group: &str,
) -> Option<&'a mut Map<String, Value>> {
    phrases.get_mut(group).and_then(Value::as_object_mut)
}

fn draw_phrases(draw: &mut Draw, library: &Library) -> Map<String, Value> {
    let mut base = library.phrases.clone();
    for key in &library.keys {
        match draw.below(100) {
            0..7 => {
                for group in TONE_GROUPS {
                    if let Some(entries) = group_mut(&mut base, group) {
                        entries.shift_remove(key);
                    }
                }
            }
            7..12 => {
                if let Some(entries) = group_mut(&mut base, "polite") {
                    entries.shift_remove(key);
                }
            }
            12..32 => {
                let group = if draw.chance(50) { "polite" } else { "sober" };
                let value = tone_value(draw);
                if let Some(entries) = group_mut(&mut base, group) {
                    entries.insert(key.clone(), value);
                }
            }
            _ => {}
        }
    }
    for group in PLAIN_GROUPS {
        let names: Vec<String> = base
            .get(group)
            .and_then(Value::as_object)
            .map_or_else(Vec::new, |entries| entries.keys().cloned().collect());
        let empty = if group == "buttons" { 35 } else { 15 };
        for name in names {
            let value = match draw.below(100) {
                chosen if chosen < empty => json!(""),
                chosen if chosen < empty + 10 => json!(retouched_text(draw)),
                _ => continue,
            };
            if let Some(entries) = group_mut(&mut base, group) {
                entries.insert(name, value);
            }
        }
    }
    let user = phrases_user(draw, &library.keys);
    merge_phrases(&base, &user)
}

fn phrases_user(draw: &mut Draw, keys: &[String]) -> Value {
    if draw.chance(50) || keys.is_empty() {
        return Value::Null;
    }
    let mut tone = Map::new();
    for _ in 0..=draw.below(3) {
        let key = draw.pick(keys).clone();
        tone.insert(key, json!(retouched_text(draw)));
    }
    let group = *draw.pick(&TONE_GROUPS);
    let mut user = Map::new();
    user.insert(group.to_owned(), Value::Object(tone));
    user.insert("labels".to_owned(), json!({"busy": retouched_text(draw)}));
    Value::Object(user)
}

fn draw_format(draw: &mut Draw, shipped: &Map<String, Value>) -> Map<String, Value> {
    let mut format = if draw.chance(20) {
        Map::new()
    } else {
        shipped.clone()
    };
    for (key, words) in FORMAT_WORDS {
        match draw.below(10) {
            0 => {
                format.shift_remove(key);
            }
            1 => {
                format.insert(key.to_owned(), not_text(draw));
            }
            2 | 3 => {
                format.insert(key.to_owned(), json!(*draw.pick(words)));
            }
            _ => {}
        }
    }
    match draw.below(6) {
        0 => {
            format.shift_remove("quote");
        }
        1 => {
            let broken = match draw.below(4) {
                0 => json!(["«"]),
                1 => json!(["«", 1]),
                2 => json!("« »"),
                _ => json!(["«", "»", "!"]),
            };
            format.insert("quote".to_owned(), broken);
        }
        2 | 3 => {
            format.insert("quote".to_owned(), json!(*draw.pick(&QUOTES)));
        }
        _ => {}
    }
    if draw.chance(10) {
        format.insert("other".to_owned(), json!("x"));
    }
    format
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
    let seven_day = draw.chance(50).then(|| Limit {
        pct: if draw.chance(15) {
            100.0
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

#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    area: u32,
    index: u32,
    key: u32,
}

#[derive(Debug)]
pub(crate) enum Damage {
    Removed(Spot),
    Retyped(Spot, Value, u32),
    UnknownState(u32, &'static str),
    Version,
    NotSessions(Value),
    WrongKind(u32, u32),
    Duplicate(u32, u32),
    Decimal(u32),
}

fn damages(draw: &mut Draw) -> Vec<Damage> {
    (0..=draw.below(4)).map(|_| damage(draw)).collect()
}

fn spot(draw: &mut Draw) -> Spot {
    Spot {
        area: draw.below(10),
        index: draw.next(),
        key: draw.next(),
    }
}

fn damage(draw: &mut Draw) -> Damage {
    match draw.below(100) {
        0..20 => Damage::Removed(spot(draw)),
        20..40 => {
            let place = spot(draw);
            let value = any_value(draw, 2);
            let value = calmed(draw, value, 0);
            Damage::Retyped(place, value, draw.next())
        }
        40..50 => Damage::UnknownState(draw.next(), draw.pick(&UNKNOWN_STATES)),
        50..54 => Damage::Version,
        54..58 => Damage::NotSessions(match draw.below(5) {
            0 => json!({}),
            1 => json!("sessions"),
            2 => json!(1),
            3 => Value::Null,
            _ => json!({"0": {"id": "11111111-0000-4000-8000-000000000001", "state": "busy"}}),
        }),
        58..74 => Damage::WrongKind(draw.next(), draw.next()),
        74..86 => Damage::Duplicate(draw.next(), draw.next()),
        _ => Damage::Decimal(draw.next()),
    }
}

fn calmed(draw: &mut Draw, value: Value, depth: u32) -> Value {
    match value {
        Value::Number(_) if depth > 0 => json!(draw.below(100) + 1),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| calmed(draw, item, depth + 1))
                .collect(),
        ),
        Value::Object(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, item)| {
                    let item = calmed(draw, item, depth + 1);
                    (key, item)
                })
                .collect(),
        ),
        other => other,
    }
}

fn nth(count: usize, choice: u32) -> Option<usize> {
    usize::try_from(choice).ok()?.checked_rem(count)
}

fn item(list: Option<&mut Value>, choice: u32) -> Option<&mut Map<String, Value>> {
    let items = list?.as_array_mut()?;
    let index = nth(items.len(), choice)?;
    items.get_mut(index)?.as_object_mut()
}

impl Spot {
    fn object(self, snapshot: &mut Value) -> Option<&mut Map<String, Value>> {
        match self.area {
            0 => snapshot.as_object_mut(),
            1..=5 => item(snapshot.get_mut("sessions"), self.index),
            6..=8 => item(snapshot.get_mut("notices"), self.index),
            _ => {
                let name = if self.index.is_multiple_of(2) {
                    "fiveHour"
                } else {
                    "sevenDay"
                };
                snapshot.get_mut("quota")?.get_mut(name)?.as_object_mut()
            }
        }
    }

    fn find(self, snapshot: &mut Value) -> Option<(&mut Map<String, Value>, String)> {
        let object = self.object(snapshot)?;
        let index = nth(object.len(), self.key)?;
        let key = object.keys().nth(index)?.clone();
        Some((object, key))
    }
}

fn ranged_number(key: &str, choice: u32) -> Value {
    if TIME_KEYS.contains(&key) {
        let offset = (i64::from(choice) - 2_147_483_648) * 146;
        json!(T0.0 + offset)
    } else if COUNT_KEYS.contains(&key) {
        json!(choice % 2_147_483_648)
    } else if SHARE_KEYS.contains(&key) {
        json!(f64::from(choice % 10_001) / 100.0)
    } else if key == "version" {
        json!(1 + choice % 2)
    } else {
        json!(choice % 100)
    }
}

fn wrong_kind(current: Option<&Value>, choice: u32) -> Value {
    let candidates = [
        json!("permission"),
        json!("question"),
        json!("failed"),
        json!("done"),
        json!("Done"),
        json!("quota"),
        json!(""),
        Value::Null,
        json!(3),
        json!(true),
    ];
    let left: Vec<&Value> = candidates
        .iter()
        .filter(|candidate| Some(*candidate) != current)
        .collect();
    nth(left.len(), choice)
        .and_then(|index| left.get(index))
        .map_or(Value::Null, |kind| (*kind).clone())
}

fn whole_numbers(value: &mut Value, target: usize, seen: &mut usize) -> bool {
    match value {
        Value::Number(number) if number.is_u64() || number.is_i64() => {
            if *seen == target {
                *value = number.as_f64().map_or(Value::Null, |whole| json!(whole));
                return true;
            }
            *seen += 1;
            false
        }
        Value::Array(items) => items
            .iter_mut()
            .any(|item| whole_numbers(item, target, seen)),
        Value::Object(entries) => entries
            .values_mut()
            .any(|item| whole_numbers(item, target, seen)),
        _ => false,
    }
}

impl Damage {
    pub(crate) fn apply(&self, snapshot: &mut Value) {
        match self {
            Damage::Removed(spot) => {
                if let Some((object, key)) = spot.find(snapshot) {
                    object.shift_remove(&key);
                }
            }
            Damage::Retyped(spot, value, choice) => {
                if let Some((object, key)) = spot.find(snapshot) {
                    let value = if value.is_number() {
                        ranged_number(&key, *choice)
                    } else {
                        value.clone()
                    };
                    object.insert(key, value);
                }
            }
            Damage::UnknownState(choice, state) => {
                if let Some(session) = item(snapshot.get_mut("sessions"), *choice) {
                    session.insert("state".to_owned(), json!(state));
                }
            }
            Damage::Version => {
                if let Some(root) = snapshot.as_object_mut() {
                    root.insert("version".to_owned(), json!(2));
                }
            }
            Damage::NotSessions(value) => {
                if let Some(root) = snapshot.as_object_mut() {
                    root.insert("sessions".to_owned(), value.clone());
                }
            }
            Damage::WrongKind(index, choice) => {
                if let Some(notice) = item(snapshot.get_mut("notices"), *index) {
                    let kind = wrong_kind(notice.get("kind"), *choice);
                    notice.insert("kind".to_owned(), kind);
                }
            }
            Damage::Duplicate(first, second) => duplicate(snapshot, *first, *second),
            Damage::Decimal(choice) => {
                let mut count = 0;
                whole_numbers(snapshot, usize::MAX, &mut count);
                if let Some(target) = nth(count, *choice) {
                    whole_numbers(snapshot, target, &mut 0);
                }
            }
        }
    }
}

fn duplicate(snapshot: &mut Value, first: u32, second: u32) {
    let Some(sessions) = snapshot.get_mut("sessions").and_then(Value::as_array_mut) else {
        return;
    };
    let count = sessions.len();
    let Some(from) = nth(count, first) else {
        return;
    };
    let Some(source) = sessions.get(from).cloned() else {
        return;
    };
    if count == 1 {
        sessions.push(source);
        return;
    }
    let Some(shift) = nth(count - 1, second) else {
        return;
    };
    let to = if shift >= from { shift + 1 } else { shift };
    let id = source.get("id").cloned().unwrap_or_default();
    if let Some(target) = sessions.get_mut(to).and_then(Value::as_object_mut) {
        target.insert("id".to_owned(), id);
    }
}
