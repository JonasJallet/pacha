use crate::place::Counts;
use crate::steps::Step;
use pacha_core::engine::{Action, BubbleClose, Entry, LoggedState};
use pacha_core::settings::{Phrases, Settings};
use pacha_core::text::one_line;
use pacha_core::time::Millis;
use serde_json::Value;

pub(super) struct Scene<'a> {
    pub(super) at: Millis,
    pub(super) stepped: bool,
    pub(super) phrases: &'a Phrases,
    pub(super) settings: &'a Settings,
    pub(super) entries: &'a [Entry],
    pub(super) keys: &'a [String],
}

#[derive(Default)]
pub(super) struct Tally {
    pub(super) counts: Counts,
    pub(super) fixed_close: bool,
    card: bool,
    pub(super) replaying: bool,
    asked_again: Option<String>,
}

impl Tally {
    pub(super) fn add(&mut self, name: &str) {
        self.counts.add(name);
    }

    pub(super) fn before(&mut self, step: &Step, before: &Value) {
        let shown = before.get("bubbleShown") == Some(&Value::Bool(true));
        match step {
            Step::Act(Action::BubbleHover { on: true }) if shown => {
                self.add("hovered bubbles");
                if !self.fixed_close {
                    self.add("hovered under auto");
                }
            }
            Step::Act(Action::BubbleClosed) if shown => self.add("closed bubbles"),
            Step::Act(Action::Decide { request_id, .. }) => {
                if held(before, request_id).is_some_and(|kind| kind == "question" || kind == "plan")
                {
                    self.add("decide on a question or plan");
                }
            }
            Step::Act(Action::Answer { request_id, .. }) => {
                if held(before, request_id).is_some_and(|kind| kind != "question") {
                    self.add("answer on a non-question");
                }
            }
            Step::Hook(event) if event.event == "PermissionRequest" => {
                self.asked_again = session(before, &event.session_id)
                    .filter(|session| state(session) == Some("permission"))
                    .map(|_| event.session_id.clone());
            }
            Step::Hook(event) if event.event == "RequestEnd" => {
                let holding = session(before, &event.session_id)
                    .and_then(|session| session.pointer("/request/id"))
                    .and_then(Value::as_str);
                match (holding, event.request_id.as_deref()) {
                    (Some(_), None) => self.add("request end without an id"),
                    (Some(held), Some(ended)) if held != ended => {
                        self.add("request end with a wrong id");
                    }
                    (Some(_), Some(_)) => self.add("request end on target"),
                    _ => {}
                }
            }
            Step::Record(record) if record.proc_start.is_none() => {
                let started = session(before, &record.session_id)
                    .and_then(|session| session.get("procStart"))
                    .is_some_and(Value::is_string);
                if started {
                    self.add("records dropping the start time");
                }
            }
            Step::Title(id, title) => {
                let clean = one_line(title);
                let Some(known) = session(before, id) else {
                    return;
                };
                if clean.is_empty() {
                    self.add("blank titles");
                } else if known.get("aiTitle").and_then(Value::as_str) == Some(clean.as_str()) {
                    self.add("repeated titles");
                }
            }
            Step::Environment(change) => {
                let discreet = before.pointer("/view/discreet").and_then(Value::as_bool);
                if self.card
                    && change
                        .discreet
                        .is_some_and(|wanted| Some(wanted) != discreet)
                {
                    self.add("discreet during a card");
                }
                if let Some(close) = change.close {
                    self.fixed_close = close != BubbleClose::Auto;
                }
            }
            Step::Configure(..) => self.add("configures"),
            Step::BeginReplay => self.replaying = true,
            Step::EndReplay => self.replaying = false,
            _ => {}
        }
    }

    pub(super) fn observe(&mut self, before: &Value, after: &Value, scene: &Scene) {
        let mut card = None;
        let effects = after.get("effects").and_then(Value::as_array);
        for effect in effects.into_iter().flatten() {
            let kind = effect.get("type").and_then(Value::as_str).unwrap_or("");
            self.add(&format!("effect {kind}"));
            match kind {
                "bubble" => {
                    self.bubble(effect, before, scene);
                    card = Some(effect.get("decision").is_some_and(|card| !card.is_null()));
                }
                "hideBubble" => self.add("bubble removals"),
                "reply" => {
                    let body = effect.pointer("/body/decision").and_then(Value::as_str);
                    self.add(&format!("reply {}", body.unwrap_or("")));
                }
                _ => {}
            }
        }
        if after.get("bubbleShown") != Some(&Value::Bool(true)) {
            self.card = false;
        } else if let Some(card) = card {
            self.card = card;
        }
        let mood = after.pointer("/view/mood").and_then(Value::as_str);
        self.add(&format!("view mood {}", mood.unwrap_or("")));
        for line in ["fiveHour", "sevenDay"] {
            if after.pointer(&format!("/view/quota/{line}/stale")) == Some(&Value::Bool(true)) {
                self.add("stale quota lines");
            }
            if unknown_time(before, after, line) {
                self.add("quota time unknown");
            }
        }
        if scene.stepped && filled_reset(before, after) {
            self.add("quota resets filled later");
        }
        let back = "/snapshot/quotaBackDoneFor";
        let returned = before.pointer(back) != after.pointer(back);
        if returned && week_spent(after, scene.at) {
            self.add("silenced quota returns");
        }
        if returned && self.replaying {
            self.add("quota returns during a replay");
        }
        if busy_with_agents(after) {
            self.add("busy panels with agents");
        }
        if let Some(id) = self.asked_again.take()
            && scene.entries.iter().any(|entry| asked_anew(entry, &id))
        {
            self.add("permission asked again");
        }
        for entry in scene.entries {
            self.entry(entry);
        }
    }

