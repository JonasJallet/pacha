use crate::basics::{serialize_number, serialize_optional_number};
use crate::ids::{RequestId, SessionId};
use crate::named::named;
use crate::reader::{Line, Question, RequestKind};
use crate::settings::Settings;
use crate::time::Millis;
use serde::{Serialize, Serializer};
use std::ops::Range;

use super::output::BubbleKind;
use super::waits;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Seen {
        session_id: SessionId,
    },
    SeenAll,
    Decide {
        request_id: RequestId,
        value: Verdict,
    },
    Answer {
        request_id: RequestId,
        label: String,
    },
    BubbleClosed {
        id: u64,
    },
    Pet,
    BubbleHover {
        on: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny,
}

named!(Verdict {
    Allow => "allow",
    Deny => "deny",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Test,
    Hello,
    Sick,
    Hookup,
    HookupUpdate,
    HookupLater,
    HookupDone,
    HookupFailed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnvironmentChange {
    pub quiet: Option<bool>,
    pub discreet: Option<bool>,
    pub sick: Option<bool>,
    pub close: Option<BubbleClose>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleClose {
    Auto,
    Never,
    After(Millis),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Busy,
    Permission,
    Question,
    Done,
    Idle,
    Failed,
}

named!(SessionState {
    Busy => "busy",
    Permission => "permission",
    Question => "question",
    Done => "done",
    Idle => "idle",
    Failed => "failed",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Permission,
    Question,
    Failed,
    Done,
    Suspended,
    Forgotten,
    Hookup,
    Say,
    Test,
    Hello,
    Quota,
    QuotaHigh,
    Context,
    ContextHigh,
    QuotaBack,
}

named!(NoticeKind {
    Permission => "permission",
    Question => "question",
    Failed => "failed",
    Done => "done",
    Suspended => "suspended",
    Forgotten => "forgotten",
    Hookup => "hookup",
    Say => "say",
    Test => "test",
    Hello => "hello",
    Quota => "quota",
    QuotaHigh => "quotaHigh",
    Context => "context",
    ContextHigh => "contextHigh",
    QuotaBack => "quotaBack",
});

impl NoticeKind {
    pub fn priority(self) -> u8 {
        match self {
            NoticeKind::Permission => 100,
            NoticeKind::Test => 95,
            NoticeKind::Question => 90,
            NoticeKind::Failed => 80,
            NoticeKind::QuotaHigh => 70,
            NoticeKind::ContextHigh => 65,
            NoticeKind::Quota => 50,
            NoticeKind::Context => 45,
            NoticeKind::Done => 40,
            NoticeKind::QuotaBack => 35,
            NoticeKind::Suspended => 30,
            NoticeKind::Forgotten => 25,
            NoticeKind::Say => 15,
            NoticeKind::Hookup => 12,
            NoticeKind::Hello => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag tells one thing of the session"
)]
pub struct Session {
    pub id: SessionId,
    pub pid: Option<u64>,
    pub proc_start: Option<String>,
    pub cwd: Option<String>,
    pub derived_name: Option<String>,
    pub given_name: Option<String>,
    pub title: Option<String>,
    pub ai_title: Option<String>,
    pub tracked: bool,
    pub state: SessionState,
    pub since: Millis,
    pub seen: bool,
    pub uncertain: bool,
    pub wait_confirmed: bool,
    pub detail: String,
    pub background: u32,
    pub suspended: bool,
    pub forgotten_announced: bool,
    #[serde(serialize_with = "serialize_optional_number")]
    pub context_pct: Option<f64>,
    #[serde(serialize_with = "serialize_number")]
    pub context_step: f64,
    #[serde(serialize_with = "serialize_optional_number")]
    pub cost: Option<f64>,
    pub shown: u32,
    pub last_event_at: Option<Millis>,
    pub request: Option<HeldRequest>,
    #[serde(skip)]
    pub another_waits: bool,
    #[serde(skip)]
    pub of_agents: Vec<HeldRequest>,
}

impl Session {
    pub(super) fn forgets_at(&self, settings: &Settings) -> Option<Millis> {
        (self.state == SessionState::Idle && !self.forgotten_announced)
            .then(|| self.since + settings.forgotten_ms)
    }

    pub(super) fn face(&self) -> Face {
        let own = Face {
            state: self.state,
            since: self.since,
            seen: self.seen,
            uncertain: self.uncertain,
            shown: self.shown,
        };
        match self.of_agents.first() {
            Some(request) if !own.calls() || own.state == SessionState::Failed => Face {
                state: SessionState::Permission,
                since: request.since,
                seen: false,
                uncertain: false,
                shown: 0,
            },
            _ => own,
        }
    }

    pub(super) fn held(&self) -> impl Iterator<Item = &HeldRequest> {
        self.request.iter().chain(&self.of_agents)
    }

    pub(super) fn asked_itself(&self, request_id: &RequestId) -> bool {
        let own = self.request.as_ref();
        own.is_some_and(|request| request.id == *request_id)
    }

    pub(super) fn held_under(&self, key: &str) -> Option<&HeldRequest> {
        if is_attention_key(key) {
            return self.request.as_ref();
        }
        self.of_agents
            .iter()
            .find(|request| agent_key(&request.id) == key)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Face {
    pub(super) state: SessionState,
    pub(super) since: Millis,
    pub(super) seen: bool,
    pub(super) uncertain: bool,
    pub(super) shown: u32,
}

impl Face {
    pub(super) fn calls(self) -> bool {
        waits(self.state) && !self.seen && !self.uncertain
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldRequest {
    pub id: RequestId,
    pub kind: RequestKind,
    pub tool: String,
    #[serde(skip)]
    pub cwd: Option<String>,
    #[serde(skip)]
    pub relative_path: bool,
    pub lines: Vec<Line>,
    pub questions: Vec<Question>,
    pub truncated: bool,
    #[serde(skip)]
    pub text_at: Option<Range<usize>>,
    pub since: Millis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub key: String,
    pub kind: NoticeKind,
    pub due_at: Millis,
    pub created_at: Millis,
    pub muted: bool,
    pub priority: u8,
    pub sequence: u64,
    pub session_id: Option<SessionId>,
    pub stage: u32,
    pub phrase: Option<BubbleKind>,
    #[serde(serialize_with = "serialize_vars")]
    pub vars: Vec<(String, String)>,
}

const ATTENTION: &str = "attn:";
const DECIDED: &str = "decided:";
const AGENT: &str = "agent:";

pub(super) fn attention_key(id: &SessionId) -> String {
    format!("{ATTENTION}{id}")
}

pub(super) fn is_attention_key(key: &str) -> bool {
    key.starts_with(ATTENTION)
}

pub(super) fn decided_key(id: &SessionId) -> String {
    format!("{DECIDED}{id}")
}

pub(super) fn is_decided_key(key: &str) -> bool {
    key.starts_with(DECIDED)
}

pub(super) fn agent_key(request_id: &RequestId) -> String {
    format!("{AGENT}{request_id}")
}

pub(super) fn is_agent_key(key: &str) -> bool {
    key.starts_with(AGENT)
}

pub(super) fn suspended_key(id: &SessionId) -> String {
    format!("suspended:{id}")
}

pub(super) fn context_key(id: &SessionId) -> String {
    format!("context:{id}")
}

fn serialize_vars<S: Serializer>(
    vars: &[(String, String)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(vars.iter().map(|(name, value)| (name, value)))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaReadings {
    pub five_hour: Option<QuotaReading>,
    pub seven_day: Option<QuotaReading>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaReading {
    #[serde(serialize_with = "serialize_number")]
    pub pct: f64,
    pub resets_at: Option<Millis>,
    pub at: Millis,
    #[serde(serialize_with = "serialize_number")]
    pub step: f64,
}
