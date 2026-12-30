use crate::basics::serialize_number;
use crate::basics::serialize_optional_number;
use crate::ids::{Nickname, RequestId, SessionId};
use crate::named::named;
use crate::reader::{Label, Line, RequestKind};
use crate::time::Millis;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::ops::Range;

use super::model::{NoticeKind, SessionState};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[expect(
    clippy::large_enum_variant,
    reason = "a bubble is made once, when it is shown, so its size costs nothing"
)]
pub enum Effect {
    ReadStatus {
        session_id: SessionId,
    },
    CheckProcess {
        pid: u64,
    },
    Forget {
        session_id: SessionId,
    },
    Bubble(Bubble),
    HideBubble {
        id: u64,
    },
    Reply {
        request_id: RequestId,
        body: ReplyBody,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "decision", rename_all = "camelCase")]
pub enum ReplyBody {
    Gone,
    Allow,
    Deny,
    Answer { label: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bubble {
    pub id: u64,
    pub kind: BubbleKind,
    pub session_id: Option<SessionId>,
    pub stage: u32,
    pub lines: Vec<String>,
    pub mood: Mood,
    pub sticky: bool,
    pub actions: bool,
    pub hide_at: Option<Millis>,
    pub choices: Option<Vec<Choice>>,
    pub decision: Option<DecisionCard>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleKind {
    Permission,
    Question,
    Failed,
    Done,
    DoneMany,
    Forgotten,
    ForgottenMany,
    Suspended,
    Decided,
    Hookup,
    HookupUpdate,
    HookupDone,
    HookupFailed,
    Test,
    Hello,
    Sick,
    Quota5h,
    Quota5hHigh,
    Quota7d,
    Quota7dHigh,
    QuotaBack,
    Context,
    ContextHigh,
}

named!(BubbleKind {
    Permission => "permission",
    Question => "question",
    Failed => "failed",
    Done => "done",
    DoneMany => "doneMany",
    Forgotten => "forgotten",
    ForgottenMany => "forgottenMany",
    Suspended => "suspended",
    Decided => "decided",
    Hookup => "hookup",
    HookupUpdate => "hookupUpdate",
    HookupDone => "hookupDone",
    HookupFailed => "hookupFailed",
    Test => "test",
    Hello => "hello",
    Sick => "sick",
    Quota5h => "quota5h",
    Quota5hHigh => "quota5hHigh",
    Quota7d => "quota7d",
    Quota7dHigh => "quota7dHigh",
    QuotaBack => "quotaBack",
    Context => "context",
    ContextHigh => "contextHigh",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mood {
    Calm,
    Happy,
    Error,
    Waiting,
    Insisting,
    Shouting,
    Sick,
    Quota,
    Context,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub label: String,
    pub action: ChoiceAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChoiceAction {
    Hookup,
    HookupLater,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionCard {
    pub request_id: RequestId,
    pub kind: RequestKind,
    pub tool: String,
    pub name: String,
    pub folder: Option<String>,
    pub lines: Vec<Line>,
    pub choices: Option<Vec<Label>>,
    pub masked: bool,
    pub truncated: bool,
    #[serde(skip)]
    pub text_at: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub sessions: Vec<SessionLine>,
    pub badge: Option<Badge>,
    pub pose: Pose,
    pub mood: Mood,
    pub quota: QuotaView,
    pub quiet: bool,
    pub discreet: bool,
    pub sick: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a field of the serialized panel row"
)]
pub struct SessionLine {
    pub id: SessionId,
    pub pid: Option<u64>,
    pub name: String,
    pub nickname: Option<Nickname>,
    pub folder: String,
    pub state: SessionState,
    pub label: String,
    pub since: Millis,
    pub since_text: String,
    pub seen: bool,
    pub tracked: bool,
    pub suspended: bool,
    pub uncertain: bool,
    pub detail: String,
    pub background: u32,
    #[serde(serialize_with = "serialize_optional_number")]
    pub context_pct: Option<f64>,
    pub rank: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    pub count: usize,
    pub tone: BadgeTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BadgeTone {
    Urgent,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Pose {
    Peek,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaView {
    pub five_hour: Option<QuotaLine>,
    pub seven_day: Option<QuotaLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaLine {
    #[serde(serialize_with = "serialize_number")]
    pub pct: f64,
    pub resets_at: Option<Millis>,
    pub stale: bool,
    pub at: Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub events: u64,
    pub registry: u64,
    pub bubbles_shown: u64,
    pub bubbles_muted: u64,
    pub sessions: usize,
    pub notices: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    State {
        at: Millis,
        session: SessionId,
        state: LoggedState,
        why: &'static str,
    },
    Skipped {
        at: Millis,
        kind: Option<NoticeKind>,
        session: SessionId,
        why: &'static str,
    },
    Muted {
        at: Millis,
        kind: NoticeKind,
        session: Option<SessionId>,
        why: &'static str,
    },
    Bubble {
        at: Millis,
        kind: BubbleKind,
        session: Option<SessionId>,
        stage: u32,
    },
    Seen {
        at: Millis,
        session: SessionId,
    },
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self {
            Entry::State {
                at,
                session,
                state,
                why,
            } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("what", "state")?;
                map.serialize_entry("session", session)?;
                map.serialize_entry("state", state)?;
                map.serialize_entry("why", why)?;
            }
            Entry::Skipped {
                at,
                kind,
                session,
                why,
            } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("what", "skipped")?;
                if let Some(kind) = kind {
                    map.serialize_entry("kind", kind)?;
                }
                map.serialize_entry("session", session)?;
                map.serialize_entry("why", why)?;
            }
            Entry::Muted {
                at,
                kind,
                session,
                why,
            } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("what", "muted")?;
                map.serialize_entry("kind", kind)?;
                map.serialize_entry("session", session)?;
                map.serialize_entry("why", why)?;
            }
            Entry::Bubble {
                at,
                kind,
                session,
                stage,
            } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("what", "bubble")?;
                map.serialize_entry("kind", kind)?;
                map.serialize_entry("session", session)?;
                map.serialize_entry("stage", stage)?;
            }
            Entry::Seen { at, session } => {
                map.serialize_entry("at", at)?;
                map.serialize_entry("what", "seen")?;
                map.serialize_entry("session", session)?;
            }
        }
        map.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoggedState {
    Busy,
    Permission,
    Question,
    Done,
    Idle,
    Failed,
    Gone,
    Suspended,
    Uncertain,
}

impl From<SessionState> for LoggedState {
    fn from(state: SessionState) -> Self {
        match state {
            SessionState::Busy => LoggedState::Busy,
            SessionState::Permission => LoggedState::Permission,
            SessionState::Question => LoggedState::Question,
            SessionState::Done => LoggedState::Done,
            SessionState::Idle => LoggedState::Idle,
            SessionState::Failed => LoggedState::Failed,
        }
    }
}

named!(LoggedState {
    Busy => "busy",
    Permission => "permission",
    Question => "question",
    Done => "done",
    Idle => "idle",
    Failed => "failed",
    Gone => "gone",
    Suspended => "suspended",
    Uncertain => "uncertain",
});
