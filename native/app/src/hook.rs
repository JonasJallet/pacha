use std::io::{Read, Write};
use std::path::Path;

use pacha_lib::desk::{Paths, write_text};
use pacha_lib::request;
use serde_json::{Value, json};

const MAX_CHARS: usize = 250_000;
const MAX_PENDING: usize = 300;

pub fn run(paths: &Paths, wait: bool) {
    let mut bytes = Vec::new();
    let read = std::io::stdin()
        .take(4 * MAX_CHARS as u64)
        .read_to_end(&mut bytes);
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    let events = paths.runtime.join("events");
    if read.is_err() || bytes.is_empty() || !events.is_dir() {
        return;
    }
    if !paths.volatile && !paths.running() {
        return;
    }
    let pending = std::fs::read_dir(&events)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
                .count()
        })
        .unwrap_or(0);
    if pending >= MAX_PENDING {
        let _ = std::fs::File::create(paths.runtime.join("overflow"));
        return;
    }
    let text = String::from_utf8_lossy(&bytes);
    let data: Option<Value> = if wait {
        serde_json::from_str(&text).ok()
    } else {
        None
    };
    if let Some(data) = data.filter(|data| data["hook_event_name"] == "PermissionRequest")
        && paths.running()
        && let Some(id) = ask(&events, &text)
    {
        let tool = data["tool_name"].as_str().unwrap_or("");
        match request::wait_reply(&paths.runtime, &id, request::wait_limit(), || {
            paths.running()
        })
        .and_then(|reply| request::decision_output(tool, &data["tool_input"], &reply))
        {
            Some(output) => println!("{output}"),
            None if paths.running() => {
                let end = json!({"session_id": data["session_id"], "hook_event_name": "RequestEnd", "pacha_request": id});
                deposit(&events, &end.to_string());
            }
            None => {}
        }
        return;
    }
    deposit(&events, &text);
}

fn ask(events: &Path, text: &str) -> Option<String> {
    let id = request::new_id();
    deposit(events, &request::tag_payload(text, &id)?);
    Some(id)
}

fn deposit(events: &Path, text: &str) {
    let payload: String = text.chars().take(MAX_CHARS).collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let name = events.join(format!("{}-{stamp}.json", std::process::id()));
    let _ = write_text(&name.to_string_lossy(), &payload);
}
