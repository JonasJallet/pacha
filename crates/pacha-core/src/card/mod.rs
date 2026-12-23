mod questions;
mod run;

pub use questions::buttons_fit;

use crate::js;
use crate::reader::{
    FIELDS_ALWAYS_KEPT, Line, Request, RequestKind, SANDBOX, Tone, WAYS_OUT_OF_THE_SANDBOX, inner,
    is_object_or_array, string,
};
use crate::text::{
    Rule, exact, exact_name, told_apart, truncate, visible_again, written, written_out,
};
use questions::describe_question;
use run::{is_another_tool, rule_of_a_cell, rule_of_a_field, rule_of_a_file, rule_of_a_value};
use serde_json::{Map, Value, json};
use std::ops::Range;

const MAX_LINES: usize = 2000;
const MAX_LINE: usize = 12_000;
const MOST_FIELDS: usize = 1_000;
const SHORT: usize = 240;
pub const QUESTION_ROOM: usize = SHORT;
pub const FLAG_ROOM: usize = 58;
pub const FOLDER_ROOM: (usize, usize) = (48, 47);
const CUT_HERE: &str = " …";
const BEFORE_CUT: usize = MAX_LINE - 2;
const SEPARATORS: [char; 2] = ['/', '\\'];
const PATHS: [&str; 3] = ["file_path", "notebook_path", "path"];
const FIELDS_OF_ONE_EDIT: [&str; 3] = ["old_string", "new_string", "replace_all"];
const HALVES: [(&str, &str, Tone); 2] = [
    ("old_string", "- ", Tone::Removed),
    ("new_string", "+ ", Tone::Added),
];
const NO_MARGIN: [&str; 2] = [""; 2];
const FIELD_MARGIN: [&str; 2] = ["", "  "];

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

fn unlike_a_field(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c == ':'
            && rest
                .peek()
                .is_none_or(|next| js::is_space(*next) || *next == '‹')
        {
            out.push_str(&written_out(c));
        } else {
            out.push(c);
        }
    }
    out
}

pub(crate) fn path_text(path: &str) -> String {
    let shown = unlike_a_field(&exact_name(path));
    let pieces = shown.split_inclusive(SEPARATORS);
    pieces.map(component_text).collect()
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
        on_one_line(&exact(&value_text(value)))
    }
}

struct Given<'a> {
    name: String,
    value: &'a Value,
    own: bool,
    rank: Option<usize>,
    rule: Rule,
}

impl Given<'_> {
    fn is_the_file(&self) -> bool {
        self.name == "file_path"
    }

    fn is_a_text(&self) -> bool {
        self.name == "new_source" && !has_nothing_to_read(self.value)
    }
}

struct Field {
    text: String,
    tone: Tone,
}

impl Field {
    fn new(given: &Given<'_>, tone: Tone) -> Field {
        let name = &given.name;
        let value = written(&value_text(given.value), given.rule);
        Field {
            text: format!("{name}: {value}"),
            tone,
        }
    }

