use pacha_core::time::Millis;
use pacha_oracle::{Draw, any_value};
use serde_json::{Map, Value, json};

const T0: Millis = Millis(1_800_000_000_000);

const UNKNOWN_STATES: [&str; 5] = ["asleep", "Busy", "", "waiting", "gone"];

const TIME_KEYS: [&str; 9] = [
    "since",
    "lastEventAt",
    "dueAt",
    "createdAt",
    "resetsAt",
    "at",
    "quotaBackAt",
    "quotaBackDoneFor",
    "lastForgottenAt",
];

const COUNT_KEYS: [&str; 7] = [
    "background",
    "shown",
    "stage",
    "attentionPeak",
    "pid",
    "priority",
    "sequence",
];

const SHARE_KEYS: [&str; 5] = ["pct", "contextPct", "contextStep", "cost", "step"];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    area: u32,
    index: u32,
    key: u32,
}

#[derive(Debug)]
pub(crate) enum Damage {
    Removed(Spot),
    Retyped(Spot, Value, u32),
    UnknownState(u32, &'static str),
    Version,
    NotSessions(Value),
    WrongKind(u32, u32),
    Duplicate(u32, u32),
    Decimal(u32),
}

pub(super) fn damages(draw: &mut Draw) -> Vec<Damage> {
    (0..=draw.below(4)).map(|_| damage(draw)).collect()
}

fn spot(draw: &mut Draw) -> Spot {
    Spot {
        area: draw.below(10),
        index: draw.next(),
        key: draw.next(),
    }
}

fn damage(draw: &mut Draw) -> Damage {
    match draw.below(100) {
        0..20 => Damage::Removed(spot(draw)),
        20..40 => {
            let place = spot(draw);
            let value = any_value(draw, 2);
            let value = calmed(draw, value, 0);
            Damage::Retyped(place, value, draw.next())
        }
        40..50 => Damage::UnknownState(draw.next(), draw.pick(&UNKNOWN_STATES)),
        50..54 => Damage::Version,
        54..58 => Damage::NotSessions(match draw.below(5) {
            0 => json!({}),
            1 => json!("sessions"),
            2 => json!(1),
            3 => Value::Null,
            _ => json!({"0": {"id": "11111111-0000-4000-8000-000000000001", "state": "busy"}}),
        }),
        58..74 => Damage::WrongKind(draw.next(), draw.next()),
        74..86 => Damage::Duplicate(draw.next(), draw.next()),
        _ => Damage::Decimal(draw.next()),
    }
}

fn calmed(draw: &mut Draw, value: Value, depth: u32) -> Value {
    match value {
        Value::Number(_) if depth > 0 => json!(draw.below(100) + 1),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| calmed(draw, item, depth + 1))
                .collect(),
        ),
        Value::Object(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, item)| {
                    let item = calmed(draw, item, depth + 1);
                    (key, item)
                })
                .collect(),
        ),
        other => other,
    }
}

fn nth(count: usize, choice: u32) -> Option<usize> {
    usize::try_from(choice).ok()?.checked_rem(count)
}

fn item(list: Option<&mut Value>, choice: u32) -> Option<&mut Map<String, Value>> {
    let items = list?.as_array_mut()?;
    let index = nth(items.len(), choice)?;
    items.get_mut(index)?.as_object_mut()
}

impl Spot {
    fn object(self, snapshot: &mut Value) -> Option<&mut Map<String, Value>> {
        match self.area {
            0 => snapshot.as_object_mut(),
            1..=5 => item(snapshot.get_mut("sessions"), self.index),
            6..=8 => item(snapshot.get_mut("notices"), self.index),
            _ => {
                let name = if self.index.is_multiple_of(2) {
                    "fiveHour"
                } else {
                    "sevenDay"
                };
                snapshot.get_mut("quota")?.get_mut(name)?.as_object_mut()
            }
        }
    }

    fn find(self, snapshot: &mut Value) -> Option<(&mut Map<String, Value>, String)> {
        let object = self.object(snapshot)?;
        let index = nth(object.len(), self.key)?;
        let key = object.keys().nth(index)?.clone();
        Some((object, key))
    }
}

