use crate::js;
use crate::reader::{
    FIELDS_ALWAYS_KEPT, Line, Question, Request, RequestKind, Tone, inner, is_object_or_array,
    is_true, string,
};
use crate::text::{one_line, truncate, visible, written_out};
use serde_json::{Map, Value, json};

const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 12_000;
const MAX_LABEL: usize = 80;
const MOST_FIELDS: usize = 1_000;
const SHORT: usize = 240;
const CUT_HERE: &str = " …";
const BEFORE_CUT: usize = MAX_LINE - 2;
const SANDBOX: &str = "dangerouslyDisableSandbox";
const PATHS: [&str; 3] = ["file_path", "notebook_path", "path"];
const HALVES: [(&str, &str, Tone); 2] = [
    ("old_string", "- ", Tone::Removed),
    ("new_string", "+ ", Tone::Added),
];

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

fn text_in<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    string(inner(Some(data), key)).filter(|text| !text.is_empty())
}

fn on_one_line(text: &str) -> String {
    text.replace('\n', &written_out('\n'))
}

fn name_text(name: &str) -> String {
    let rest = name.trim_start_matches(js::is_space);
    let margin: String = name
        .chars()
        .take_while(|c| js::is_space(*c))
        .map(written_out)
        .collect();
    format!("{margin}{}", on_one_line(rest))
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) if !text.is_empty() => text.clone(),
        other => js::stringify(other),
    }
}

struct Given<'a> {
    name: String,
    value: &'a Value,
    kept: bool,
}

struct Field {
    text: String,
    tone: Tone,
}

impl Field {
    fn new(given: &Given<'_>, tone: Tone) -> Field {
        let name = name_text(&given.name);
        let value = value_text(given.value).replace('\n', "\n  ");
        Field {
            text: format!("{name}: {value}"),
            tone,
        }
    }

    fn is_short(&self) -> bool {
        !self.text.contains('\n') && js::utf16_len(&visible(&self.text)) <= SHORT
    }
}

fn named<'a>(data: &'a Value, prefix: &str, skip: &[&str], quiet: &[&str]) -> Vec<Given<'a>> {
    entries(data)
        .into_iter()
        .filter(|(key, value)| {
            let silent = quiet.contains(&key.as_str()) && **value == Value::Bool(false);
            !silent && !skip.contains(&key.as_str())
        })
        .map(|(key, value)| Given {
            name: format!("{prefix}{key}"),
            value,
            kept: prefix.is_empty() && FIELDS_ALWAYS_KEPT.contains(&key.as_str()),
        })
        .collect()
}

struct Half<'a> {
    key: &'static str,
    text: &'a str,
    sign: &'static str,
    tone: Tone,
}

fn halves_of(edit: &Value) -> Vec<Half<'_>> {
    HALVES
        .into_iter()
        .filter_map(|(key, sign, tone)| {
            text_in(edit, key).map(|text| Half {
                key,
                text,
                sign,
                tone,
            })
        })
        .collect()
}

fn path_of(data: &Value) -> Option<(&'static str, &str)> {
    let given = |key: &&str| inner(Some(data), key).is_some_and(|value| !value.is_null());
    let key = PATHS.into_iter().find(given)?;
    Some((key, text_in(data, key)?))
}

struct Share {
    room: usize,
    waiting: usize,
}

impl Share {
    fn allowance(&mut self) -> usize {
        self.waiting = self.waiting.saturating_sub(1);
        self.room.saturating_sub(self.waiting).max(1).min(self.room)
    }

