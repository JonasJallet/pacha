use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pacha_core::ids::RequestId;
use pacha_desk::files::{retrying, write_text};
use pacha_desk::paths::Paths;
use pacha_desk::request::{self, MAX_CHARS};
use serde_json::{Value, json};

const MAX_PENDING: usize = 300;

pub(crate) fn run(paths: &Paths, wait: bool) {
    let mut bytes = Vec::new();
    let read = std::io::stdin()
        .take(4 * MAX_CHARS as u64)
        .read_to_end(&mut bytes);
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    let events = paths.runtime.join("events");
    if read.is_err() || bytes.is_empty() || !events.is_dir() || paths.refused().is_some() {
        return;
    }
    let cat = paths.cat();
    if cat.is_none() && !paths.volatile {
        return;
    }
    if pending(&events) >= MAX_PENDING {
        let _ = std::fs::File::create(paths.runtime.join("overflow"));
        return;
    }
    let text = String::from_utf8_lossy(&bytes);
    let Some(cat) = cat else {
        if let Some(text) = request::without_details(&text) {
            let _ = deposit(&events, &text);
        }
        return;
    };
    let permission = if wait { permission(&text) } else { None };
    if let Some(data) = permission
        && let Some((id, asked)) = ask(&events, &text)
    {
        answer(paths, cat, &data, &id, &asked);
        return;
    }
    let _ = deposit(&events, &text);
}

fn pending(events: &Path) -> usize {
    std::fs::read_dir(events).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
            .count()
    })
}

fn permission(text: &str) -> Option<Value> {
    let data = request::read_payload(text)?;
    let filled = |key: &str| {
        data.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
    };
    filled("session_id")?;
    (filled("hook_event_name")? == "PermissionRequest").then_some(data)
}

fn ask(events: &Path, text: &str) -> Option<(RequestId, PathBuf)> {
    let id = request::new_id();
    let asked = deposit(events, &request::tag_payload(text, &id)?).ok()?;
    Some((id, asked))
}

fn answer(paths: &Paths, cat: SystemTime, data: &Value, id: &RequestId, asked: &Path) {
    let tool = data.get("tool_name").and_then(Value::as_str).unwrap_or("");
    let input = data.get("tool_input").unwrap_or(&Value::Null);
    let output = request::wait_reply(&paths.runtime, id, request::wait_limit(), || {
        paths.cat() == Some(cat)
    })
    .and_then(|reply| request::decision_output(tool, input, &reply));
    if let Some(output) = output {
        println!("{output}");
        return;
    }
    let _ = retrying(cfg!(windows), || std::fs::remove_file(asked));
    if paths.running() {
        let end = json!({
            "session_id": data.get("session_id"),
            "hook_event_name": "RequestEnd",
            "pacha_request": id,
        });
        let _ = deposit(&paths.runtime.join("events"), &end.to_string());
    }
}

fn deposit(events: &Path, text: &str) -> Result<PathBuf, String> {
    let payload: String = text.chars().take(MAX_CHARS).collect();
    let stamp = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let name = events.join(format!("{}-{stamp}.json", std::process::id()));
    write_text(&name.to_string_lossy(), &payload)?;
    Ok(name)
}
