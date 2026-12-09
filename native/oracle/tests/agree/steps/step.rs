use pacha_core::engine::{Action, BubbleClose, Command, Engine, EnvironmentChange, Verdict};
use pacha_core::reader::{HookEvent, ProcStat, RegistryEntry, Status};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::Format;
use pacha_core::time::Millis;
use serde_json::{Map, Value, json};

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
