use super::Conductor;
use crate::host::Host;
use crate::js;
use crate::time::Millis;
use serde_json::{Map, Value};

const NAMES_VERSION: u32 = 1;
const NAMES_KEPT_MS: f64 = 2_592_000_000.0;
pub(super) const NAMES_TOUCH_MS: Millis = Millis(3_600_000);
const NICKNAME_MAX: usize = 32;
const SESSION_ID_MIN: usize = 8;
const SESSION_ID_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Nickname {
    pub(super) name: String,
    pub(super) seen_at: f64,
}

pub(super) fn is_session_id(id: &str) -> bool {
    (SESSION_ID_MIN..=SESSION_ID_MAX).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

fn valid_nickname(value: &str) -> Option<String> {
    let clean = js::trim(value);
    (clean.chars().count() <= NICKNAME_MAX
        && !clean.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}'))
    .then(|| clean.to_owned())
}

#[expect(
    clippy::float_cmp,
    reason = "the version is a JSON number compared with ===, as conductor.js does"
)]
fn saved_names(saved: &Value) -> Option<&Map<String, Value>> {
    if saved.get("version")?.as_f64()? != f64::from(NAMES_VERSION) {
        return None;
    }
    saved.get("names")?.as_object()
}

pub(super) fn kept_names(saved: &Value, now: Millis) -> Vec<(String, Nickname)> {
    let Some(names) = saved_names(saved) else {
        return Vec::new();
    };
    let now = js::exact_f64(now.0);
    let mut kept: Vec<(String, Nickname)> = Vec::new();
    for (id, entry) in names {
        let name = entry
            .as_object()
            .and_then(|entry| entry.get("name"))
            .and_then(Value::as_str)
            .and_then(valid_nickname)
            .filter(|name| !name.is_empty());
        let seen_at = entry
            .get("seenAt")
            .and_then(Value::as_f64)
            .filter(|seen_at| seen_at.is_finite() && now - seen_at <= NAMES_KEPT_MS);
        if let (true, Some(name), Some(seen_at)) = (is_session_id(id), name, seen_at) {
            kept.push((id.clone(), Nickname { name, seen_at }));
        }
    }
    kept
}

pub(super) fn names_pruned(saved: &Value, kept: usize) -> bool {
    saved_names(saved).is_some_and(|names| names.len() != kept)
}

impl<H: Host> Conductor<H> {
    #[expect(
        clippy::float_cmp,
        reason = "seenAt is compared with !==, as conductor.js does"
    )]
    pub(super) fn touch_names(&mut self, ids: &[String], changed: bool, now: Millis) {
        self.names_touched_at = now;
        let seen = js::exact_f64(now.0);
        let mut dirty = changed;
        for id in ids {
            if let Some((_, nickname)) = self.names.iter_mut().find(|(other, _)| other == id)
                && nickname.seen_at != seen
            {
                nickname.seen_at = seen;
                dirty = true;
            }
        }
        if dirty {
            self.write_names();
        }
    }

    pub(super) fn rename(&mut self, session_id: &str, name: &str, now: Millis) {
        let Some(name) = valid_nickname(name) else {
            return;
        };
        if !is_session_id(session_id) {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        if !engine
            .view(now)
            .sessions
            .iter()
            .any(|line| line.id == session_id)
        {
            return;
        }
        if name.is_empty() {
            self.names.retain(|(id, _)| id != session_id);
        } else {
            let nickname = Nickname {
                name: name.clone(),
                seen_at: js::exact_f64(now.0),
            };
            match self.names.iter_mut().find(|(id, _)| id == session_id) {
                Some((_, entry)) => *entry = nickname,
                None => self.names.push((session_id.to_owned(), nickname)),
            }
        }
        engine.set_nickname(session_id, &name);
        self.write_names();
    }

    fn write_names(&mut self) {
        let names: Map<String, Value> = self
            .names
            .iter()
            .map(|(id, nickname)| {
                let mut entry = Map::new();
                entry.insert("name".to_owned(), Value::from(nickname.name.as_str()));
                entry.insert("seenAt".to_owned(), js::number(nickname.seen_at));
                (id.clone(), Value::Object(entry))
            })
            .collect();
        let mut file = Map::new();
        file.insert("version".to_owned(), Value::from(NAMES_VERSION));
        file.insert("names".to_owned(), Value::Object(names));
        let text = js::stringify(&Value::Object(file));
        Self::write_counted(&mut self.host, &mut self.later, &self.paths.names, &text);
    }
}
