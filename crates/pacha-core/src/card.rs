use crate::js;
use crate::reader::{
    FIELDS_ALWAYS_KEPT, Label, Line, Question, Request, RequestKind, SANDBOX, Tone,
    WAYS_OUT_OF_THE_SANDBOX, inner, is_object_or_array, is_true, string,
};
use crate::text::{
    button_text, is_symbol, marks_a_symbol, one_line, truncate, visible, written_out,
};
use serde_json::{Map, Value, json};

const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 12_000;
const MAX_LABEL: usize = 80;
const BUTTON: usize = 14;
const MOST_FIELDS: usize = 1_000;
pub(crate) const SHORT: usize = 240;
const SANDBOX_ROOM: usize = 58;
const CUT_HERE: &str = " …";
const BEFORE_CUT: usize = MAX_LINE - 2;
const SEPARATORS: [char; 2] = ['/', '\\'];
const PATHS: [&str; 3] = ["file_path", "notebook_path", "path"];
const FIELDS_OF_ONE_EDIT: [&str; 3] = ["old_string", "new_string", "replace_all"];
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

pub(crate) fn on_one_line(text: &str) -> String {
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

fn component_text(piece: &str) -> String {
    let name = piece.trim_end_matches(|c| js::is_space(c) || SEPARATORS.contains(&c));
    let edge = piece.get(name.len()..).unwrap_or_default();
    name_text(name) + &name_text(edge)
}

pub(crate) fn path_text(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path.chars().peekable();
    while let Some(c) = rest.next() {
        if c == ':' && rest.peek().is_none_or(|next| js::is_space(*next)) {
            out.push_str(&written_out(c));
        } else {
            out.push(c);
        }
    }
    out.split_inclusive(SEPARATORS)
        .map(component_text)
        .collect()
}

fn known_fields(tool: Option<&str>, data: &Value) -> &'static [&'static str] {
    match tool {
        Some("Write") => &["file_path", "content"],
        Some("Edit") => &["file_path", "old_string", "new_string", "replace_all"],
        Some("MultiEdit") => &["file_path", "edits"],
        Some("WebFetch") => &["url"],
        Some("WebSearch") => &["query"],
        Some("Read") => &["file_path"],
        Some("Grep" | "Glob") => &["path"],
        Some("NotebookEdit") => match inner(Some(data), "edit_mode") {
            Some(mode) if mode != "replace" => {
                &["notebook_path", "edit_mode", "cell_id", "new_source"]
            }
            _ => &["notebook_path", "new_source"],
        },
        _ => &[],
    }
}

fn has_nothing_to_read(value: &Value) -> bool {
    match value {
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
        _ => true,
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) if !text.is_empty() => text.clone(),
        other => js::stringify(other),
    }
}

fn sandbox_text(value: &Value) -> String {
    let reads_false = |text: &str| js::head(js::trim(text), 5).eq_ignore_ascii_case("false");
    if value.as_str().is_some_and(reads_false) {
        js::stringify(value)
    } else {
        on_one_line(&value_text(value))
    }
}

struct Given<'a> {
    name: String,
    value: &'a Value,
    own: bool,
    rank: Option<usize>,
}

impl Given<'_> {
    fn is_the_file(&self) -> bool {
        self.name == "file_path"
    }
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

fn named<'a>(
    data: &'a Value,
    prefix: &str,
    known: &[&str],
    skip: &[&str],
    quiet: &[&str],
) -> Vec<Given<'a>> {
    let colon = written_out(':');
    entries(data)
        .into_iter()
        .filter(|(key, value)| {
            let silent = quiet.contains(&key.as_str()) && **value == Value::Bool(false);
            !silent && !skip.contains(&key.as_str())
        })
        .map(|(key, value)| Given {
            name: format!("{prefix}{}", key.replace(':', &colon)),
            value,
            own: known.contains(&key.as_str()),
            rank: known
                .iter()
                .chain(&FIELDS_ALWAYS_KEPT)
                .position(|kept| prefix.is_empty() && *kept == key),
        })
        .collect()
}

fn plain(name: String, value: &Value) -> Given<'_> {
    Given {
        name,
        value,
        own: false,
        rank: None,
    }
}

fn short_first(fields: Vec<Field>) -> Vec<Field> {
    let (mut fields, long): (Vec<_>, Vec<_>) = fields.into_iter().partition(Field::is_short);
    fields.extend(long);
    fields
}

