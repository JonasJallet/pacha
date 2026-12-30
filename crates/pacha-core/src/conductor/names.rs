use super::Conductor;
use crate::basics;
use crate::host::Host;
use crate::ids::{Nickname, SessionId};
use crate::time::Millis;
use serde_json::{Map, Value};

const NAMES_VERSION: u32 = 1;
const NAMES_KEPT_MS: f64 = 2_592_000_000.0;
pub(super) const NAMES_TOUCH_MS: Millis = Millis(3_600_000);

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Named {
    pub(super) name: Nickname,
    pub(super) seen_at: f64,
}

#[expect(
    clippy::float_cmp,
    reason = "the version is a JSON number compared by exact equality"
)]
fn saved_names(saved: &Value) -> Option<&Map<String, Value>> {
    if saved.get("version")?.as_f64()? != f64::from(NAMES_VERSION) {
        return None;
    }
    saved.get("names")?.as_object()
}

pub(super) fn kept_names(saved: &Value, now: Millis) -> Vec<(SessionId, Named)> {
    let Some(names) = saved_names(saved) else {
        return Vec::new();
    };
    let now = basics::exact_f64(now.0);
    let mut kept: Vec<(SessionId, Named)> = Vec::new();
    for (id, entry) in names {
        let name = entry
            .as_object()
            .and_then(|entry| entry.get("name"))
            .and_then(Value::as_str)
            .and_then(Nickname::read);
        let seen_at = entry
            .get("seenAt")
            .and_then(Value::as_f64)
            .filter(|seen_at| seen_at.is_finite() && now - seen_at <= NAMES_KEPT_MS);
        let id = SessionId::from(id.as_str());
        if let (true, Some(name), Some(seen_at)) = (id.names_a_file(), name, seen_at) {
            kept.push((id, Named { name, seen_at }));
        }
    }
    kept
}

pub(super) fn names_pruned(saved: &Value, kept: usize) -> bool {
    saved_names(saved).is_some_and(|names| names.len() != kept)
}

impl<H: Host> Conductor<H> {
    #[expect(clippy::float_cmp, reason = "seenAt is compared by exact inequality")]
    pub(super) fn touch_names(&mut self, ids: &[SessionId], changed: bool, now: Millis) {
        self.names_touched_at = now;
        let seen = basics::exact_f64(now.0);
        let mut dirty = changed;
        for id in ids {
            if let Some((_, named)) = self.names.iter_mut().find(|(other, _)| other == id)
                && named.seen_at != seen
            {
                named.seen_at = seen;
                dirty = true;
            }
        }
        if dirty {
            self.write_names();
        }
    }

    pub(super) fn rename(&mut self, session_id: &SessionId, name: &str, now: Millis) {
        let nickname = Nickname::read(name);
        if nickname.is_none() && !basics::trim(name).is_empty() {
            return;
        }
        if !session_id.names_a_file() {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        if !engine
            .view(now)
            .sessions
            .iter()
            .any(|line| line.id == *session_id)
        {
            return;
        }
        if let Some(name) = &nickname {
            let named = Named {
                name: name.clone(),
                seen_at: basics::exact_f64(now.0),
            };
            match self.names.iter_mut().find(|(id, _)| id == session_id) {
                Some((_, entry)) => *entry = named,
                None => self.names.push((session_id.clone(), named)),
            }
        } else {
            self.names.retain(|(id, _)| id != session_id);
        }
        engine.set_nickname(session_id, nickname);
        self.write_names();
    }

    fn write_names(&mut self) {
        let names: Map<String, Value> = self
            .names
            .iter()
            .map(|(id, named)| {
                let mut entry = Map::new();
                entry.insert("name".to_owned(), Value::from(named.name.as_str()));
                entry.insert("seenAt".to_owned(), basics::number(named.seen_at));
                (id.to_string(), Value::Object(entry))
            })
            .collect();
        let mut file = Map::new();
        file.insert("version".to_owned(), Value::from(NAMES_VERSION));
        file.insert("names".to_owned(), Value::Object(names));
        let text = basics::stringify(&Value::Object(file));
        Self::write_counted(&mut self.host, &mut self.later, &self.paths.names, &text);
    }
}