    fn bubble(&mut self, effect: &Value, before: &Value, scene: &Scene) {
        let kind = effect.get("kind").and_then(Value::as_str).unwrap_or("");
        self.add(&format!("bubble {kind}"));
        if kind == "doneMany" && done_notices(before) >= 4 {
            self.add("doneMany over three names");
        }
        let mood = effect.get("mood").and_then(Value::as_str).unwrap_or("");
        self.add(&format!("bubble mood {mood}"));
        if effect.get("hideAt").is_some_and(Value::is_null) {
            self.add("never bubbles");
        }
        if effect.get("stage").and_then(Value::as_u64).unwrap_or(0) >= 1 {
            self.add("reminder bubbles");
        }
        let first = effect.pointer("/lines/0").and_then(Value::as_str);
        if first.is_some_and(|line| scene.keys.iter().any(|key| key == line)) {
            self.add("phrase fallbacks");
        }
        if let Some(card) = effect.pointer("/decision/kind").and_then(Value::as_str) {
            self.add(&format!("decision cards {card}"));
        }
        let buttons: &[&str] = match kind {
            "hookup" => &["hookup", "later"],
            "hookupUpdate" => &["update", "later"],
            _ => &[],
        };
        if buttons
            .iter()
            .any(|button| scene.phrases.button(button) == Some(""))
        {
            self.add("empty buttons");
        }
        let last = before
            .pointer("/snapshot/lastForgottenAt")
            .and_then(Value::as_i64);
        let gap = scene.settings.forgotten_gap_ms;
        if (kind == "forgotten" || kind == "forgottenMany")
            && gap > Millis(0)
            && last.is_some_and(|last| Millis(last) + gap == scene.at)
        {
            self.add("forgotten held by the gap");
        }
    }

    fn entry(&mut self, entry: &Entry) {
        let what = match entry {
            Entry::State { .. } => "state",
            Entry::Skipped { kind, .. } => {
                if kind.is_some() {
                    self.add("journal skipped with a kind");
                }
                "skipped"
            }
            Entry::Muted { .. } => "muted",
            Entry::Bubble { .. } => "bubble",
            Entry::Seen { .. } => "seen",
        };
        self.add(&format!("journal {what}"));
    }
}

fn asked_anew(entry: &Entry, id: &str) -> bool {
    matches!(
        entry,
        Entry::State {
            session,
            state: LoggedState::Permission,
            why: "permission request",
            ..
        } if session == id
    )
}

fn state(session: &Value) -> Option<&str> {
    session.get("state").and_then(Value::as_str)
}

fn sessions(observation: &Value) -> impl Iterator<Item = &Value> {
    observation
        .pointer("/snapshot/sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn session<'a>(observation: &'a Value, id: &str) -> Option<&'a Value> {
    sessions(observation).find(|session| session.get("id").and_then(Value::as_str) == Some(id))
}

fn held<'a>(observation: &'a Value, request_id: &str) -> Option<&'a str> {
    sessions(observation)
        .filter_map(|session| session.get("request"))
        .find(|request| request.get("id").and_then(Value::as_str) == Some(request_id))
        .and_then(|request| request.get("kind"))
        .and_then(Value::as_str)
}

fn done_notices(observation: &Value) -> usize {
    observation
        .pointer("/snapshot/notices")
        .and_then(Value::as_array)
        .map_or(0, |notices| {
            notices
                .iter()
                .filter(|notice| notice.get("kind").and_then(Value::as_str) == Some("done"))
                .count()
        })
}

fn unknown_time(before: &Value, after: &Value, line: &str) -> bool {
    let path = format!("/snapshot/quota/{line}");
    let (Some(old), Some(new)) = (before.pointer(&path), after.pointer(&path)) else {
        return false;
    };
    let step = |reading: &Value| reading.get("step").and_then(Value::as_f64);
    let raised = match (step(old), step(new)) {
        (Some(old), Some(new)) => new > old,
        _ => false,
    };
    raised
        && old.get("resetsAt").is_some_and(Value::is_null)
        && new.get("resetsAt").is_some_and(Value::is_null)
}

fn filled_reset(before: &Value, after: &Value) -> bool {
    let path = "/snapshot/quota/fiveHour/resetsAt";
    before.pointer(path).is_some_and(Value::is_null)
        && after.pointer(path).is_some_and(Value::is_number)
}

fn busy_with_agents(observation: &Value) -> bool {
    observation
        .pointer("/view/sessions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|line| {
            line.get("state").and_then(Value::as_str) == Some("busy")
                && line
                    .get("background")
                    .and_then(Value::as_u64)
                    .is_some_and(|agents| agents > 0)
        })
}

fn week_spent(observation: &Value, at: Millis) -> bool {
    let week = observation.pointer("/snapshot/quota/sevenDay");
    let pct = week
        .and_then(|week| week.get("pct"))
        .and_then(Value::as_f64);
    let resets_at = week
        .and_then(|week| week.get("resetsAt"))
        .and_then(Value::as_i64);
    pct.is_some_and(|pct| pct >= 100.0) && resets_at.is_some_and(|resets_at| resets_at > at.0)
}
