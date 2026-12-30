use crate::basics;
pub use crate::card::{FLAG_ROOM, FOLDER_ROOM, QUESTION_ROOM, buttons_fit};
use crate::card::{PATHS, describe_request};
use crate::ids::{RequestId, SessionId};
use crate::text::{end_of, exact, exact_name, folder_of, is_windows_path, one_line, truncate};
use serde::Serialize;
use serde_json::{Map, Value};
use std::ops::Range;

const MAX_TITLE_REPEATS: usize = 400;
const QUOTE: u16 = 0x22;
const COLON: u16 = 0x3a;
const COMMA: u16 = 0x2c;
const OPEN_BRACE: u16 = 0x7b;
const BACKSLASH: u16 = 0x5c;
const MAX_FIELD: usize = 400;
const MAX_MESSAGE: usize = 4000;
const MAX_COMMAND: usize = 40;
pub const HOOK_CAP: usize = 250_000;
pub(crate) const SANDBOX: &str = "dangerouslyDisableSandbox";
pub const WAYS_OUT_OF_THE_SANDBOX: [&str; 4] = [
    SANDBOX,
    "wantsUnfiltered",
    "wantsLocalPorts",
    "allowed_domains",
];
pub const FIELDS_ALWAYS_KEPT: [&str; 5] = ["command", "file_path", "notebook_path", "path", "url"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub pid: u64,
    pub session_id: SessionId,
    pub cwd: Option<String>,
    pub name: Option<String>,
    pub name_source: Option<String>,
    pub status: Option<String>,
    pub waiting_for: Option<String>,
    pub status_updated_at: Option<f64>,
    pub proc_start: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limit {
    pub pct: f64,
    pub resets_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub session_id: SessionId,
    pub session_name: Option<String>,
    pub context_pct: Option<f64>,
    pub five_hour: Option<Limit>,
    pub seven_day: Option<Limit>,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProcState {
    Running,
    Stopped,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcStat {
    pub state: ProcState,
    pub start_time: String,
    pub ppid: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[expect(
    clippy::large_enum_variant,
    reason = "a hook is read once per event and handed over whole, so its size costs nothing"
)]
pub enum Hook {
    Command(PachaCommand),
    Event(HookEvent),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PachaCommand {
    pub command: String,
    pub argument: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookEvent {
    pub event: String,
    pub session_id: SessionId,
    pub cwd: Option<String>,
    pub title: Option<String>,
    pub source: Option<String>,
    pub reason: Option<String>,
    pub notification_type: Option<String>,
    pub message: Option<String>,
    pub tool: Option<String>,
    pub tool_detail: String,
    pub last_message: Option<String>,
    pub background_tasks: u32,
    pub background_agents: u32,
    pub error: Option<String>,
    pub error_details: Option<String>,
    pub partial: bool,
    pub request_id: Option<RequestId>,
    pub request: Option<Request>,
    #[serde(skip)]
    pub relative_path: bool,
    #[serde(skip)]
    pub from_agent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub kind: RequestKind,
    pub lines: Vec<Line>,
    pub questions: Vec<Question>,
    pub truncated: bool,
    #[serde(skip)]
    pub text_at: Option<Range<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestKind {
    Question,
    Plan,
    Command,
    Edit,
    Write,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Plain,
    Muted,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub question: String,
    pub labels: Vec<Label>,
    pub multi_select: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub shown: String,
    pub sent: String,
}

pub(crate) enum Reading {
    Nothing,
    Broken,
    Data(Map<String, Value>),
}

pub(crate) fn text(value: Option<&Value>, max: usize) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(basics::head(text, max).to_owned()),
        _ => None,
    }
}

fn marked_text(value: Option<&Value>, max: usize) -> Option<String> {
    string(value).map(|text| truncate(text, max))
}

pub(crate) fn number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64().filter(|number| number.is_finite()),
        _ => None,
    }
}

pub(crate) fn read(source: &str) -> Reading {
    if basics::trim(source).is_empty() {
        return Reading::Nothing;
    }
    match basics::parse(source) {
        Some(Value::Object(map)) => Reading::Data(map),
        Some(Value::Array(_)) => Reading::Data(Map::new()),
        Some(_) => Reading::Nothing,
        None => Reading::Broken,
    }
}

fn whole_pid(value: Option<&Value>) -> Option<u64> {
    let pid = number(value)?;
    if pid > 0.0 && pid <= basics::MAX_EXACT {
        basics::whole(pid).and_then(|pid| u64::try_from(pid).ok())
    } else {
        None
    }
}

fn filled<T: From<String>>(text: Option<String>) -> Option<T> {
    text.filter(|id| !id.is_empty()).map(T::from)
}

pub fn parse_registry(source: &str) -> Option<RegistryEntry> {
    let Reading::Data(data) = read(source) else {
        return None;
    };
    let session_id = filled(text(data.get("sessionId"), 80))?;
    let pid = whole_pid(data.get("pid"))?;
    let proc_start = match data.get("procStart") {
        None | Some(Value::Null) => None,
        Some(value) => Some(basics::slice_units(&basics::to_text(value), 40)),
    };
    Some(RegistryEntry {
        pid,
        session_id,
        cwd: text(data.get("cwd"), 1000),
        name: text(data.get("name"), 200),
        name_source: text(data.get("nameSource"), 40),
        status: text(data.get("status"), 40),
        waiting_for: text(data.get("waitingFor"), 80),
        status_updated_at: number(data.get("statusUpdatedAt")),
        proc_start,
        kind: text(data.get("kind"), 40),
    })
}

pub(crate) fn inner<'a>(value: Option<&'a Value>, name: &str) -> Option<&'a Value> {
    value?.as_object()?.get(name)
}

fn limit(value: Option<&Value>) -> Option<Limit> {
    let pct = number(inner(value, "used_percentage"))?;
    let resets_at = number(inner(value, "resets_at")).map(|resets| resets * 1000.0);
    Some(Limit { pct, resets_at })
}

pub fn parse_status(source: &str) -> Option<Status> {
    let Reading::Data(data) = read(source) else {
        return None;
    };
    let session_id = filled(text(data.get("session_id"), 80))?;
    let limits = data.get("rate_limits");
    Some(Status {
        session_id,
        session_name: text(data.get("session_name"), 200),
        context_pct: number(inner(data.get("context_window"), "used_percentage")),
        five_hour: limit(inner(limits, "five_hour")),
        seven_day: limit(inner(limits, "seven_day")),
        cost: number(inner(data.get("cost"), "total_cost_usd")),
    })
}

fn is_unit_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(basics::is_space)
}

