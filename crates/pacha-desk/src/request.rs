use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pacha_core::ids::RequestId;
use serde_json::{Map, Value};

use crate::files::write_text;
use crate::json;

pub const REQUESTS: &str = "requests";

const WAIT: Duration = Duration::from_secs(590);
const POLL: Duration = Duration::from_millis(100);
const CHECK: Duration = Duration::from_secs(1);
pub const MAX_CHARS: usize = 250_000;
const WHOLE: usize = usize::MAX;
const STEPS: [(usize, usize, bool); 6] = [
    (12_000, WHOLE, true),
    (12_000, WHOLE, false),
    (6_000, WHOLE, false),
    (3_000, 1_000, false),
    (500, 100, false),
    (50, 20, false),
];
const OUTLINE: [&str; 4] = ["session_id", "hook_event_name", "cwd", "tool_name"];
const OUTLINE_TEXT: usize = 1_000;
const OUTLINE_FLAG: usize = 50;
const SANDBOX: &str = "dangerouslyDisableSandbox";
const PERMISSION: &str = "PermissionRequest";
const DENIED: &str = "Denied from the Pacha bubble.";

pub fn new_id() -> RequestId {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    RequestId::from(format!("r{}-{nanos}", std::process::id()))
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
    let data = read_payload(payload)?;
    let given = data.as_object()?;
    STEPS
        .into_iter()
        .find_map(|(text, items, suggestions)| {
            let mut fields = given.clone();
            if !suggestions {
                fields.shift_remove("permission_suggestions");
            }
            let input = fields.get_mut("tool_input");
            let clipped = input.is_some_and(|input| clip(input, text, items));
            tagged(fields, id, clipped).filter(|text| text.chars().count() <= MAX_CHARS)
        })
        .or_else(|| tagged(outline(given), id, true))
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

fn tagged(mut fields: Map<String, Value>, id: &RequestId, clipped: bool) -> Option<String> {
    fields.shift_insert(0, "pacha_request".into(), Value::from(id.as_str()));
    if clipped {
        fields.shift_insert(1, "pacha_clipped".into(), Value::from(true));
    }
    serde_json::to_string(&fields).ok()
}

fn clip_text(text: &mut String, most: usize) -> bool {
    let end = text.char_indices().nth(most).map(|(end, _)| end);
    if let Some(end) = end {
        text.truncate(end);
    }
    end.is_some()
}

fn clip(value: &mut Value, text: usize, items: usize) -> bool {
    match value {
        Value::String(value) => clip_text(value, text),
        Value::Array(list) => {
            let mut clipped = list.len() > items;
            list.truncate(items);
            for item in list {
                clipped |= clip(item, text, items);
            }
            clipped
        }
        Value::Object(fields) => {
            let before = fields.len();
            let mut others: usize = 0;
            fields.retain(|key, _| {
                key == SANDBOX || {
                    others += 1;
                    others <= items
                }
            });
            let mut clipped = fields.len() < before;
            for value in fields.values_mut() {
                clipped |= clip(value, text, items);
            }
            clipped
        }
        _ => false,
    }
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
    let mut input = Map::new();
    if let Some(flag) = given.get("tool_input").and_then(|input| input.get(SANDBOX)) {
        let flag = match flag {
            Value::String(text) => {
                let mut text = text.clone();
                clip_text(&mut text, OUTLINE_FLAG);
                Value::from(text)
            }
            Value::Array(_) | Value::Object(_) => Value::from("…"),
            other => other.clone(),
        };
        input.insert(SANDBOX.to_owned(), flag);
    }
    kept.insert("tool_input".to_owned(), Value::Object(input));
    kept
}

fn private_folder(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    Ok(())
}

pub fn write_reply(runtime: &Path, id: &RequestId, body: &Value) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("invalid request id: {:?}", id.as_str()));
    }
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
