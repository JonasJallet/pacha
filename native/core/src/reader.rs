use crate::js;
use crate::text::{clip, clip_end, folder_of, one_line};
use serde::Serialize;
use serde_json::{Map, Value};

const MAX_TITLE_REPEATS: usize = 400;
const QUOTE: u16 = 0x22;
const COLON: u16 = 0x3a;
const BACKSLASH: u16 = 0x5c;
const MAX_SAFE: f64 = 9_007_199_254_740_992.0;
const MAX_FIELD: usize = 400;
const MAX_MESSAGE: usize = 4000;
const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 12_000;
const MAX_LABEL: usize = 80;
const MAX_COMMAND: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub pid: u64,
    pub session_id: String,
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
    pub session_id: String,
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
    pub session_id: String,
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
    pub request_id: Option<String>,
    pub request: Option<Request>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub kind: RequestKind,
    pub lines: Vec<Line>,
    pub questions: Vec<Question>,
    pub truncated: bool,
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
    pub labels: Vec<String>,
    pub multi_select: bool,
}

pub(crate) enum Reading {
    Nothing,
    Broken,
    Data(Map<String, Value>),
}

pub(crate) fn text(value: Option<&Value>, max: usize) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(clip(text, max).to_owned()),
        _ => None,
    }
}

pub(crate) fn number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64().filter(|number| number.is_finite()),
        _ => None,
    }
}

pub(crate) fn read(source: &str) -> Reading {
    if js::trim(source).is_empty() {
        return Reading::Nothing;
    }
    match js::parse(source) {
        Some(Value::Object(map)) => Reading::Data(map),
        Some(Value::Array(_)) => Reading::Data(Map::new()),
        Some(_) => Reading::Nothing,
        None => Reading::Broken,
    }
}

fn whole_pid(value: Option<&Value>) -> Option<u64> {
    let pid = number(value)?;
    if pid.fract() == 0.0 && pid > 0.0 && pid <= MAX_SAFE {
        js::number_to_string(pid).parse().ok()
    } else {
        None
    }
}

pub fn parse_registry(source: &str) -> Option<RegistryEntry> {
    let Reading::Data(data) = read(source) else {
        return None;
    };
    let session_id = text(data.get("sessionId"), 80).filter(|id| !id.is_empty())?;
    let pid = whole_pid(data.get("pid"))?;
    let proc_start = match data.get("procStart") {
        None | Some(Value::Null) => None,
        Some(value) => Some(js::slice_units(&js::to_js_string(value), 40)),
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

fn inner<'a>(value: Option<&'a Value>, name: &str) -> Option<&'a Value> {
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
    let session_id = text(data.get("session_id"), 80).filter(|id| !id.is_empty())?;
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

pub fn parse_proc_stat(source: &str) -> Option<ProcStat> {
    let end = source.rfind(')')?;
    let rest = source.get(end..)?;
    let mut chars = rest.chars();
    chars.next();
    chars.next();
    let fields: Vec<&str> = js::trim(chars.as_str()).split(' ').collect();
    if fields.len() < 20 {
        return None;
    }
    let state = match fields.first().copied() {
        Some("T" | "t") => ProcState::Stopped,
        Some("Z" | "X" | "x") => ProcState::Missing,
        _ => ProcState::Running,
    };
    let ppid = fields
        .get(1)
        .map(|field| js::to_number(field))
        .filter(|ppid| !ppid.is_nan());
    Some(ProcStat {
        state,
        start_time: (*fields.get(19)?).to_owned(),
        ppid,
    })
}

fn is_unit_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(js::is_space)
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
    let decoded = js::parse(&format!("\"{raw}\""))?;
    let title = one_line(decoded.as_str()?);
    if title.is_empty() { None } else { Some(title) }
}

fn field(units: &[u16], name: &str, most: usize) -> Option<String> {
    let key = quoted_key(name);
    let (begin, end) = (0..units.len()).find_map(|at| quoted_at(units, at, &key, 0, most))?;
    let raw = raw_text(units, begin, end)?;
    match js::parse(&format!("\"{raw}\"")) {
        Some(Value::String(decoded)) => Some(decoded),
        _ => Some(raw),
    }
}