fn by_length(given: &[Given<'_>], tone: Tone) -> Vec<Field> {
    short_first(given.iter().map(|given| Field::new(given, tone)).collect())
}

fn by_rank(mut given: Vec<Given<'_>>) -> Vec<Given<'_>> {
    given.sort_by_key(|given| given.rank.unwrap_or(usize::MAX));
    given
}

fn around_the_text(given: Vec<Given<'_>>) -> (Vec<Field>, Vec<Field>) {
    let field = |given: &Given<'_>| Field::new(given, Tone::Muted);
    let (own, others): (Vec<_>, Vec<_>) = given.into_iter().partition(|given| given.own);
    let (before, after): (Vec<_>, Vec<_>) = by_rank(own)
        .into_iter()
        .partition(|given| given.is_the_file() || has_nothing_to_read(given.value));
    let mut after: Vec<Field> = after.iter().map(field).collect();
    after.extend(by_length(&others, Tone::Muted));
    (before.iter().map(field).collect(), after)
}

struct Half<'a> {
    key: &'static str,
    text: &'a str,
    sign: &'static str,
    tone: Tone,
}

fn halves_of<'a>(edit: &'a Value, known: &[&str]) -> Vec<Half<'a>> {
    HALVES
        .into_iter()
        .filter(|(key, ..)| known.contains(key))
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

    fn within<'a>(&mut self, mut given: Vec<Given<'a>>) -> Vec<Given<'a>> {
        self.cut |= given.len() > MOST_FIELDS;
        given.sort_by_key(|given| !given.own);
        let ranked = given.iter().filter(|given| given.rank.is_some()).count();
        let mut free = MOST_FIELDS.saturating_sub(ranked);
        given.retain(|given| {
            let stays = given.rank.is_some() || free > 0;
            free = free.saturating_sub(usize::from(given.rank.is_none()));
            stays
        });
        given
    }

    fn mark_last(&mut self) {
        if let Some(last) = self
            .lines
            .last_mut()
            .filter(|last| !last.text.ends_with(CUT_HERE))
        {
            last.text = format!("{}{CUT_HERE}", js::head(&last.text, BEFORE_CUT));
        }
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
        let mut missing = false;
        for (index, half) in halves.iter().enumerate() {
            let share = if half.tone == Tone::Removed {
                &mut removed
            } else {
                &mut added
            };
            let room = share.allowance();
            if missing && room > 0 {
                self.mark_last();
            }
            missing = room == 0;
            let followed = later > 0 || index + 1 < halves.len();
            let kept = self.add_text(half.text, half.sign, half.tone, room, followed);
            share.spend(kept);
        }
        if missing && later > 0 {
            self.mark_last();
        }
    }

    fn sandbox<'a>(&mut self, data: &Value, ways: &[&'a str]) -> Vec<&'a str> {
        let mut said = Vec::new();
        for way in ways {
            let Some(value) = inner(Some(data), way).filter(|value| **value != Value::Bool(false))
            else {
                continue;
            };
            let text = visible(&format!("{way}: {}", sandbox_text(value)));
            self.lines.push(Line {
                text: truncate(&text, SANDBOX_ROOM),
                tone: Tone::Removed,
            });
            let whole = js::utf16_len(&text) <= SANDBOX_ROOM;
            if whole || *way == SANDBOX {
                self.cut |= !whole;
                said.push(*way);
            }
        }
        said
    }

    fn path(&mut self, path: Option<(&str, &str)>, later: usize) {
        if let Some((_, path)) = path {
            self.add_text(&path_text(path), "", Tone::Muted, 1, later > 0);
        }
    }
}

fn loose_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(value) => js::to_js_string(value),
    }
}

fn wide(letter: char) -> bool {
    matches!(
        u32::from(letter),
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F100..=0x1F1FF
    )
}

fn columns(letter: char) -> usize {
    if marks_a_symbol(letter) {
        0
    } else if wide(letter) || is_symbol(letter) {
        2
    } else {
        1
    }
}

pub fn buttons_fit(labels: &[Label]) -> bool {
    (2..=3).contains(&labels.len())
        && labels
            .iter()
            .all(|label| label.shown.chars().map(columns).sum::<usize>() <= BUTTON)
}

