use super::{
    Engine, Notice, NoticeData, QuotaReading, QuotaReadings, Session, SessionState, announced,
    attention_key, find, find_mut, is_attention_key,
};
use crate::time::Millis;
use serde::Serialize;
use serde_json::Value;

const VERSION: u32 = 1;
const PID_MAX: f64 = 9_007_199_254_740_992.0;
const COUNTER_MAX: f64 = 4_294_967_295.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub version: u32,
    pub sessions: Vec<Session>,
    pub notices: Vec<Notice>,
    pub quota: QuotaReadings,
    pub quota_back_at: Option<Millis>,
    pub quota_back_wanted: bool,
    pub quota_back_done_for: Option<Millis>,
    pub last_forgotten_at: Option<Millis>,
    pub attention_peak: u32,
}

impl Engine {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            version: VERSION,
            sessions: self.sessions.clone(),
            notices: self
                .notices
                .iter()
                .filter(|notice| is_attention_key(&notice.key))
                .cloned()
                .collect(),
            quota: self.quota,
            quota_back_at: self.quota_back_at,
            quota_back_wanted: self.quota_back_wanted,
            quota_back_done_for: self.quota_back_done_for,
            last_forgotten_at: self.last_forgotten_at,
            attention_peak: self.attention_peak,
        }
    }

    pub fn restore(&mut self, saved: &Value, at: Millis) {
        if !readable(saved.get("version")) {
            return;
        }
        let Some(sessions) = saved.get("sessions").and_then(Value::as_array) else {
            return;
        };
        for raw in sessions {
            self.restore_session(raw, at);
        }
        let notices = saved.get("notices").and_then(Value::as_array);
        for raw in notices.into_iter().flatten() {
            self.restore_notice(raw, at);
        }
        let quota = saved.get("quota");
        if let Some(reading) = reading(quota.and_then(|quota| quota.get("fiveHour")), at) {
            self.quota.five_hour = Some(reading);
        }
        if let Some(reading) = reading(quota.and_then(|quota| quota.get("sevenDay")), at) {
            self.quota.seven_day = Some(reading);
        }
        self.quota_back_at = time(saved.get("quotaBackAt"));
        self.quota_back_wanted = flag(saved.get("quotaBackWanted"));
        self.quota_back_done_for = time(saved.get("quotaBackDoneFor"));
        self.last_forgotten_at = time(saved.get("lastForgottenAt"));
        self.attention_peak = counter(saved.get("attentionPeak"));
        self.now = at;
    }

    fn restore_session(&mut self, raw: &Value, at: Millis) {
        let Some(id) = raw.get("id").and_then(Value::as_str) else {
            return;
        };
        let Some(state) = raw
            .get("state")
            .and_then(Value::as_str)
            .and_then(state_named)
        else {
            return;
        };
        self.create(id, time(raw.get("since")).unwrap_or(at));
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.pid = pid(raw.get("pid"));
        session.proc_start = text(raw.get("procStart"));
        session.cwd = text(raw.get("cwd"));
        session.derived_name = text(raw.get("derivedName"));
        session.given_name = text(raw.get("givenName"));
        session.title = text(raw.get("title"));
        session.tracked = flag(raw.get("tracked"));
        session.state = state;
        session.seen = flag(raw.get("seen"));
        session.uncertain = flag(raw.get("uncertain"));
        session.wait_confirmed = flag(raw.get("waitConfirmed"));
        session.detail = text(raw.get("detail")).unwrap_or_default();
        session.background = counter(raw.get("background"));
        session.suspended = flag(raw.get("suspended"));
        session.forgotten_announced = flag(raw.get("forgottenAnnounced"));
        session.context_pct = number(raw.get("contextPct"));
        session.context_step = number(raw.get("contextStep")).unwrap_or(0.0);
        session.cost = number(raw.get("cost"));
        session.shown = counter(raw.get("shown"));
        session.last_event_at = time(raw.get("lastEventAt"));
    }

    fn restore_notice(&mut self, raw: &Value, at: Millis) {
        let Some(session) = raw
            .get("sessionId")
            .and_then(Value::as_str)
            .and_then(|id| find(&self.sessions, id))
        else {
            return;
        };
        if raw
            .get("kind")
            .and_then(Value::as_str)
            .and_then(state_named)
            != Some(session.state)
        {
            return;
        }
        let Some(kind) = announced(session.state) else {
            return;
        };
        let Some(due_at) = time(raw.get("dueAt")) else {
            return;
        };
        let id = session.id.clone();
        let data = NoticeData {
            session_id: Some(id.clone()),
            stage: counter(raw.get("stage")),
            ..NoticeData::default()
        };
        let created_at = time(raw.get("createdAt")).unwrap_or(at);
        self.add_notice(attention_key(&id), kind, due_at, created_at, data);
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
}

#[expect(
    clippy::float_cmp,
    reason = "the version is compared as strictly as the JavaScript does"
)]
fn readable(version: Option<&Value>) -> bool {
    number(version).is_some_and(|version| version == f64::from(VERSION))
}

fn time(value: Option<&Value>) -> Option<Millis> {
    number(value).map(Millis::from_f64)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the floor is within the bounds of u32 when it is converted"
)]
fn counter(value: Option<&Value>) -> u32 {
    let Some(number) = number(value) else {
        return 0;
    };
    let floor = number.floor();
    if floor <= 0.0 {
        0
    } else if floor >= COUNTER_MAX {
        u32::MAX
    } else {
        floor as u32
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the pid is a whole number between 0 and 2^53 when it is converted"
)]
fn pid(value: Option<&Value>) -> Option<u64> {
    number(value)
        .filter(|pid| pid.fract() == 0.0 && (0.0..=PID_MAX).contains(pid))
        .map(|pid| pid as u64)
}

fn text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn flag(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

fn reading(raw: Option<&Value>, at: Millis) -> Option<QuotaReading> {
    let raw = raw?;
    Some(QuotaReading {
        pct: number(raw.get("pct"))?,
        resets_at: time(raw.get("resetsAt")),
        at: time(raw.get("at")).unwrap_or(at),
        step: number(raw.get("step")).unwrap_or(0.0),
    })
}

fn state_named(name: &str) -> Option<SessionState> {
    match name {
        "busy" => Some(SessionState::Busy),
        "permission" => Some(SessionState::Permission),
        "question" => Some(SessionState::Question),
        "done" => Some(SessionState::Done),
        "idle" => Some(SessionState::Idle),
        "failed" => Some(SessionState::Failed),
        _ => None,
    }
}