fn blank_event(session_id: String) -> HookEvent {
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
    }
}

fn salvage(source: &str) -> Option<Hook> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let session_id = field(&units, "session_id", 80).filter(|id| !id.is_empty())?;
    Some(Hook::Event(HookEvent {
        event: field(&units, "hook_event_name", 60).unwrap_or_default(),
        cwd: field(&units, "cwd", 1000),
        title: field(&units, "session_title", 200),
        notification_type: field(&units, "notification_type", 60),
        error: field(&units, "error", 60),
        request_id: field(&units, "pacha_request", 64),
        partial: true,
        ..blank_event(session_id)
    }))
}

fn string(value: Option<&Value>) -> Option<&str> {
    value?.as_str()
}

fn is_true(value: Option<&Value>) -> bool {
    value == Some(&Value::Bool(true))
}

fn is_object(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

fn describe_tool(input: Option<&Value>) -> String {
    let first = |keys: &[&str]| keys.iter().find_map(|key| string(inner(input, key)));
    if let Some(command) = first(&["command"]) {
        return command.to_owned();
    }
    if let Some(path) = first(&["file_path", "path", "notebook_path"]) {
        return folder_of(path);
    }
    first(&["url", "pattern", "query", "description", "prompt"])
        .unwrap_or_default()
        .to_owned()
}

fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{0}'..='\u{8}'
            | '\u{b}'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
    )
}

fn escaped(c: char) -> String {
    let code = u32::from(c);
    if code <= 0xff {
        format!("\\x{code:02x}")
    } else {
        format!("\\u{code:04x}")
    }
}

fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\t' {
            out.push_str("  ");
        } else if is_hidden(c) {
            out.push_str(&escaped(c));
        } else {
            out.push(c);
        }
    }
    out
}

fn entries(data: &Value) -> Vec<(String, &Value)> {
    match data {
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), value))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
        _ => Vec::new(),
    }
}

struct Lines {
    lines: Vec<Line>,
    cut: bool,
}

impl Lines {
    fn room(&self) -> usize {
        MAX_LINES.saturating_sub(self.lines.len())
    }

    fn add(&mut self, value: Option<&Value>, tone: Tone, room: usize) -> usize {
        match value {
            Some(Value::String(text)) => self.add_text(text, tone, room),
            _ => 0,
        }
    }

    fn add_text(&mut self, text: &str, tone: Tone, room: usize) -> usize {
        let mut kept = 0;
        for piece in text.split('\n') {
            if kept == room {
                self.cut = true;
                break;
            }
            let shown = visible(piece);
            let text = if js::utf16_len(&shown) > MAX_LINE {
                self.cut = true;
                clip(&shown, MAX_LINE).to_owned()
            } else {
                shown
            };
            self.lines.push(Line { text, tone });
            kept += 1;
        }
        kept
    }

    fn fields(&mut self, data: &Value, skip: &[&str], tone: Tone) {
        for (key, value) in entries(data) {
            if skip.contains(&key.as_str()) || value.is_null() || value.as_str() == Some("") {
                continue;
            }
            let shown = match value {
                Value::String(text) => format!("{key}: {text}"),
                other => format!("{key}: {}", js::stringify(other)),
            };
            let room = self.room();
            self.add_text(&shown, tone, room);
        }
    }
}

fn loose_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(value) => js::to_js_string(value),
    }
}

