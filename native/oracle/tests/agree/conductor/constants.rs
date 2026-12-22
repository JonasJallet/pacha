const LATER: &str = include_str!("../../../../core/src/conductor/later.rs");

const DERIVED: [&str; 5] = [
    "RECORD_RESUME",
    "TITLE_RESUME",
    "AFTER_TITLE",
    "AFTER_RECORD",
    "FLUSH_READ_ERROR",
];

fn evaluate(expression: &str, values: &[(&str, i64)]) -> Option<i64> {
    let value = |name: &str| {
        values
            .iter()
            .find(|(other, _)| *other == name)
            .map(|(_, value)| *value)
    };
    match expression.split(" - ").collect::<Vec<_>>().as_slice() {
        [name] => value(name),
        [first, second] => Some(value(first)? - value(second)?),
        _ => None,
    }
}

pub(super) fn read(wrong: &mut Vec<String>) -> Vec<(&'static str, i64)> {
    let mut values = Vec::new();
    let mut derived = Vec::new();
    for line in LATER.lines() {
        let Some((name, rest)) = line
            .strip_prefix("pub(crate) const ")
            .and_then(|rest| rest.split_once(": u32"))
        else {
            continue;
        };
        let expression = rest
            .strip_prefix(" = ")
            .and_then(|value| value.strip_suffix(';'));
        let literal = expression.and_then(|value| value.parse::<i64>().ok());
        match (literal, expression, DERIVED.contains(&name)) {
            (Some(value), _, false) => values.push((name, value)),
            (None, Some(expression), true) => derived.push((name, expression)),
            _ => wrong.push(format!(
                "{name}: `{line}` is neither a literal nor a listed derived expression"
            )),
        }
    }
    wrong.extend(
        DERIVED
            .iter()
            .filter(|name| !derived.iter().any(|(other, _)| other == *name))
            .map(|name| format!("{name}: listed as derived, not a derived expression in later.rs")),
    );
    for (name, expression) in derived {
        match evaluate(expression, &values) {
            Some(value) => values.push((name, value)),
            None => wrong.push(format!("{name}: cannot evaluate `{expression}`")),
        }
    }
    values
}