fn ranged_number(key: &str, choice: u32) -> Value {
    if TIME_KEYS.contains(&key) {
        let offset = (i64::from(choice) - 2_147_483_648) * 146;
        json!(T0.0 + offset)
    } else if COUNT_KEYS.contains(&key) {
        json!(choice % 2_147_483_648)
    } else if SHARE_KEYS.contains(&key) {
        json!(f64::from(choice % 10_001) / 100.0)
    } else if key == "version" {
        json!(1 + choice % 2)
    } else {
        json!(choice % 100)
    }
}

fn wrong_kind(current: Option<&Value>, choice: u32) -> Value {
    let candidates = [
        json!("permission"),
        json!("question"),
        json!("failed"),
        json!("done"),
        json!("Done"),
        json!("quota"),
        json!(""),
        Value::Null,
        json!(3),
        json!(true),
    ];
    let left: Vec<&Value> = candidates
        .iter()
        .filter(|candidate| Some(*candidate) != current)
        .collect();
    nth(left.len(), choice)
        .and_then(|index| left.get(index))
        .map_or(Value::Null, |kind| (*kind).clone())
}

fn whole_numbers(value: &mut Value, target: usize, seen: &mut usize) -> bool {
    match value {
        Value::Number(number) if number.is_u64() || number.is_i64() => {
            if *seen == target {
                *value = number.as_f64().map_or(Value::Null, |whole| json!(whole));
                return true;
            }
            *seen += 1;
            false
        }
        Value::Array(items) => items
            .iter_mut()
            .any(|item| whole_numbers(item, target, seen)),
        Value::Object(entries) => entries
            .values_mut()
            .any(|item| whole_numbers(item, target, seen)),
        _ => false,
    }
}

impl Damage {
    pub(crate) fn apply(&self, snapshot: &mut Value) {
        match self {
            Damage::Removed(spot) => {
                if let Some((object, key)) = spot.find(snapshot) {
                    object.shift_remove(&key);
                }
            }
            Damage::Retyped(spot, value, choice) => {
                if let Some((object, key)) = spot.find(snapshot) {
                    let value = if value.is_number() {
                        ranged_number(&key, *choice)
                    } else {
                        value.clone()
                    };
                    object.insert(key, value);
                }
            }
            Damage::UnknownState(choice, state) => {
                if let Some(session) = item(snapshot.get_mut("sessions"), *choice) {
                    session.insert("state".to_owned(), json!(state));
                }
            }
            Damage::Version => {
                if let Some(root) = snapshot.as_object_mut() {
                    root.insert("version".to_owned(), json!(2));
                }
            }
            Damage::NotSessions(value) => {
                if let Some(root) = snapshot.as_object_mut() {
                    root.insert("sessions".to_owned(), value.clone());
                }
            }
            Damage::WrongKind(index, choice) => {
                if let Some(notice) = item(snapshot.get_mut("notices"), *index) {
                    let kind = wrong_kind(notice.get("kind"), *choice);
                    notice.insert("kind".to_owned(), kind);
                }
            }
            Damage::Duplicate(first, second) => duplicate(snapshot, *first, *second),
            Damage::Decimal(choice) => {
                let mut count = 0;
                whole_numbers(snapshot, usize::MAX, &mut count);
                if let Some(target) = nth(count, *choice) {
                    whole_numbers(snapshot, target, &mut 0);
                }
            }
        }
    }
}

fn duplicate(snapshot: &mut Value, first: u32, second: u32) {
    let Some(sessions) = snapshot.get_mut("sessions").and_then(Value::as_array_mut) else {
        return;
    };
    let count = sessions.len();
    let Some(from) = nth(count, first) else {
        return;
    };
    let Some(source) = sessions.get(from).cloned() else {
        return;
    };
    if count == 1 {
        sessions.push(source);
        return;
    }
    let Some(shift) = nth(count - 1, second) else {
        return;
    };
    let to = if shift >= from { shift + 1 } else { shift };
    let id = source.get("id").cloned().unwrap_or_default();
    if let Some(target) = sessions.get_mut(to).and_then(Value::as_object_mut) {
        target.insert("id".to_owned(), id);
    }
}