fn question_of(entry: &Value) -> Question {
    let entry = Some(entry);
    let labels = match inner(entry, "options") {
        Some(Value::Array(options)) => options
            .iter()
            .map(|option| {
                clip(
                    &one_line(&loose_text(inner(Some(option), "label"))),
                    MAX_LABEL,
                )
                .to_owned()
            })
            .filter(|label| !label.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    Question {
        question: clip(&one_line(&loose_text(inner(entry, "question"))), MAX_LINE).to_owned(),
        labels,
        multi_select: is_true(inner(entry, "multiSelect")),
    }
}

fn questions_of(data: &Value) -> Vec<Question> {
    match inner(Some(data), "questions") {
        Some(Value::Array(entries)) => entries
            .iter()
            .filter(|entry| is_object(entry))
            .map(question_of)
            .collect(),
        _ => Vec::new(),
    }
}

fn describe_edit(lines: &mut Lines, data: &Value, path: Option<&Value>) {
    lines.add(path, Tone::Muted, 1);
    let edits: Vec<&Value> = match inner(Some(data), "edits") {
        Some(Value::Array(items)) => items.iter().filter(|edit| is_object(edit)).collect(),
        _ => vec![data],
    };
    let replaces = |edit: &Value| is_true(inner(Some(edit), "replace_all"));
    if replaces(data) || edits.iter().any(|edit| replaces(edit)) {
        let room = lines.room();
        lines.add_text("replace_all: true", Tone::Muted, room);
    }
    let room = lines.room();
    let mut removed_left = room.div_ceil(2);
    let mut added_left = room.saturating_sub(removed_left);
    for edit in edits {
        let removed = lines.add(inner(Some(edit), "old_string"), Tone::Removed, removed_left);
        removed_left = removed_left.saturating_sub(removed);
        let added = lines.add(inner(Some(edit), "new_string"), Tone::Added, added_left);
        added_left = added_left.saturating_sub(added);
    }
}

fn describe_request(tool: Option<&str>, input: Option<&Value>, clipped: bool) -> Request {
    let empty = Value::Object(Map::new());
    let data = input.filter(|value| is_object(value)).unwrap_or(&empty);
    let bare = |kind, questions| Request {
        kind,
        lines: Vec::new(),
        questions,
        truncated: false,
    };
    match tool {
        Some("AskUserQuestion") => return bare(RequestKind::Question, questions_of(data)),
        Some("ExitPlanMode") => return bare(RequestKind::Plan, Vec::new()),
        _ => {}
    }
    let mut lines = Lines {
        lines: Vec::new(),
        cut: clipped,
    };
    let path = ["file_path", "notebook_path", "path"]
        .into_iter()
        .find_map(|key| inner(Some(data), key).filter(|value| !value.is_null()));
    let kind = if let Some(command) = string(inner(Some(data), "command")) {
        let room = lines.room();
        lines.add_text(command, Tone::Plain, room);
        if is_true(inner(Some(data), "dangerouslyDisableSandbox")) {
            let room = lines.room();
            lines.add_text("dangerouslyDisableSandbox: true", Tone::Removed, room);
        }
        if tool != Some("Bash") {
            lines.fields(
                data,
                &["command", "description", "dangerouslyDisableSandbox"],
                Tone::Muted,
            );
        }
        RequestKind::Command
    } else if matches!(tool, Some("Edit" | "MultiEdit")) {
        describe_edit(&mut lines, data, path);
        RequestKind::Edit
    } else if tool == Some("Write") {
        lines.add(path, Tone::Muted, 1);
        let room = lines.room();
        lines.add(inner(Some(data), "content"), Tone::Plain, room);
        RequestKind::Write
    } else {
        lines.fields(data, &[], Tone::Plain);
        RequestKind::Other
    };
    Request {
        kind,
        lines: lines.lines,
        questions: Vec::new(),
        truncated: lines.cut,
    }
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
            .filter(|task| is_object(task) && is_running(task))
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
            command: clip(pacha, MAX_COMMAND).to_owned(),
            argument: text(data.get("argument"), MAX_FIELD),
        }));
    }
    let session_id = text(data.get("session_id"), 80).filter(|id| !id.is_empty())?;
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
        cwd: text(data.get("cwd"), 1000),
        title: text(data.get("session_title"), 200),
        source: text(data.get("source"), 40),
        reason: text(data.get("reason"), 40),
        notification_type: text(data.get("notification_type"), 60),
        message: text(data.get("message"), MAX_FIELD),
        tool: text(data.get("tool_name"), 80),
        tool_detail: clip(&one_line(&describe_tool(input)), MAX_FIELD).to_owned(),
        last_message: string(data.get("last_assistant_message"))
            .map(|message| clip_end(message, MAX_MESSAGE).to_owned()),
        background_tasks,
        background_agents,
        error: text(data.get("error"), 60),
        error_details: text(data.get("error_details"), MAX_FIELD),
        partial: false,
        request_id: text(data.get("pacha_request"), 64),
        request,
    }))
}
