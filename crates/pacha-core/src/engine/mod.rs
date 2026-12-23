mod agents;
mod bubbles;
mod decisions;
mod model;
mod output;
mod quota;
mod sessions;
mod snapshot;
mod states;
mod view;

pub use decisions::folder_has_only_the_cut_mark;
pub use model::{
    Action, BubbleClose, Command, EnvironmentChange, HeldRequest, Notice, NoticeKind, QuotaReading,
    QuotaReadings, Session, SessionState, Verdict,
};
pub use output::{
    Badge, BadgeTone, Bubble, BubbleKind, Choice, ChoiceAction, DecisionCard, Effect, Entry,
    LoggedState, Mood, Pose, QuotaLine, QuotaView, ReplyBody, SessionLine, Stats, View,
};
pub use snapshot::Snapshot;

use crate::ids::{Nickname, SessionId};
use crate::settings::{Phrases, Settings};
use crate::text::Format;
use crate::time::Millis;
use bubbles::attention;
use model::{
    agent_key, attention_key, context_key, decided_key, is_agent_key, is_attention_key,
    is_decided_key, suspended_key,
};
use std::collections::BTreeMap;

const JOURNAL_MAX: usize = 200;

struct Env {
    quiet: bool,
    discreet: bool,
    sick: bool,
    close: BubbleClose,
}

#[derive(Default)]
struct Counters {
    events: u64,
    registry: u64,
    bubbles_shown: u64,
    bubbles_muted: u64,
}

struct Shown {
    id: u64,
    key: String,
    session_id: Option<SessionId>,
    priority: u8,
    hide_at: Option<Millis>,
    closes_at: Option<Millis>,
    duration: Option<Millis>,
    hovered: bool,
    decision: bool,
    until: Option<Millis>,
}

#[derive(Default)]
struct NoticeData {
    session_id: Option<SessionId>,
    stage: u32,
    phrase: Option<BubbleKind>,
    vars: Vec<(String, String)>,
}

pub struct Engine {
    settings: Settings,
    phrases: Phrases,
    format: Format,
    sessions: Vec<Session>,
    notices: Vec<Notice>,
    effects: Vec<Effect>,
    journal: Vec<Entry>,
    counters: Counters,
    env: Env,
    nicknames: BTreeMap<SessionId, Nickname>,
    quota: QuotaReadings,
    quota_back_at: Option<Millis>,
    quota_back_wanted: bool,
    quota_back_done_for: Option<Millis>,
    ended: Vec<(SessionId, Millis)>,
    answered: Option<(SessionId, HeldRequest)>,
    shown: Option<Shown>,
    hidden_at: Option<Millis>,
    last_forgotten_at: Option<Millis>,
    attention_peak: u32,
    replaying: bool,
    replay_changed: Vec<SessionId>,
    phrase_turns: BTreeMap<String, usize>,
    sequence: u64,
    bubble_id: u64,
    now: Millis,
}

impl Engine {
    pub fn new(settings: Settings, phrases: Phrases, format: Format) -> Engine {
        Engine {
            settings,
            phrases,
            format,
            sessions: Vec::new(),
            notices: Vec::new(),
            effects: Vec::new(),
            journal: Vec::new(),
            counters: Counters::default(),
            env: Env {
                quiet: false,
                discreet: false,
                sick: false,
                close: BubbleClose::Auto,
            },
            nicknames: BTreeMap::new(),
            quota: QuotaReadings {
                five_hour: None,
                seven_day: None,
            },
            quota_back_at: None,
            quota_back_wanted: false,
            quota_back_done_for: None,
            ended: Vec::new(),
            answered: None,
            shown: None,
            hidden_at: None,
            last_forgotten_at: None,
            attention_peak: 0,
            replaying: false,
            replay_changed: Vec::new(),
            phrase_turns: BTreeMap::new(),
            sequence: 0,
            bubble_id: 0,
            now: Millis(0),
        }
    }

    pub fn configure(
        &mut self,
        settings: Option<Settings>,
        phrases: Option<Phrases>,
        format: Option<Format>,
    ) {
        if let Some(settings) = settings {
            self.settings = settings;
        }
        if let Some(phrases) = phrases {
            self.phrases = phrases;
        }
        if let Some(format) = format {
            self.format = format;
        }
    }

    pub fn action(&mut self, action: &Action, at: Millis) {
        match action {
            Action::Seen { session_id } if self.shows_without_card(session_id) => {
                self.see(session_id, at);
            }
            Action::Seen { session_id } => self.mark_seen(session_id, at),
            Action::SeenAll => {
                for id in self.ids() {
                    self.mark_seen(&id, at);
                }
            }
            Action::BubbleClosed { id } => self.bubble_closed(*id, at),
            Action::Pet => self.pet(at),
            Action::BubbleHover { on } => self.hover(*on, at),
            Action::Decide { request_id, value } => self.decide(request_id, *value, at),
            Action::Answer { request_id, label } => self.answer(request_id, label, at),
        }
        self.evaluate(at);
    }

    pub fn tick(&mut self, at: Millis) {
        self.evaluate(at);
    }

    pub fn request_refresh(&mut self, at: Millis) {
        for session in &self.sessions {
            if let Some(pid) = session.pid {
                self.effects.push(Effect::CheckProcess { pid });
            }
            self.effects.push(Effect::ReadStatus {
                session_id: session.id.clone(),
            });
        }
        self.evaluate(at);
    }

