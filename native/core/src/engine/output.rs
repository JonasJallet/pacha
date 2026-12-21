use crate::js::serialize_number;
use crate::js::serialize_optional_number;
use crate::reader::{Line, RequestKind};
use crate::time::Millis;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use super::model::{NoticeKind, SessionState};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Effect {
    ReadStatus { session_id: String },
    CheckProcess { pid: u64 },
    Forget { session_id: String },
    Bubble(Bubble),
    HideBubble { id: u64 },
    Reply { request_id: String, body: ReplyBody },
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
    pub session_id: Option<String>,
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

impl BubbleKind {
    pub fn name(self) -> &'static str {
        match self {
            BubbleKind::Permission => "permission",
            BubbleKind::Question => "question",
            BubbleKind::Failed => "failed",
            BubbleKind::Done => "done",
            BubbleKind::DoneMany => "doneMany",
            BubbleKind::Forgotten => "forgotten",
            BubbleKind::ForgottenMany => "forgottenMany",
            BubbleKind::Suspended => "suspended",
            BubbleKind::Decided => "decided",
            BubbleKind::Hookup => "hookup",
            BubbleKind::HookupUpdate => "hookupUpdate",
            BubbleKind::HookupDone => "hookupDone",
            BubbleKind::HookupFailed => "hookupFailed",
            BubbleKind::Test => "test",
            BubbleKind::Hello => "hello",
            BubbleKind::Sick => "sick",
            BubbleKind::Quota5h => "quota5h",
            BubbleKind::Quota5hHigh => "quota5hHigh",
            BubbleKind::Quota7d => "quota7d",
            BubbleKind::Quota7dHigh => "quota7dHigh",
            BubbleKind::QuotaBack => "quotaBack",
            BubbleKind::Context => "context",
            BubbleKind::ContextHigh => "contextHigh",
        }
    }
}

impl Serialize for BubbleKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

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
    pub request_id: String,
    pub kind: RequestKind,
    pub tool: String,
    pub name: String,
    pub lines: Vec<Line>,
    pub choices: Option<Vec<String>>,
    pub masked: bool,
    pub truncated: bool,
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
    reason = "the panel row carries these flags as the JavaScript names them"
)]
pub struct SessionLine {
    pub id: String,
    pub pid: Option<u64>,
    pub name: String,
    pub nickname: Option<String>,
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
        session: String,
        state: LoggedState,
        why: &'static str,
    },
    Skipped {
        at: Millis,
        kind: Option<NoticeKind>,
        session: String,
        why: &'static str,
    },
    Muted {
        at: Millis,
        kind: NoticeKind,
        session: Option<String>,
        why: &'static str,
    },
    Bubble {
        at: Millis,
        kind: BubbleKind,
        session: Option<String>,
        stage: u32,
    },
    Seen {
        at: Millis,
        session: String,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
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
