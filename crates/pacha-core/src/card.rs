use crate::js;
use crate::reader::{
    Line, Question, Request, RequestKind, Tone, inner, is_object_or_array, is_true, string,
};
use crate::text::{one_line, visible};
use serde_json::{Map, Value};

const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 12_000;
const MAX_LABEL: usize = 80;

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
                js::head(&shown, MAX_LINE).to_owned()
            } else {
                shown
            };
            self.lines.push(Line { text, tone });
            kept += 1;
        }
        kept
    }

    fn fill_text(&mut self, text: &str, tone: Tone) {
        let room = self.room();
        self.add_text(text, tone, room);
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
            self.fill_text(&shown, tone);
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
                js::head(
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
        question: js::head(&one_line(&loose_text(inner(entry, "question"))), MAX_LINE).to_owned(),
        labels,
        multi_select: is_true(inner(entry, "multiSelect")),
    }
}

fn questions_of(data: &Value) -> Vec<Question> {
    match inner(Some(data), "questions") {
        Some(Value::Array(entries)) => entries
            .iter()
            .filter(|entry| is_object_or_array(entry))
            .map(question_of)
            .collect(),
        _ => Vec::new(),
    }
}

fn describe_edit(lines: &mut Lines, data: &Value, path: Option<&Value>) {
    lines.add(path, Tone::Muted, 1);
    let edits: Vec<&Value> = match inner(Some(data), "edits") {
        Some(Value::Array(items)) => items
            .iter()
            .filter(|edit| is_object_or_array(edit))
            .collect(),
        _ => vec![data],
    };
    let replaces = |edit: &Value| is_true(inner(Some(edit), "replace_all"));
    if replaces(data) || edits.iter().any(|edit| replaces(edit)) {
        lines.fill_text("replace_all: true", Tone::Muted);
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

pub(crate) fn describe_request(
    tool: Option<&str>,
    input: Option<&Value>,
    clipped: bool,
) -> Request {
    let empty = Value::Object(Map::new());
    let data = input
        .filter(|value| is_object_or_array(value))
        .unwrap_or(&empty);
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
        lines.fill_text(command, Tone::Plain);
        if is_true(inner(Some(data), "dangerouslyDisableSandbox")) {
            lines.fill_text("dangerouslyDisableSandbox: true", Tone::Removed);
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