    fn spend(&mut self, lines: usize) {
        self.room = self.room.saturating_sub(lines);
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

    fn add_text(
        &mut self,
        text: &str,
        sign: &str,
        tone: Tone,
        room: usize,
        followed: bool,
    ) -> usize {
        let mut pieces = text.split('\n').peekable();
        let mut kept = 0;
        while kept < room
            && let Some(piece) = pieces.next()
        {
            kept += 1;
            let shown = visible(&format!("{sign}{piece}"));
            let goes_on = pieces.peek().is_some();
            let stops = goes_on && kept == room;
            let cut = stops || js::utf16_len(&shown) > MAX_LINE;
            let text = if cut && (followed || (goes_on && !stops)) {
                format!("{}{CUT_HERE}", js::head(&shown, BEFORE_CUT))
            } else {
                js::head(&shown, MAX_LINE).to_owned()
            };
            self.cut |= cut;
            self.lines.push(Line { text, tone });
        }
        self.cut |= pieces.peek().is_some();
        kept
    }

    fn sorted(&mut self, given: &[Given<'_>], tone: Tone) -> (Vec<Field>, Vec<Field>) {
        self.cut |= given.len() > MOST_FIELDS;
        let kept = given.iter().filter(|given| given.kept).count();
        let mut free = MOST_FIELDS.saturating_sub(kept);
        given
            .iter()
            .filter(|given| {
                let stays = given.kept || free > 0;
                free = free.saturating_sub(usize::from(!given.kept));
                stays
            })
            .map(|given| Field::new(given, tone))
            .partition(Field::is_short)
    }

    fn fields(&mut self, fields: &[Field], later: usize) {
        let mut share = Share {
            room: self.room(),
            waiting: fields.len() + later,
        };
        for field in fields {
            let room = share.allowance();
            let followed = share.waiting > 0 || field.text.split('\n').count() > room;
            let kept = self.add_text(&field.text, "", field.tone, room, followed);
            share.spend(kept);
        }
    }

    fn body(&mut self, text: &str, later: usize) {
        let mut share = Share {
            room: self.room(),
            waiting: later + 1,
        };
        self.add_text(text, "", Tone::Plain, share.allowance(), later > 0);
    }

    fn halves(&mut self, halves: &[Half<'_>], later: usize) {
        let room = self.room().saturating_sub(later);
        let count = |tone| halves.iter().filter(|half| half.tone == tone).count();
        let mut removed = Share {
            room: room.div_ceil(2),
            waiting: count(Tone::Removed),
        };
        let mut added = Share {
            room: room / 2,
            waiting: count(Tone::Added),
        };
        for (index, half) in halves.iter().enumerate() {
            let share = if half.tone == Tone::Removed {
                &mut removed
            } else {
                &mut added
            };
            let followed = later > 0 || index + 1 < halves.len();
            let kept = self.add_text(half.text, half.sign, half.tone, share.allowance(), followed);
            share.spend(kept);
        }
    }

    fn sandbox(&mut self, data: &Value) -> Option<&'static str> {
        let value = inner(Some(data), SANDBOX).filter(|value| **value != Value::Bool(false))?;
        let said = visible(&format!("{SANDBOX}: {}", on_one_line(&value_text(value))));
        self.cut |= js::utf16_len(&said) > SHORT;
        self.lines.push(Line {
            text: truncate(&said, SHORT),
            tone: Tone::Removed,
        });
        Some(SANDBOX)
    }

    fn path(&mut self, path: Option<(&str, &str)>, later: usize) {
        if let Some((_, path)) = path {
            self.add_text(&on_one_line(path), "", Tone::Muted, 1, later > 0);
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

fn describe_command(card: &mut Lines, data: &Value, command: &str, quiet: &[&str]) {
    let mut skip = vec!["command"];
    skip.extend(card.sandbox(data));
    let (short, long) = card.sorted(&named(data, "", &skip, quiet), Tone::Muted);
    card.body(command, short.len() + long.len());
    card.fields(&short, long.len());
    card.fields(&long, 0);
}

fn describe_edit(card: &mut Lines, data: &Value, quiet: &[&str]) {
    let path = path_of(data);
    let edits = inner(Some(data), "edits")
        .and_then(Value::as_array)
        .filter(|edits| !edits.is_empty());
    let mut halves = halves_of(data);
    let mut skip = Vec::from_iter(card.sandbox(data));
    skip.extend(path.map(|(key, _)| key));
    skip.extend(halves.iter().map(|half| half.key));
    skip.extend(edits.map(|_| "edits"));
    let mut fields = named(data, "", &skip, quiet);
    for (index, edit) in edits.into_iter().flatten().enumerate() {
        let name = format!("edits.{index}");
        if edit.as_object().is_some_and(|edit| !edit.is_empty()) {
            let own = halves_of(edit);
            let skip: Vec<&str> = own.iter().map(|half| half.key).collect();
            fields.extend(named(edit, &format!("{name}."), &skip, quiet));
            halves.extend(own);
        } else {
            fields.push(Given {
                name,
                value: edit,
                kept: false,
            });
        }
    }
    let (short, long) = card.sorted(&fields, Tone::Muted);
    card.path(path, short.len() + halves.len() + long.len());
    card.fields(&short, halves.len() + long.len());
    card.halves(&halves, long.len());
    card.fields(&long, 0);
}

fn describe_write(card: &mut Lines, data: &Value, quiet: &[&str]) {
    let path = path_of(data);
    let content = text_in(data, "content");
    let mut skip = Vec::from_iter(card.sandbox(data));
    skip.extend(path.map(|(key, _)| key));
    skip.extend(content.map(|_| "content"));
    let (short, long) = card.sorted(&named(data, "", &skip, quiet), Tone::Muted);
    let body = usize::from(content.is_some());
    card.path(path, short.len() + body + long.len());
    card.fields(&short, body + long.len());
    if let Some(content) = content {
        card.body(content, long.len());
    }
    card.fields(&long, 0);
}

fn describe_other(card: &mut Lines, data: &Value, quiet: &[&str]) {
    let skip = Vec::from_iter(card.sandbox(data));
    let (short, long) = card.sorted(&named(data, "", &skip, quiet), Tone::Plain);
    card.fields(&short, long.len());
    card.fields(&long, 0);
}

pub(crate) fn describe_request(
    tool: Option<&str>,
    input: Option<&Value>,
    clipped: bool,
) -> Request {
    let made = match input {
        Some(value) if !value.is_null() && !is_object_or_array(value) => {
            json!({"tool_input": value})
        }
        _ => Value::Object(Map::new()),
    };
    let data = input
        .filter(|value| is_object_or_array(value))
        .unwrap_or(&made);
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
    let mut card = Lines {
        lines: Vec::new(),
        cut: clipped,
    };
    let quiet: &[&str] = match tool {
        Some("Bash") => &[SANDBOX, "run_in_background"],
        Some("Edit" | "MultiEdit") => &["replace_all"],
        _ => &[],
    };
    let command = text_in(data, "command").filter(|_| tool == Some("Bash"));
    let kind = if let Some(command) = command {
        describe_command(&mut card, data, command, quiet);
        RequestKind::Command
    } else if matches!(tool, Some("Edit" | "MultiEdit")) {
        describe_edit(&mut card, data, quiet);
        RequestKind::Edit
    } else if tool == Some("Write") {
        describe_write(&mut card, data, quiet);
        RequestKind::Write
    } else {
        describe_other(&mut card, data, quiet);
        RequestKind::Other
    };
    Request {
        kind,
        lines: card.lines,
        questions: Vec::new(),
        truncated: card.cut,
    }
}