fn skip_spaces(units: &[u16], mut at: usize) -> usize {
    while units.get(at).copied().is_some_and(is_unit_space) {
        at += 1;
    }
    at
}

fn expect(units: &[u16], at: usize, wanted: &[u16]) -> Option<usize> {
    let end = at.checked_add(wanted.len())?;
    (units.get(at..end)? == wanted).then_some(end)
}

fn is_line_end(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

fn quoted_key(name: &str) -> Vec<u16> {
    format!("\"{name}\"").encode_utf16().collect()
}

fn quoted_at(
    units: &[u16],
    start: usize,
    key: &[u16],
    least: usize,
    most: usize,
) -> Option<(usize, usize)> {
    let mut at = expect(units, start, key)?;
    at = skip_spaces(units, at);
    at = expect(units, at, &[COLON])?;
    at = skip_spaces(units, at);
    at = expect(units, at, &[QUOTE])?;
    let begin = at;
    let mut count = 0;
    while count < most {
        match units.get(at).copied() {
            None | Some(QUOTE) => break,
            Some(BACKSLASH) => match units.get(at + 1).copied() {
                Some(next) if !is_line_end(next) => at += 2,
                _ => break,
            },
            Some(_) => at += 1,
        }
        count += 1;
    }
    if count < least || units.get(at) != Some(&QUOTE) {
        return None;
    }
    Some((begin, at))
}

fn raw_text(units: &[u16], begin: usize, end: usize) -> Option<String> {
    String::from_utf16(units.get(begin..end)?).ok()
}

pub fn last_ai_title(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let key = quoted_key("aiTitle");
    let mut found: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < units.len() {
        if let Some((begin, end)) = quoted_at(&units, at, &key, 1, MAX_TITLE_REPEATS) {
            found = Some((begin, end));
            at = end + 1;
        } else {
            at += 1;
        }
    }
    let (begin, end) = found?;
    let raw = raw_text(&units, begin, end)?;
    let decoded = basics::parse(&format!("\"{raw}\""))?;
    let title = one_line(decoded.as_str()?);
    if title.is_empty() { None } else { Some(title) }
}

fn opens(unit: u16) -> bool {
    matches!(unit, 0x5b | OPEN_BRACE)
}

fn closes(unit: u16) -> bool {
    matches!(unit, 0x5d | 0x7d)
}

fn after_string(units: &[u16], start: usize) -> Option<usize> {
    let mut at = start + 1;
    loop {
        match *units.get(at)? {
            QUOTE => break,
            BACKSLASH => at += 2,
            _ => at += 1,
        }
    }
    let next = units.get(skip_spaces(units, at + 1)).copied();
    next.is_none_or(|next| matches!(next, COMMA | COLON) || closes(next))
        .then_some(at + 1)
}

fn own_keys(units: &[u16]) -> Vec<usize> {
    let mut keys = Vec::new();
    let mut at = skip_spaces(units, 0);
    if units.get(at) != Some(&OPEN_BRACE) {
        return keys;
    }
    let mut depth = 0_usize;
    let mut before = None;
    while let Some(unit) = units.get(at).copied() {
        if unit == QUOTE {
            if depth == 1 && matches!(before, Some(OPEN_BRACE | COMMA)) {
                keys.push(at);
            }
            let Some(end) = after_string(units, at) else {
                break;
            };
            at = end;
        } else {
            depth += usize::from(opens(unit));
            depth -= usize::from(closes(unit));
            at += 1;
        }
        if depth == 0 {
            break;
        }
        before = Some(unit);
        at = skip_spaces(units, at);
    }
    keys
}

fn field(units: &[u16], keys: &[usize], name: &str, most: usize) -> Option<String> {
    let key = quoted_key(name);
    let own = keys.iter().find(|at| expect(units, **at, &key).is_some())?;
    let (begin, end) = quoted_at(units, *own, &key, 0, most)?;
    after_string(units, begin.checked_sub(1)?)?;
    let raw = raw_text(units, begin, end)?;
    match basics::parse(&format!("\"{raw}\"")) {
        Some(Value::String(decoded)) => Some(decoded),
        _ => Some(raw),
    }
}

fn blank_event(session_id: SessionId) -> HookEvent {
    HookEvent {
        event: String::new(),
        session_id,
        cwd: None,
        title: None,
        source: None,
        reason: None,
        notification_type: None,
        message: None,
        tool: None,
        tool_detail: String::new(),
        last_message: None,
        background_tasks: 0,
        background_agents: 0,
        error: None,
        error_details: None,
        partial: false,
        request_id: None,
        request: None,
        relative_path: false,
        from_agent: false,
    }
}

fn salvage(source: &str) -> Option<Hook> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let keys = own_keys(&units);
    let head = keys.get(..1).unwrap_or_default();
    let own = |name: &str, most: usize| field(&units, &keys, name, most);
    let session_id = filled(own("session_id", 80))?;
    Some(Hook::Event(HookEvent {
        event: own("hook_event_name", 60).unwrap_or_default(),
        cwd: own("cwd", 1000),
        title: own("session_title", 200),
        notification_type: own("notification_type", 60),
        tool: own("tool_name", 80),
        error: own("error", 60),
        request_id: filled(field(&units, head, "pacha_request", 64)),
        from_agent: own("agent_id", 80).is_some_and(|agent| !agent.is_empty()),
        partial: true,
        ..blank_event(session_id)
    }))
}

