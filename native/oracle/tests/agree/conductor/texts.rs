use super::world::{ODD_SESSION, Session, ago, some_session};
use pacha_core::time::Millis;
use pacha_oracle::Draw;
use serde_json::{Map, Value, json};

const COMMAND_AGE: u32 = 15_000;
pub(super) const COMMANDS: [&str; 12] = [
    "test", "hello", "dump", "seen", "pet", "play", "yarn", "home", "quiet", "discreet", "", "nap",
];

pub(super) const LABELS: [&str; 2] = ["Yes", "No"];

const EVENTS: [&str; 12] = [
    "UserPromptSubmit",
    "UserPromptSubmit",
    "PermissionRequest",
    "PermissionRequest",
    "PermissionRequest",
    "Stop",
    "Stop",
    "Notification",
    "StopFailure",
    "SessionEnd",
    "SessionStart",
    "RequestEnd",
];

const MESSAGES: [&str; 4] = [
    "All done, the build passes.",
    "Shall we go on with the shop?",
    "Plan:\n- a\n- b\n\nWhich option?",
    "Fini 🐱.",
];

const NOTIFICATIONS: [&str; 4] = [
    "permission_prompt",
    "idle_prompt",
    "elicitation_dialog",
    "auth_success",
];

const UNREADABLE: [&str; 6] = [
    "{\"hook_event_name\": \"Stop\"}",
    "not json at all",
    "[1, 2, 3]",
    "",
    "{\"session_id\": 42}",
    "{\"pacha\": 7}",
];

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Request {
    pub(super) id: String,
    pub(super) question: bool,
}

pub(super) fn hook(
    draw: &mut Draw,
    request_id: &str,
    held: &[Request],
) -> (Value, Option<Request>) {
    let (id, cwd) = if draw.chance(8) {
        (ODD_SESSION, None)
    } else {
        let session = some_session(draw);
        (session.id, session.cwd)
    };
    let event = *draw.pick(&EVENTS);
    let mut fields = Map::new();
    fields.insert("session_id".to_owned(), json!(id));
    if let Some(cwd) = cwd {
        fields.insert("cwd".to_owned(), json!(cwd));
    }
    fields.insert("hook_event_name".to_owned(), json!(event));
    let mut request = None;
    match event {
        "UserPromptSubmit" => {
            fields.insert("prompt".to_owned(), json!("Fix the shop"));
        }
        "PermissionRequest" => request = permission(draw, &mut fields, request_id),
        "Notification" => {
            let kind = *draw.pick(&NOTIFICATIONS);
            fields.insert("notification_type".to_owned(), json!(kind));
            fields.insert("message".to_owned(), json!("Claude needs your permission"));
        }
        "Stop" => {
            fields.insert(
                "last_assistant_message".to_owned(),
                json!(*draw.pick(&MESSAGES)),
            );
        }
        "StopFailure" => {
            let error = *draw.pick(&["rate_limit", "server_error"]);
            fields.insert("error".to_owned(), json!(error));
        }
        "RequestEnd" => {
            let ended = if held.is_empty() || draw.chance(20) {
                "req-none".to_owned()
            } else {
                draw.pick(held).id.clone()
            };
            fields.insert("pacha_request".to_owned(), json!(ended));
        }
        _ => {}
    }
    if draw.chance(8) {
        fields.insert("session_title".to_owned(), json!("Named by the hook"));
    }
    (Value::Object(fields), request)
}

fn permission(draw: &mut Draw, fields: &mut Map<String, Value>, id: &str) -> Option<Request> {
    let question = draw.chance(35);
    if question {
        fields.insert("tool_name".to_owned(), json!("AskUserQuestion"));
        let options: Vec<Value> = LABELS.iter().map(|label| json!({"label": label})).collect();
        fields.insert(
            "tool_input".to_owned(),
            json!({"questions": [{"question": "Which way?", "options": options}]}),
        );
    } else if draw.chance(50) {
        fields.insert("tool_name".to_owned(), json!("Bash"));
        fields.insert("tool_input".to_owned(), json!({"command": "ls -la"}));
    } else {
        fields.insert("tool_name".to_owned(), json!("Edit"));
        fields.insert(
            "tool_input".to_owned(),
            json!({"file_path": "/home/x/Dev/shop/a.rs", "old_string": "a", "new_string": "b"}),
        );
    }
    if !draw.chance(75) {
        return None;
    }
    fields.insert("pacha_request".to_owned(), json!(id));
    Some(Request {
        id: id.to_owned(),
        question,
    })
}

pub(super) fn cut(draw: &mut Draw, full: &str) -> String {
    let keep = full.find("\"hook_event_name\"").unwrap_or(full.len() / 2);
    let ends: Vec<usize> = full
        .char_indices()
        .map(|(index, _)| index)
        .filter(|index| *index > keep && *index + 1 < full.len())
        .collect();
    let end = if ends.is_empty() {
        full.len().saturating_sub(1)
    } else {
        *draw.pick(&ends)
    };
    full.get(..end).unwrap_or_default().to_owned()
}

pub(super) fn unreadable(draw: &mut Draw) -> String {
    (*draw.pick(&UNREADABLE)).to_owned()
}

