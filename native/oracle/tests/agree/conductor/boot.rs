use super::world::DAY;
use pacha_core::host::Host;
use pacha_core::js;
use pacha_core::memory::Memory;
use pacha_core::time::Millis;
use pacha_oracle::desk::paths;
use serde_json::Value;

const COMMAND_AGE: i64 = 15_000;
const NAMES_KEPT: i64 = 30 * DAY;
const NICKNAME_MAX: usize = 32;

#[derive(Debug, Clone)]
pub(super) enum Pending {
    Hook,
    Played(String),
    Stale,
    Other,
}

#[derive(Debug, Default)]
pub(super) struct Names {
    pub(super) pruned: bool,
    pub(super) newer: bool,
    pub(super) fractional: bool,
}

#[derive(Debug, Default)]
pub(super) struct Boot {
    pub(super) first: bool,
    pub(super) pending: Vec<(String, Pending)>,
    pub(super) restored: Vec<String>,
    pub(super) names: Names,
    pub(super) asked: bool,
}

fn session_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn nickname(entry: &Value) -> bool {
    let Some(name) = entry.get("name").and_then(Value::as_str) else {
        return false;
    };
    let clean = js::trim(name);
    !clean.is_empty()
        && clean.chars().count() <= NICKNAME_MAX
        && !clean.chars().any(|c| c < '\u{20}' || c == '\u{7f}')
}

fn classify(text: &str, age: i64) -> Pending {
    let Some(data) = js::parse(text).filter(Value::is_object) else {
        return Pending::Other;
    };
    if let Some(command) = data.get("pacha").and_then(Value::as_str) {
        return if age <= COMMAND_AGE {
            Pending::Played(command.to_owned())
        } else {
            Pending::Stale
        };
    }
    match data.get("session_id").and_then(Value::as_str) {
        Some(id) if !id.is_empty() => Pending::Hook,
        _ => Pending::Other,
    }
}

impl Boot {
    #[expect(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "the conductor reads the names that end in .json, case included"
    )]
    pub(super) fn of(world: &Memory, now: Millis) -> Boot {
        let p = paths();
        let mut copy = world.clone();
        copy.heal();
        let pending = copy
            .list(&p.events)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| entry.name.ends_with(".json"))
            .map(|entry| {
                let path = format!("{}/{}", p.events, entry.name);
                let text = world.text(&path).unwrap_or_default();
                let kind = classify(text, (now - entry.mtime).0);
                (path, kind)
            })
            .collect();
        let restored = world
            .json(&p.snapshot)
            .and_then(|saved| saved.get("sessions").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|line| line.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect();
        let asked = world
            .json(&p.prefs)
            .is_some_and(|prefs| prefs.get("hookupAsked") == Some(&Value::Bool(true)));
        Boot {
            first: !world.has(&p.runtime),
            pending,
            restored,
            names: world
                .json(&p.names)
                .map_or_else(Names::default, |saved| Names::of(&saved, now)),
            asked,
        }
    }
}

impl Names {
    fn of(saved: &Value, now: Millis) -> Names {
        let mut names = Names::default();
        names.read(saved, now);
        names
    }

    fn read(&mut self, saved: &Value, now: Millis) {
        let version = saved.get("version").and_then(Value::as_f64);
        self.newer = version.is_some_and(|version| version > 1.0);
        let Some(names) = saved.get("names").and_then(Value::as_object) else {
            return;
        };
        if version != Some(1.0) {
            return;
        }
        let now = now.to_f64();
        let mut kept = 0;
        for (id, entry) in names {
            let seen = entry.get("seenAt").and_then(Value::as_f64);
            let fresh = seen
                .is_some_and(|seen| seen.is_finite() && now - seen <= Millis(NAMES_KEPT).to_f64());
            if session_id(id) && nickname(entry) && fresh {
                kept += 1;
                self.fractional |= seen.is_some_and(|seen| seen.fract() != 0.0);
            }
        }
        self.pruned = kept != names.len();
    }
}