pub(crate) fn string(value: Option<&Value>) -> Option<&str> {
    value?.as_str()
}

pub(crate) fn is_true(value: Option<&Value>) -> bool {
    value == Some(&Value::Bool(true))
}

pub(crate) fn is_object_or_array(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

fn describe_tool(input: Option<&Value>) -> String {
    let first = |keys: &[&str]| keys.iter().find_map(|key| string(inner(input, key)));
    if let Some(command) = first(&["command"]) {
        return exact(command);
    }
    if let Some(path) = first(&PATHS) {
        return folder_of(&exact_name(path));
    }
    if let Some(address) = first(&["url"]) {
        return exact_name(address);
    }
    let text = first(&["pattern", "query", "description", "prompt"]);
    exact(text.unwrap_or_default())
}

fn leads_from_anywhere(path: &str, folder: &str) -> bool {
    let home = path.strip_prefix('~').is_some_and(|rest| {
        rest.is_empty()
            || rest.starts_with('/')
            || (rest.starts_with('\\') && is_windows_path(folder))
    });
    home || (is_windows_path(path) && is_windows_path(folder))
        || (path.starts_with('/') && folder.starts_with('/'))
}

fn names_a_relative_path(input: Option<&Value>, folder: &str) -> bool {
    PATHS
        .iter()
        .find_map(|key| string(inner(input, key)))
        .is_some_and(|path| !path.is_empty() && !leads_from_anywhere(path, folder))
}

fn is_running(task: &Value) -> bool {
    match inner(Some(task), "status") {
        None => true,
        Some(status) => status.as_str() == Some("running"),
    }
}

fn background(tasks: Option<&Value>) -> (u32, u32) {
    let mut agents: u32 = 0;
    let mut others: u32 = 0;
    if let Some(Value::Array(tasks)) = tasks {
        for task in tasks
            .iter()
            .filter(|task| is_object_or_array(task) && is_running(task))
        {
            match string(inner(Some(task), "type")) {
                Some("subagent") => agents = agents.saturating_add(1),
                Some("monitor") => {}
                _ => others = others.saturating_add(1),
            }
        }
    }
    (agents, others)
}

pub fn parse_hook(source: &str) -> Option<Hook> {
    let data = match read(source) {
        Reading::Nothing => return None,
        Reading::Broken => return salvage(source),
        Reading::Data(data) => data,
    };
    if let Some(pacha) = string(data.get("pacha")) {
        return Some(Hook::Command(PachaCommand {
            command: basics::head(pacha, MAX_COMMAND).to_owned(),
            argument: text(data.get("argument"), MAX_FIELD),
        }));
    }
    let session_id = filled(text(data.get("session_id"), 80))?;
    let (background_agents, background_tasks) = background(data.get("background_tasks"));
    let input = data.get("tool_input");
    let request = (string(data.get("hook_event_name")) == Some("PermissionRequest")).then(|| {
        describe_request(
            string(data.get("tool_name")),
            input,
            is_true(data.get("pacha_clipped")),
        )
    });
    Some(Hook::Event(HookEvent {
        event: text(data.get("hook_event_name"), 60).unwrap_or_default(),
        session_id,
        cwd: marked_text(data.get("cwd"), 1000),
        title: text(data.get("session_title"), 200),
        source: text(data.get("source"), 40),
        reason: text(data.get("reason"), 40),
        notification_type: text(data.get("notification_type"), 60),
        message: text(data.get("message"), MAX_FIELD),
        tool: marked_text(data.get("tool_name"), 80),
        tool_detail: basics::head(&one_line(&describe_tool(input)), MAX_FIELD).to_owned(),
        last_message: string(data.get("last_assistant_message"))
            .map(|message| end_of(message, MAX_MESSAGE).to_owned()),
        background_tasks,
        background_agents,
        error: text(data.get("error"), 60),
        error_details: text(data.get("error_details"), MAX_FIELD),
        partial: false,
        request_id: filled(text(data.get("pacha_request"), 64)),
        request,
        relative_path: names_a_relative_path(input, string(data.get("cwd")).unwrap_or_default()),
        from_agent: string(data.get("agent_id")).is_some_and(|agent| !agent.is_empty()),
    }))
}