fn label_of(option: &Value) -> Option<Label> {
    let sent = text_in(option, "label")?;
    let shown = truncate(&one_line(&visible(&button_text(sent))), MAX_LABEL);
    (!shown.is_empty()).then(|| Label {
        shown,
        sent: sent.to_owned(),
    })
}

fn listed<'a>(data: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    inner(Some(data), key).and_then(Value::as_array)
}

fn question_of(index: usize, entry: &Value) -> Question {
    let asked = inner(Some(entry), "question");
    let text = one_line(&visible(&loose_text(asked)));
    let answerable = index == 0 && asked.is_some_and(Value::is_string);
    Question {
        question: js::head(&text, MAX_LINE).to_owned(),
        labels: listed(entry, "options")
            .filter(|_| answerable)
            .into_iter()
            .flatten()
            .filter_map(label_of)
            .collect(),
        multi_select: is_true(inner(Some(entry), "multiSelect")),
    }
}

fn option_fields(option: &Value, index: usize, buttons: bool) -> (Option<Field>, Vec<Field>) {
    let Some(label) = label_of(option) else {
        let whole = plain(format!("options.{index}"), option);
        return (None, vec![Field::new(&whole, Tone::Muted)]);
    };
    let name = one_line(&visible(&label.sent));
    let meaning = inner(Some(option), "description")
        .map(|description| one_line(&visible(&format!("{name}: {}", value_text(description)))))
        .or_else(|| (!buttons).then(|| name.clone()));
    let answer = meaning.map(|text| Field {
        text,
        tone: Tone::Muted,
    });
    let others = named(
        option,
        &format!("{name}."),
        &[],
        &["label", "description"],
        &[],
    );
    let others = others.iter().map(|given| Field::new(given, Tone::Muted));
    (answer, others.collect())
}

fn describe_question(card: &mut Lines, data: &Value, said: &[&str]) -> Vec<Question> {
    let entries = listed(data, "questions");
    let mut skip = said.to_vec();
    skip.extend(entries.map(|_| "questions"));
    let mut given = named(data, "", &[], &skip, &[]);
    let (asked, others): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .flatten()
        .enumerate()
        .partition(|(_, entry)| is_object_or_array(entry));
    given.extend(
        others
            .into_iter()
            .map(|(index, entry)| plain(format!("questions.{index}"), entry)),
    );
    let questions: Vec<Question> = asked
        .iter()
        .map(|(index, entry)| question_of(*index, entry))
        .collect();
    let (mut whole, mut answers, mut options) = (None, Vec::new(), Vec::new());
    if let ([(_, entry)], [question]) = (asked.as_slice(), questions.as_slice()) {
        let offered = listed(entry, "options");
        let mut skip: Vec<&str> = text_in(entry, "question")
            .filter(|_| !question.question.is_empty())
            .map(|_| "question")
            .into_iter()
            .collect();
        skip.extend(offered.map(|_| "options"));
        given.extend(named(entry, "", &[], &skip, &["multiSelect"]));
        let buttons = buttons_fit(&question.labels);
        for (index, option) in offered.into_iter().flatten().enumerate() {
            let (answer, others) = option_fields(option, index, buttons);
            answers.extend(answer);
            options.extend(others);
        }
        whole = (js::utf16_len(&question.question) > SHORT)
            .then(|| loose_text(inner(Some(entry), "question")));
    }
    let given = card.within(given);
    let mut fields: Vec<Field> = given
        .iter()
        .map(|given| Field::new(given, Tone::Muted))
        .collect();
    fields.extend(options);
    let fields = short_first(fields);
    if let Some(text) = whole {
        card.body(&text, answers.len() + fields.len());
    }
    card.fields(&answers, fields.len());
    card.fields(&fields, 0);
    questions
}

fn describe_command(card: &mut Lines, data: &Value, known: &[&str], said: &[&str], command: &str) {
    let skip = [said, &["command"]].concat();
    let quiet = [&WAYS_OUT_OF_THE_SANDBOX[..], &["run_in_background"]].concat();
    let given = named(data, "", known, &skip, &quiet);
    let fields = by_length(&card.within(given), Tone::Muted);
    card.body(command, fields.len());
    card.fields(&fields, 0);
}

