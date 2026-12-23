use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::time::{Duration, Instant};

use pacha_core::ids::RequestId;
use pacha_core::reader::{FIELDS_ALWAYS_KEPT, WAYS_OUT_OF_THE_SANDBOX};
use serde_json::{Map, Value};

use crate::error::DeskError;
use crate::files::{private_folder, write_text};
use crate::json;

pub const REQUESTS: &str = "requests";

const WAIT: Duration = Duration::from_secs(590);
const POLL: Duration = Duration::from_millis(100);
const CHECK: Duration = Duration::from_secs(1);
pub const MAX_CHARS: usize = 250_000;
const WHOLE: usize = usize::MAX;
const STEPS: [(usize, usize, bool); 5] = [
    (12_000, WHOLE, true),
    (12_000, WHOLE, false),
    (6_000, WHOLE, false),
    (3_000, 1_000, false),
    (500, 100, false),
];
const OUTLINE: [&str; 4] = ["session_id", "hook_event_name", "cwd", "tool_name"];
const OUTLINE_TEXT: usize = 1_000;
const OUTLINE_FLAG: usize = 50;
const OUTLINE_FIELDS: usize = 20;
const OUTLINE_NAME: usize = 100;
const OUTLINE_VALUE: usize = 500;
const CUT: &str = "…";
const PERMISSION: &str = "PermissionRequest";
const DENIED: &str = "Denied from the Pacha bubble.";

pub fn new_id() -> RequestId {
    let random = RandomState::new().hash_one(0_u8);
    RequestId::from(format!("r{}-{random:016x}", std::process::id()))
}