pub(super) fn command(draw: &mut Draw) -> (String, String) {
    let name = *draw.pick(&COMMANDS);
    let mut fields = Map::new();
    fields.insert("pacha".to_owned(), json!(name));
    if matches!(name, "quiet" | "discreet") && draw.chance(40) {
        fields.insert("argument".to_owned(), json!("off"));
    }
    (name.to_owned(), Value::Object(fields).to_string())
}

pub(super) fn record(draw: &mut Draw, session: &Session, now: Millis) -> String {
    let status = *draw.pick(&["busy", "idle", "waiting", "waiting", "future-status"]);
    let waiting = draw
        .pick(&[
            Value::Null,
            json!("permission prompt"),
            json!("input needed"),
        ])
        .clone();
    let mut fields = Map::new();
    fields.insert("pid".to_owned(), json!(session.pid));
    fields.insert("sessionId".to_owned(), json!(session.id));
    if let Some(cwd) = session.cwd {
        fields.insert("cwd".to_owned(), json!(cwd));
    }
    let name = format!("shop-{}", 1 + draw.below(3));
    fields.insert("name".to_owned(), json!(name));
    let source = if draw.chance(90) { "derived" } else { "given" };
    fields.insert("nameSource".to_owned(), json!(source));
    fields.insert("status".to_owned(), json!(status));
    fields.insert("waitingFor".to_owned(), waiting);
    let updated = ago(now, draw.below(120_000));
    fields.insert("statusUpdatedAt".to_owned(), json!(updated.0));
    let start = draw
        .pick(&[json!("1000"), json!("1000"), Value::Null])
        .clone();
    fields.insert("procStart".to_owned(), start);
    fields.insert("kind".to_owned(), json!("interactive"));
    Value::Object(fields).to_string()
}

pub(super) fn title_path(session: &Session) -> Option<String> {
    let folder: String = session
        .cwd?
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Some(format!(
        "/home/.claude/projects/{folder}/{}.jsonl",
        session.id
    ))
}

pub(super) fn title(session: &Session) -> String {
    format!(
        "{{\"type\":\"user\",\"text\":\"hello\"}}\n{{\"type\":\"summary\",\"aiTitle\":\"{}\"}}\n",
        session.title
    )
}

pub(super) fn status(draw: &mut Draw, session_id: &str) -> String {
    let mut fields = Map::new();
    fields.insert("session_id".to_owned(), json!(session_id));
    fields.insert(
        "context_window".to_owned(),
        json!({"used_percentage": draw.below(100)}),
    );
    fields.insert(
        "cost".to_owned(),
        json!({"total_cost_usd": f64::from(draw.below(900)) / 100.0}),
    );
    if draw.chance(30) {
        fields.insert(
            "rate_limits".to_owned(),
            json!({"five_hour": {"used_percentage": draw.below(100), "resets_at": 1_800_010_000}}),
        );
    }
    Value::Object(fields).to_string()
}

pub(super) fn user_settings(draw: &mut Draw) -> String {
    if draw.chance(8) {
        return "{\"settleMs\": ".to_owned();
    }
    let mut fields = Map::new();
    let choices: [(&str, u32, &[Value]); 7] = [
        (
            "settleMs",
            60,
            &[
                json!(5),
                json!(10),
                json!(15),
                json!(300),
                json!(1200),
                json!(1200),
            ],
        ),
        ("bubbleMs", 30, &[json!(2000), json!(7000), json!(20000)]),
        ("gapMs", 25, &[json!(0), json!(1200), json!(3000)]),
        (
            "life",
            30,
            &[json!("lively"), json!("calm"), json!("frozen")],
        ),
        ("dozeMs", 20, &[json!(0), json!(5000), json!(20000)]),
        ("decisionResultMs", 15, &[json!(1200), json!(600)]),
        ("unknownKey", 10, &[json!(3)]),
    ];
    for (key, chance, values) in choices {
        if draw.chance(chance) {
            fields.insert(key.to_owned(), draw.pick(values).clone());
        }
    }
    Value::Object(fields).to_string()
}

pub(super) fn personal_language(draw: &mut Draw) -> String {
    if draw.chance(10) {
        return "{oops".to_owned();
    }
    let busy = *draw.pick(&["occupé !", "busy bee", "働いている"]);
    json!({"phrases": {"labels": {"busy": busy, "done": "fini !"}}, "format": {"now": "tout de suite"}})
        .to_string()
}

pub(super) fn pending(draw: &mut Draw, now: Millis, prefix: &str) -> Vec<(String, String, Millis)> {
    let mut files = Vec::new();
    for index in 0..draw.below(5) {
        let name = format!("{prefix}{index}.json");
        let (text, age) = match draw.below(10) {
            0..=3 => (
                hook(draw, "req-old", &[]).0.to_string(),
                draw.below(120_000),
            ),
            4..=7 => {
                let age = if draw.chance(50) {
                    draw.below(COMMAND_AGE + 1)
                } else {
                    COMMAND_AGE + 1 + draw.below(60_000)
                };
                (command(draw).1, age)
            }
            8 => {
                let full = hook(draw, "req-old", &[]).0.to_string();
                (cut(draw, &full), draw.below(60_000))
            }
            _ => (unreadable(draw), draw.below(60_000)),
        };
        files.push((name, text, ago(now, age)));
    }
    if draw.chance(15) {
        files.push((format!("{prefix}notes.tmp"), "x".to_owned(), now));
    }
    files
}