fn describe_edit(card: &mut Lines, data: &Value, known: &[&str], said: &[&str]) {
    let quiet = ["replace_all"];
    let path = path_of(data);
    let edits = inner(Some(data), "edits")
        .and_then(Value::as_array)
        .filter(|edits| known.contains(&"edits") && !edits.is_empty());
    let mut halves = halves_of(data, known);
    let mut skip = said.to_vec();
    skip.extend(path.map(|(key, _)| key));
    skip.extend(halves.iter().map(|half| half.key));
    skip.extend(edits.map(|_| "edits"));
    let mut fields = named(data, "", known, &skip, &quiet);
    for (index, edit) in edits.into_iter().flatten().enumerate() {
        let name = format!("edits.{index}");
        if edit.as_object().is_some_and(|edit| !edit.is_empty()) {
            let own = halves_of(edit, &FIELDS_OF_ONE_EDIT);
            let skip: Vec<&str> = own.iter().map(|half| half.key).collect();
            fields.extend(named(
                edit,
                &format!("{name}."),
                &FIELDS_OF_ONE_EDIT,
                &skip,
                &quiet,
            ));
            halves.extend(own);
        } else {
            fields.push(Given {
                name,
                value: edit,
                own: true,
                rank: None,
            });
        }
    }
    let (before, after) = around_the_text(card.within(fields));
    card.path(path, before.len() + halves.len() + after.len());
    card.fields(&before, halves.len() + after.len());
    card.halves(&halves, after.len());
    card.fields(&after, 0);
}

fn describe_write(card: &mut Lines, data: &Value, known: &[&str], said: &[&str]) {
    let path = path_of(data);
    let content = text_in(data, "content");
    let mut skip = said.to_vec();
    skip.extend(path.map(|(key, _)| key));
    skip.extend(content.map(|_| "content"));
    let given = named(data, "", known, &skip, &[]);
    let (before, after) = around_the_text(card.within(given));
    let body = usize::from(content.is_some());
    card.path(path, before.len() + body + after.len());
    card.fields(&before, body + after.len());
    if let Some(content) = content {
        card.body(content, after.len());
    }
    card.fields(&after, 0);
}

fn describe_other(card: &mut Lines, data: &Value, known: &[&str], said: &[&str], tone: Tone) {
    let given = card.within(named(data, "", known, said, &[]));
    let (first, others): (Vec<_>, Vec<_>) =
        given.into_iter().partition(|given| given.rank.is_some());
    let mut fields: Vec<Field> = by_rank(first)
        .iter()
        .map(|given| Field::new(given, tone))
        .collect();
    fields.extend(by_length(&others, tone));
    card.fields(&fields, 0);
}

pub(crate) fn unread(tool: Option<&str>) -> Request {
    let kind = match tool {
        Some("AskUserQuestion") => RequestKind::Question,
        Some("ExitPlanMode") => RequestKind::Plan,
        _ => RequestKind::Other,
    };
    Request {
        kind,
        lines: Vec::new(),
        questions: Vec::new(),
        truncated: true,
    }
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
    if tool == Some("ExitPlanMode") {
        return Request {
            truncated: false,
            ..unread(tool)
        };
    }
    let mut card = Lines {
        lines: Vec::new(),
        cut: clipped,
    };
    let known = known_fields(tool, data);
    let ways: &[&str] = if tool == Some("Bash") {
        &WAYS_OUT_OF_THE_SANDBOX
    } else {
        &[SANDBOX]
    };
    let said = card.sandbox(data, ways);
    if tool == Some("AskUserQuestion") {
        let questions = describe_question(&mut card, data, &said);
        return Request {
            kind: RequestKind::Question,
            lines: card.lines,
            questions,
            truncated: card.cut,
        };
    }
    let command = text_in(data, "command").filter(|_| tool == Some("Bash"));
    let kind = if let Some(command) = command {
        describe_command(&mut card, data, known, &said, command);
        RequestKind::Command
    } else if matches!(tool, Some("Edit" | "MultiEdit")) {
        describe_edit(&mut card, data, known, &said);
        if card.lines.is_empty() {
            describe_other(&mut card, data, &[], &said, Tone::Muted);
        }
        RequestKind::Edit
    } else if tool == Some("Write") {
        describe_write(&mut card, data, known, &said);
        RequestKind::Write
    } else {
        describe_other(&mut card, data, known, &said, Tone::Plain);
        RequestKind::Other
    };
    Request {
        kind,
        lines: card.lines,
        questions: Vec::new(),
        truncated: card.cut,
    }
}