pub fn valid_id(id: &RequestId) -> bool {
    let id = id.as_str();
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn read_payload(text: &str) -> Option<Value> {
    pacha_core::js::parse_bounded(text)
}

pub fn tag_payload(payload: &str, id: &RequestId) -> Option<String> {
    let Value::Object(mut fields) = read_payload(payload)? else {
        return None;
    };
    let mut clipped = false;
    for (text, items, suggestions) in STEPS {
        if !suggestions {
            fields.shift_remove("permission_suggestions");
        }
        if let Some(input) = fields.get_mut("tool_input") {
            clipped |= clip(input, text, items);
        }
        let sent = tagged(&mut fields, id, clipped)?;
        if sent.chars().count() <= MAX_CHARS {
            return Some(sent);
        }
    }
    tagged(&mut outline(&fields), id, true)
}

pub fn without_details(payload: &str) -> Option<String> {
    let Some(mut data) = read_payload(payload) else {
        return (!payload.contains(PERMISSION)).then(|| payload.to_owned());
    };
    if data
        .get("hook_event_name")
        .is_none_or(|name| name != PERMISSION)
    {
        return Some(payload.to_owned());
    }
    let fields = data.as_object_mut()?;
    fields.shift_remove("tool_input");
    fields.shift_remove("permission_suggestions");
    serde_json::to_string(&data).ok()
}

fn tagged(fields: &mut Map<String, Value>, id: &RequestId, clipped: bool) -> Option<String> {
    fields.shift_insert(0, "pacha_request".into(), Value::from(id.as_str()));
    if clipped {
        fields.shift_insert(1, "pacha_clipped".into(), Value::from(true));
    }
    serde_json::to_string(fields).ok()
}

fn clip_text(text: &mut String, most: usize) -> bool {
    if text.chars().nth(most).is_none() {
        return false;
    }
    if let Some((end, _)) = text.char_indices().nth(most.saturating_sub(1)) {
        text.truncate(end);
        text.push_str(CUT);
    }
    true
}

fn always_kept(key: &str) -> bool {
    WAYS_OUT_OF_THE_SANDBOX.contains(&key) || FIELDS_ALWAYS_KEPT.contains(&key)
}

fn exceeds(value: &Value, text: usize, items: usize) -> bool {
    match value {
        Value::String(value) => value.chars().nth(text).is_some(),
        Value::Array(list) => {
            list.len() > items || list.iter().any(|item| exceeds(item, text, items))
        }
        Value::Object(fields) => {
            fields.keys().filter(|key| !always_kept(key)).count() > items
                || fields.values().any(|value| exceeds(value, text, items))
        }
        _ => false,
    }
}

fn clip(value: &mut Value, text: usize, items: usize) -> bool {
    match value {
        Value::String(value) => clip_text(value, text),
        Value::Array(list) => {
            let mut clipped = list.len() > items;
            if clipped {
                list.truncate(items.saturating_sub(1));
                list.push(Value::from(CUT));
            }
            for item in list {
                clipped |= clip(item, text, items);
            }
            clipped
        }
        Value::Object(fields) => {
            let before = fields.len();
            let mut others: usize = 0;
            fields.retain(|key, _| {
                always_kept(key) || {
                    others += 1;
                    others <= items
                }
            });
            let dropped = fields.len() < before;
            let mut clipped = dropped;
            for (key, value) in fields.iter_mut() {
                let whole = FIELDS_ALWAYS_KEPT.contains(&key.as_str())
                    && (value.is_array() || value.is_object());
                if !whole {
                    clipped |= clip(value, text, items);
                } else if exceeds(value, text, items) {
                    *value = short(value, text);
                    clipped = true;
                }
            }
            if dropped {
                let mut name = CUT.to_owned();
                while fields.contains_key(&name) {
                    name.push_str(CUT);
                }
                fields.insert(name, Value::from(CUT));
            }
            clipped
        }
        _ => false,
    }
}

fn short(value: &Value, most: usize) -> Value {
    let mut text = match value {
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
        _ => return value.clone(),
    };
    clip_text(&mut text, most);
    Value::from(text)
}

fn outline(given: &Map<String, Value>) -> Map<String, Value> {
    let mut kept: Map<String, Value> = OUTLINE
        .into_iter()
        .filter_map(|key| {
            let mut text = given.get(key)?.as_str()?.to_owned();
            clip_text(&mut text, OUTLINE_TEXT);
            Some((key.to_owned(), Value::from(text)))
        })
        .collect();
    let input = match given.get("tool_input") {
        Some(Value::Object(fields)) => Value::Object(outline_input(fields)),
        Some(other) => short(other, OUTLINE_VALUE),
        None => Value::Object(Map::new()),
    };
    kept.insert("tool_input".to_owned(), input);
    kept
}

fn outline_input(fields: &Map<String, Value>) -> Map<String, Value> {
    let mut kept = Map::new();
    for key in WAYS_OUT_OF_THE_SANDBOX {
        if let Some(flag) = fields.get(key) {
            let flag = match flag {
                Value::Array(_) | Value::Object(_) => Value::from(CUT),
                other => short(other, OUTLINE_FLAG),
            };
            kept.insert(key.to_owned(), flag);
        }
    }
    for key in FIELDS_ALWAYS_KEPT {
        if let Some(value) = fields.get(key) {
            kept.insert(key.to_owned(), short(value, OUTLINE_VALUE));
        }
    }
    for (name, value) in fields.iter().take(OUTLINE_FIELDS) {
        let mut name = name.clone();
        clip_text(&mut name, OUTLINE_NAME);
        kept.entry(name)
            .or_insert_with(|| short(value, OUTLINE_VALUE));
    }
    kept
}

pub fn write_reply(runtime: &Path, id: &RequestId, body: &Value) -> Result<(), DeskError> {
    if !valid_id(id) {
        return Err(DeskError::RequestId(id.clone()));
    }
    private_folder(runtime)?;
    let folder = runtime.join(REQUESTS);
    private_folder(&folder)?;
    write_text(
        &folder.join(format!("{id}.json")).to_string_lossy(),
        &body.to_string(),
    )
}

pub fn wait_reply(
    runtime: &Path,
    id: &RequestId,
    limit: Duration,
    alive: impl Fn() -> bool,
) -> Option<Value> {
    if !valid_id(id) {
        return None;
    }
    let path = runtime.join(REQUESTS).join(format!("{id}.json"));
    let start = Instant::now();
    let mut checked = start;
    loop {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let _ = std::fs::remove_file(&path);
            let reply: Value = serde_json::from_str(&text).ok()?;
            let gone = reply
                .get("decision")
                .is_some_and(|decision| decision == "gone");
            return (!gone).then_some(reply);
        }
        if start.elapsed() >= limit {
            return None;
        }
        if checked.elapsed() >= CHECK {
            checked = Instant::now();
            if !alive() {
                return None;
            }
        }
        std::thread::sleep(
            POLL.min(limit.saturating_sub(start.elapsed()))
                .max(Duration::from_millis(1)),
        );
    }
}

pub fn decision_output(tool_name: &str, tool_input: &Value, reply: &Value) -> Option<Value> {
    let decision = match reply.get("decision")?.as_str()? {
        "allow" => json::object([("behavior", Value::from("allow"))]),
        "deny" => json::object([
            ("behavior", Value::from("deny")),
            ("message", Value::from(DENIED)),
            ("interrupt", Value::from(true)),
        ]),
        "answer" if tool_name == "AskUserQuestion" => {
            let label = reply.get("label")?.as_str()?;
            let questions = tool_input.get("questions")?.clone();
            let first = questions.get(0)?;
            let offered = first.get("options")?.as_array()?;
            if !offered
                .iter()
                .any(|option| option.get("label").and_then(Value::as_str) == Some(label))
            {
                return None;
            }
            let question = first.get("question")?.as_str()?.to_string();
            let mut answers = Map::new();
            answers.insert(question, Value::from(label));
            let input = json::object([
                ("questions", questions),
                ("answers", Value::Object(answers)),
            ]);
            json::object([("behavior", Value::from("allow")), ("updatedInput", input)])
        }
        _ => return None,
    };
    let output = json::object([
        ("hookEventName", Value::from(PERMISSION)),
        ("decision", decision),
    ]);
    Some(json::object([("hookSpecificOutput", output)]))
}

pub fn wait_limit() -> Duration {
    std::env::var("PACHA_REQUEST_WAIT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|milliseconds| *milliseconds > 0)
        .map_or(WAIT, Duration::from_millis)
}
