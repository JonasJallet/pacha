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
const MAX_TEXT: usize = 12_000;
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
    let mut data = read_payload(payload)?;
    let object = data.as_object_mut()?;
    let clipped = object.get_mut("tool_input").is_some_and(clip_texts);
    object.shift_insert(0, "pacha_request".into(), Value::from(id.as_str()));
    if clipped {
        object.shift_insert(1, "pacha_clipped".into(), Value::from(true));
    }
    serde_json::to_string(&data).ok()
}

fn clip_texts(value: &mut Value) -> bool {
    match value {
        Value::String(text) if text.chars().count() > MAX_TEXT => {
            *text = text.chars().take(MAX_TEXT).collect();
            true
        }
        Value::Array(items) => {
            let mut clipped = false;
            for item in items {
                clipped |= clip_texts(item);
            }
            clipped
        }
        Value::Object(fields) => {
            let mut clipped = false;
            for value in fields.values_mut() {
                clipped |= clip_texts(value);
            }
            clipped
        }
        _ => false,
    }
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
            let question = questions.get(0)?.get("question")?.as_str()?.to_string();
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
        ("hookEventName", Value::from("PermissionRequest")),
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