    pub fn drain_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn last_replies(&mut self) -> Vec<Effect> {
        self.release_all();
        let mut effects = self.drain_effects();
        effects.retain(|effect| matches!(effect, Effect::Reply { .. }));
        effects
    }

    pub fn stats(&self) -> Stats {
        Stats {
            events: self.counters.events,
            registry: self.counters.registry,
            bubbles_shown: self.counters.bubbles_shown,
            bubbles_muted: self.counters.bubbles_muted,
            sessions: self.sessions.len(),
            notices: self.notices.len(),
        }
    }

    pub fn journal(&self) -> &[Entry] {
        &self.journal
    }

    fn ids(&self) -> Vec<SessionId> {
        self.sessions
            .iter()
            .map(|session| session.id.clone())
            .collect()
    }

    fn evaluate(&mut self, at: Millis) {
        self.now = at;
        let mut forgotten = false;
        for id in self.ids() {
            if let Some(session) = find_mut(&mut self.sessions, &id)
                && session.state == SessionState::Done
                && at >= session.since + self.settings.done_rest_ms
            {
                session.state = SessionState::Idle;
                self.drop_notice(&attention_key(&id));
                self.hide_key(&attention_key(&id), at);
            }
            if let Some(session) = find_mut(&mut self.sessions, &id)
                && session.state == SessionState::Permission
                && !session.uncertain
                && !session.wait_confirmed
                && at >= session.since + self.settings.stale_ms
            {
                session.uncertain = true;
                self.drop_notice(&attention_key(&id));
                self.hide_key(&attention_key(&id), at);
                self.log(Entry::State {
                    at,
                    session: id.clone(),
                    state: LoggedState::Uncertain,
                    why: "unconfirmed wait",
                });
            }
            if find(&self.sessions, &id)
                .and_then(|session| session.forgets_at(&self.settings))
                .is_some_and(|due| at >= due)
            {
                forgotten = true;
            }
            if find(&self.sessions, &id)
                .and_then(|session| session.request.as_ref())
                .is_some_and(|request| at >= request.since + self.settings.request_wait_ms)
            {
                self.drop_notice(&attention_key(&id));
                self.hide_session(&id, at);
            }
            self.close_late_agents(&id, at);
        }
        if forgotten
            && !self.env.quiet
            && !self.notices.iter().any(|notice| notice.key == "forgotten")
            && !self.replaying
        {
            let soonest = at + self.settings.settle_ms;
            let due = self.last_forgotten_at.map_or(soonest, |last| {
                soonest.max(last + self.settings.forgotten_gap_ms)
            });
            self.add_notice(
                "forgotten".to_owned(),
                NoticeKind::Forgotten,
                due,
                at,
                NoticeData::default(),
            );
        }
        self.quota_back(at);
        self.make_room(at);
        if self
            .shown
            .as_ref()
            .and_then(|shown| shown.hide_at)
            .is_some_and(|hide_at| at >= hide_at)
        {
            self.hide(at);
        }
        self.pick(at);
        self.release_unshown();
    }

    fn add_notice(
        &mut self,
        key: String,
        kind: NoticeKind,
        due_at: Millis,
        created_at: Millis,
        data: NoticeData,
    ) {
        self.sequence = self.sequence.saturating_add(1);
        let notice = Notice {
            key,
            kind,
            due_at,
            created_at,
            muted: false,
            priority: kind.priority(),
            sequence: self.sequence,
            session_id: data.session_id,
            stage: data.stage,
            phrase: data.phrase,
            vars: data.vars,
        };
        put(&mut self.notices, notice, |notice| &notice.key);
    }

    fn drop_notice(&mut self, key: &str) {
        self.notices.retain(|notice| notice.key != key);
    }

    fn log(&mut self, entry: Entry) {
        self.journal.push(entry);
        let excess = self.journal.len().saturating_sub(JOURNAL_MAX);
        self.journal.drain(..excess);
    }
}

fn find<'a>(sessions: &'a [Session], id: &SessionId) -> Option<&'a Session> {
    sessions.iter().find(|session| session.id == *id)
}

fn find_mut<'a>(sessions: &'a mut [Session], id: &SessionId) -> Option<&'a mut Session> {
    sessions.iter_mut().find(|session| session.id == *id)
}

fn put<T, K: PartialEq>(list: &mut Vec<T>, item: T, key: impl Fn(&T) -> &K) {
    match list.iter_mut().find(|slot| key(slot) == key(&item)) {
        Some(slot) => *slot = item,
        None => list.push(item),
    }
}

fn waits(state: SessionState) -> bool {
    announced(state).is_some_and(attention)
}

fn announced(state: SessionState) -> Option<NoticeKind> {
    match state {
        SessionState::Permission => Some(NoticeKind::Permission),
        SessionState::Question => Some(NoticeKind::Question),
        SessionState::Failed => Some(NoticeKind::Failed),
        SessionState::Done => Some(NoticeKind::Done),
        SessionState::Busy | SessionState::Idle => None,
    }
}

fn attention_mood(shown: u32) -> Mood {
    match shown {
        0 | 1 => Mood::Waiting,
        2 => Mood::Insisting,
        _ => Mood::Shouting,
    }
}
