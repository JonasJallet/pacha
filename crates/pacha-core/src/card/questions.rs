use super::{
    Card, Field, MAX_LINE, QUESTION_ROOM, named, plain, short_first, text_in, unlike_a_field,
    value_text,
};
use crate::basics;
use crate::reader::{Label, Question, Tone, inner, is_object_or_array, is_true};
use crate::text::{button_text, exact, is_symbol, marks_a_symbol, one_line, truncate, visible};
use serde_json::Value;

const MAX_LABEL: usize = 80;
const BUTTON: usize = 32;
const TWO_EM_DASH: char = '\u{2e3a}';
const THREE_EM_DASH: char = '\u{2e3b}';

fn loose_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(value) => basics::to_text(value),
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
    match letter {
        TWO_EM_DASH => 4,
        THREE_EM_DASH => 6,
        _ if marks_a_symbol(letter) => 0,
        _ if wide(letter) || is_symbol(letter) => 2,
        _ => 1,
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
        question: basics::head(&text, MAX_LINE).to_owned(),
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
    let description = inner(Some(option), "description");
    let alone = |name: &str| {
        if description.is_some() {
            name.to_owned()
        } else {
            unlike_a_field(name)
        }
    };
    let meaning = description
        .map(|description| one_line(&format!("{name}: {}", visible(&value_text(description)))))
        .or_else(|| (!buttons || label.shown != name).then(|| alone(&name)));
    let answer = meaning.map(|text| Field {
        text,
        tone: Tone::Muted,
    });
    let others = named(
        option,
        &format!("{}.", alone(&one_line(&exact(&label.sent)))),
        &[],
        &["label", "description"],
        &[],
    );
    let others = others.iter().map(|given| Field::new(given, Tone::Muted));
    (answer, others.collect())
}

pub(super) fn describe_question(card: &mut Card, data: &Value, said: &[&str]) -> Vec<Question> {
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
        whole = (basics::utf16_len(&question.question) > QUESTION_ROOM)
            .then(|| visible(&loose_text(inner(Some(entry), "question"))));
    }
    let given = card.within(given);
    let mut fields: Vec<Field> = given
        .iter()
        .map(|given| Field::new(given, Tone::Muted))
        .collect();
    fields.extend(options);
    answers.extend(short_first(fields));
    if let Some(text) = &whole {
        card.body(text, answers.len());
    }
    card.fields(&answers, 0);
    questions
}
