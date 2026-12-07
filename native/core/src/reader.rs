use crate::js;
use crate::text::{clip, one_line};
use serde::Serialize;
use serde_json::{Map, Value};

const MAX_TITLE_UNITS: usize = 400;
const MAX_SAFE: f64 = 9_007_199_254_740_992.0;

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

fn expect(units: &[u16], at: usize, wanted: &str) -> Option<usize> {
    let mut at = at;
    for letter in wanted.encode_utf16() {
        if units.get(at) != Some(&letter) {
            return None;
        }
        at += 1;
    }
    Some(at)
}

fn is_line_end(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

fn title_at(units: &[u16], start: usize) -> Option<(usize, usize, usize)> {
    let mut at = expect(units, start, "\"aiTitle\"")?;
    at = skip_spaces(units, at);
    at = expect(units, at, ":")?;
    at = skip_spaces(units, at);
    at = expect(units, at, "\"")?;
    let begin = at;
    let mut count = 0;
    while count < MAX_TITLE_UNITS {
        match units.get(at).copied() {
            None | Some(0x22) => break,
            Some(0x5c) => match units.get(at + 1).copied() {
                Some(next) if !is_line_end(next) => at += 2,
                _ => break,
            },
            Some(_) => at += 1,
        }
        count += 1;
    }
    if count == 0 || units.get(at) != Some(&0x22) {
        return None;
    }
    Some((begin, at, at + 1))
}

pub fn last_ai_title(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut found: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < units.len() {
        if let Some((begin, end, next)) = title_at(&units, at) {
            found = Some((begin, end));
            at = next;
        } else {
            at += 1;
        }
    }
    let (begin, end) = found?;
    let raw = String::from_utf16(units.get(begin..end)?).ok()?;
    let decoded = js::parse(&format!("\"{raw}\""))?;
    let title = one_line(decoded.as_str()?);
    if title.is_empty() { None } else { Some(title) }
}