    fn is_short(&self) -> bool {
        !self.text.contains('\n') && js::utf16_len(&self.text) <= SHORT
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
            name: format!(
                "{prefix}{}",
                name_text(&exact_name(&key)).replace(':', &colon)
            ),
            value,
            own: known.contains(&key.as_str()),
            rule: rule_of_a_field(&key),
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
        rule: Rule::Read,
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

struct Half {
    key: &'static str,
    text: String,
    sign: &'static str,
    tone: Tone,
}

fn halves_of(edit: &Value, known: &[&str], rule: Rule) -> Vec<Half> {
    let given: Vec<_> = HALVES
        .into_iter()
        .filter(|(key, ..)| known.contains(key))
        .filter_map(|half| text_in(edit, half.0).map(|text| (half, text)))
        .collect();
    let texts: Vec<&str> = given.iter().map(|(_, text)| *text).collect();
    let halves = given.iter().zip(told_apart(&texts, rule));
    halves
        .map(|(((key, sign, tone), _), text)| Half {
            key,
            text,
            sign,
            tone: *tone,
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

struct Card {
    lines: Vec<Line>,
    cut: bool,
    text_at: Option<Range<usize>>,
}

impl Card {
    fn room(&self) -> usize {
        MAX_LINES.saturating_sub(self.lines.len())
    }

    fn add_text(
        &mut self,
        text: &str,
        [first, others]: [&str; 2],
        tone: Tone,
        room: usize,
        followed: bool,
    ) -> usize {
        let mut pieces = text.split('\n').peekable();
        let mut kept = 0;
        while kept < room
            && let Some(piece) = pieces.next()
        {
            let margin = if kept == 0 { first } else { others };
            let shown = format!("{margin}{}", visible_again(piece));
            kept += 1;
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
            let kept = self.add_text(&field.text, FIELD_MARGIN, field.tone, room, followed);
            share.spend(kept);
        }
    }

    fn text_since(&mut self, start: usize) {
        let text = start..self.lines.len();
        self.text_at = Some(text).filter(|text| !text.is_empty());
    }

    fn body(&mut self, text: &str, later: usize) {
        let start = self.lines.len();
        let mut share = Share {
            room: self.room(),
            waiting: later + 1,
        };
        self.add_text(text, NO_MARGIN, Tone::Plain, share.allowance(), later > 0);
        self.text_since(start);
    }

    fn halves(&mut self, halves: &[Half], later: usize) {
        let start = self.lines.len();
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
            let kept = self.add_text(&half.text, [half.sign; 2], half.tone, room, followed);
            share.spend(kept);
        }
        if missing && later > 0 {
            self.mark_last();
        }
        self.text_since(start);
    }

    fn sandbox<'a>(&mut self, data: &Value, ways: &[&'a str]) -> Vec<&'a str> {
        let mut said = Vec::new();
        for way in ways {
            let Some(value) = inner(Some(data), way).filter(|value| **value != Value::Bool(false))
            else {
                continue;
            };
            let text = format!("{way}: {}", sandbox_text(value));
            self.lines.push(Line {
                text: truncate(&text, FLAG_ROOM),
                tone: Tone::Removed,
            });
            let whole = js::utf16_len(&text) <= FLAG_ROOM;
            if whole || *way == SANDBOX {
                self.cut |= !whole;
                said.push(*way);
            }
        }
        said
    }

    fn path(&mut self, path: Option<(&str, &str)>, later: usize) {
        if let Some((_, path)) = path {
            self.add_text(&path_text(path), NO_MARGIN, Tone::Muted, 1, later > 0);
        }
    }
}

fn describe_command(card: &mut Card, data: &Value, known: &[&str], said: &[&str], command: &str) {
    let skip = [said, &["command"]].concat();
    let quiet = [&WAYS_OUT_OF_THE_SANDBOX[..], &["run_in_background"]].concat();
    let given = named(data, "", known, &skip, &quiet);
    let fields = by_length(&card.within(given), Tone::Muted);
    card.body(&exact(command), fields.len());
    card.fields(&fields, 0);
}

fn describe_edit(card: &mut Card, data: &Value, known: &[&str], said: &[&str]) {
    let quiet = ["replace_all"];
    let path = path_of(data);
    let edits = inner(Some(data), "edits")
        .and_then(Value::as_array)
        .filter(|edits| known.contains(&"edits") && !edits.is_empty());
    let every_edit = edits.into_iter().flatten().chain([data]);
    let texts = every_edit.flat_map(|edit| HALVES.iter().filter_map(|half| text_in(edit, half.0)));
    let rule = rule_of_a_file(path.map(|(_, path)| path), texts);
    let mut halves = halves_of(data, known, rule);
    let mut skip = said.to_vec();
    skip.extend(path.map(|(key, _)| key));
    skip.extend(halves.iter().map(|half| half.key));
    skip.extend(edits.map(|_| "edits"));
    let mut fields = named(data, "", known, &skip, &quiet);
    for (index, edit) in edits.into_iter().flatten().enumerate() {
        let name = format!("edits.{index}");
        if edit.as_object().is_some_and(|edit| !edit.is_empty()) {
            let own = halves_of(edit, &FIELDS_OF_ONE_EDIT, rule);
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
                rule: Rule::Read,
            });
        }
    }
    let (before, after) = around_the_text(card.within(fields));
    card.path(path, before.len() + halves.len() + after.len());
    card.fields(&before, halves.len() + after.len());
    card.halves(&halves, after.len());
    card.fields(&after, 0);
}

fn describe_write(card: &mut Card, data: &Value, known: &[&str], said: &[&str]) {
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
        let rule = rule_of_a_file(path.map(|(_, path)| path), [content].into_iter());
        card.body(&written(content, rule), after.len());
    }
    card.fields(&after, 0);
}

fn describe_other(
    card: &mut Card,
    data: &Value,
    known: &[&str],
    said: &[&str],
    tone: Tone,
    other: bool,
) {
    let mut given = card.within(named(data, "", known, said, &[]));
    for given in given.iter_mut().filter(|given| given.rule == Rule::Read) {
        if given.is_a_text() {
            given.rule = rule_of_a_cell(data);
        } else if other {
            given.rule = rule_of_a_value(given.value);
        }
    }
    let (first, others): (Vec<_>, Vec<_>) =
        given.into_iter().partition(|given| given.rank.is_some());
    let first = by_rank(first);
    let text = first.iter().position(Given::is_a_text);
    let mut fields: Vec<Field> = first.iter().map(|given| Field::new(given, tone)).collect();
    fields.extend(by_length(&others, tone));
    if let Some(text) = text {
        let after = fields.split_off(text + 1);
        let written = fields.split_off(text);
        card.fields(&fields, written.len() + after.len());
        let start = card.lines.len();
        card.fields(&written, after.len());
        card.text_since(start);
        fields = after;
    }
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
        text_at: None,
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
    let mut card = Card {
        lines: Vec::new(),
        cut: clipped,
        text_at: None,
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
            text_at: card.text_at,
        };
    }
    let command = text_in(data, "command").filter(|_| tool == Some("Bash"));
    let kind = if let Some(command) = command {
        describe_command(&mut card, data, known, &said, command);
        RequestKind::Command
    } else if matches!(tool, Some("Edit" | "MultiEdit")) {
        describe_edit(&mut card, data, known, &said);
        if card.lines.is_empty() {
            describe_other(&mut card, data, &[], &said, Tone::Muted, false);
        }
        RequestKind::Edit
    } else if tool == Some("Write") {
        describe_write(&mut card, data, known, &said);
        RequestKind::Write
    } else {
        describe_other(
            &mut card,
            data,
            known,
            &said,
            Tone::Plain,
            is_another_tool(tool),
        );
        RequestKind::Other
    };
    Request {
        kind,
        lines: card.lines,
        questions: Vec::new(),
        truncated: card.cut,
        text_at: card.text_at,
    }
}
