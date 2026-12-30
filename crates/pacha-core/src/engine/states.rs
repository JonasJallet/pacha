use super::decisions::held_request;
use super::{
    Effect, Engine, Entry, LoggedState, NoticeData, NoticeKind, ReplyBody, Session, SessionState,
    announced, attention_key, context_key, decided_key, find, find_mut, put, suspended_key, waits,
};
use crate::basics::present;
use crate::ids::{RequestId, SessionId};
use crate::reader::{HookEvent, ProcStat, ProcState, RegistryEntry};
use crate::text::{button_text, exact_name, final_question, last_sentence, one_line, visible};
use crate::time::Millis;

const ENDED_KEPT: Millis = Millis(60_000);
const ENDED_MAX: usize = 100;
const REQUEST_GAP: Millis = Millis(5000);
const REGISTRY_SLACK: Millis = Millis(5000);

pub(super) struct Change {
    why: &'static str,
    detail: String,
    confirmed: bool,
    announce_at: Option<Millis>,
}

impl Change {
    pub(super) fn because(why: &'static str) -> Change {
        Change {
            why,
            detail: String::new(),
            confirmed: false,
            announce_at: None,
        }
    }
}

impl Engine {
    pub fn hook_event(&mut self, event: &HookEvent, at: Millis) {
        self.counters.events = self.counters.events.saturating_add(1);
        let id = &event.session_id;
        if event.event == "RequestEnd" {
            if find(&self.sessions, id).is_some() {
                self.end(id, event.request_id.as_ref(), at);
            }
            self.evaluate(at);
            return;
        }
        if event.event == "SessionEnd" {
            if find(&self.sessions, id).is_some() {
                self.remove(id, at, "session ended");
            }
            self.remember_ended(id, at);
            self.evaluate(at);
            return;
        }
        let ended_at = self
            .ended
            .iter()
            .find(|(ended, _)| ended == id)
            .map(|&(_, ended_at)| ended_at);
        if let Some(ended_at) = ended_at {
            if event.event != "SessionStart" && at - ended_at < ENDED_KEPT {
                if let Some(request_id) = &event.request_id {
                    self.hand_back(request_id);
                }
                self.log(Entry::Skipped {
                    at,
                    kind: None,
                    session: id.clone(),
                    why: "event after the session ended",
                });
                return;
            }
            self.ended.retain(|(ended, _)| ended != id);
        }
        if find(&self.sessions, id).is_none() {
            self.create(id, at);
        }
        if let Some(session) = find_mut(&mut self.sessions, id) {
            session.tracked = true;
            session.last_event_at = Some(at);
            if let Some(cwd) = present(event.cwd.as_deref()) {
                session.cwd = Some(cwd.to_owned());
            }
            if let Some(title) = present(event.title.as_deref()) {
                session.title = Some(one_line(title));
            }
        }
        match event.event.as_str() {
            "UserPromptSubmit" => self.prompt_submitted(id, at),
            "PermissionRequest" => self.permission_requested(event, at),
            "Notification" => self.notification(event, at),
            "Stop" => self.turn_ended(event, at),
            "StopFailure" => self.stopped_on_error(event, at),
            _ => {}
        }
        self.evaluate(at);
    }

    pub fn registry_record(&mut self, record: &RegistryEntry, at: Millis) {
        self.counters.registry = self.counters.registry.saturating_add(1);
        let id = &record.session_id;
        for other in self.ids() {
            if other != *id
                && find(&self.sessions, &other)
                    .is_some_and(|session| session.pid == Some(record.pid))
            {
                self.remove(&other, at, "session replaced under the same pid");
            }
        }
        let is_new = find(&self.sessions, id).is_none();
        if is_new {
            self.create(id, at);
        }
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if session.pid != Some(record.pid) {
            self.effects.push(Effect::CheckProcess { pid: record.pid });
        }
        session.pid = Some(record.pid);
        session.proc_start.clone_from(&record.proc_start);
        if let Some(cwd) = present(record.cwd.as_deref()) {
            session.cwd = Some(cwd.to_owned());
        }
        if let Some(name) = present(record.name.as_deref()) {
            if present(record.name_source.as_deref()).is_some_and(|source| source != "derived") {
                session.given_name = Some(one_line(name));
            } else {
                session.derived_name = Some(one_line(name));
            }
        }
        let stamp = record
            .status_updated_at
            .map_or(at, Millis::from_f64)
            .min(at);
        let waiting_as = if mentions_permission(record.waiting_for.as_deref().unwrap_or_default()) {
            SessionState::Permission
        } else {
            SessionState::Question
        };
        let status = record.status.as_deref().unwrap_or_default();
        if is_new {
            self.first_status(id, status, waiting_as, stamp, at);
        } else {
            self.next_status(id, status, waiting_as, stamp, at);
        }
        self.evaluate(at);
    }

    pub fn registry_gone(&mut self, pid: u64, at: Millis) {
        for id in self.ids() {
            if find(&self.sessions, &id).is_some_and(|session| session.pid == Some(pid)) {
                self.remove(&id, at, "registry record gone");
            }
        }
        self.evaluate(at);
    }

    pub fn registry_sync(&mut self, pids: &[u64], at: Millis) {
        let silence = self.settings.done_rest_ms;
        for id in self.ids() {
            let Some(session) = find(&self.sessions, &id) else {
                continue;
            };
            match session.pid {
                Some(pid) if pids.contains(&pid) => {
                    self.effects.push(Effect::CheckProcess { pid });
                }
                Some(_) => self.remove(&id, at, "missing from the registry scan"),
                None => {
                    if session.last_event_at.is_none_or(|last| last < at - silence) {
                        self.remove(&id, at, "no known pid and silent");
                    }
                }
            }
        }
        self.evaluate(at);
    }

    pub fn process_info(&mut self, pid: u64, info: Option<&ProcStat>, at: Millis) {
        let Some(id) = self
            .sessions
            .iter()
            .find(|session| session.pid == Some(pid))
            .map(|session| session.id.clone())
        else {
            return;
        };
        let Some(info) = info else {
            return;
        };
        let settle = self.settings.settle_ms;
        let Some(session) = find_mut(&mut self.sessions, &id) else {
            return;
        };
        let reused = !info.start_time.is_empty()
            && present(session.proc_start.as_deref()).is_some_and(|start| start != info.start_time);
        if info.state == ProcState::Missing || reused {
            let why = if reused { "pid reused" } else { "program gone" };
            self.remove(&id, at, why);
        } else if info.state == ProcState::Stopped {
            if !session.suspended {
                session.suspended = true;
                let data = NoticeData {
                    session_id: Some(id.clone()),
                    ..NoticeData::default()
                };
                self.add_notice(
                    suspended_key(&id),
                    NoticeKind::Suspended,
                    at + settle,
                    at,
                    data,
                );
                self.log(Entry::State {
                    at,
                    session: id.clone(),
                    state: LoggedState::Suspended,
                    why: "program stopped",
                });
            }
        } else if session.suspended {
            session.suspended = false;
            self.drop_notice(&suspended_key(&id));
        }
        self.evaluate(at);
    }

    pub(super) fn create(&mut self, id: &SessionId, at: Millis) {
        let session = Session {
            id: id.clone(),
            pid: None,
            proc_start: None,
            cwd: None,
            derived_name: None,
            given_name: None,
            title: None,
            ai_title: None,
            tracked: false,
            state: SessionState::Idle,
            since: at,
            seen: false,
            uncertain: false,
            wait_confirmed: false,
            detail: String::new(),
            background: 0,
            suspended: false,
            forgotten_announced: false,
            context_pct: None,
            context_step: 0.0,
            cost: None,
            shown: 0,
            last_event_at: None,
            request: None,
            another_waits: false,
            of_agents: Vec::new(),
        };
        put(&mut self.sessions, session, |session| &session.id);
    }

    fn remove(&mut self, id: &SessionId, at: Millis, why: &'static str) {
        self.release(id);
        self.release_agents(id);
        self.sessions.retain(|session| session.id != *id);
        for key in [attention_key(id), suspended_key(id), context_key(id)] {
            self.drop_notice(&key);
        }
        self.hide_session(id, at);
        self.effects.push(Effect::Forget {
            session_id: id.clone(),
        });
        self.log(Entry::State {
            at,
            session: id.clone(),
            state: LoggedState::Gone,
            why,
        });
        self.count_attention();
    }

    pub(super) fn release(&mut self, id: &SessionId) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if let Some(request) = session.request.take() {
            self.hand_back(&request.id);
        }
    }

    pub(super) fn release_all(&mut self) {
        for id in self.ids() {
            self.release(&id);
            self.release_agents(&id);
        }
    }

    pub(super) fn hand_back(&mut self, request_id: &RequestId) {
        self.effects.push(Effect::Reply {
            request_id: request_id.clone(),
            body: ReplyBody::Gone,
        });
    }

    pub(super) fn release_unshown(&mut self) {
        for id in self.ids() {
            if !self.shown_or_queued(&attention_key(&id)) {
                self.release(&id);
            }
            self.release_unshown_agents(&id);
        }
    }

    fn remember_ended(&mut self, id: &SessionId, at: Millis) {
        put(&mut self.ended, (id.clone(), at), |(ended, _)| ended);
        let mut index = 0;
        while let Some(&(_, ended_at)) = self.ended.get(index) {
            if at - ended_at > ENDED_KEPT || self.ended.len() > ENDED_MAX {
                self.ended.remove(index);
            } else {
                index += 1;
            }
        }
    }

    fn prompt_submitted(&mut self, id: &SessionId, at: Millis) {
        self.set_state(
            id,
            SessionState::Busy,
            at,
            Change::because("prompt submitted"),
        );
        if let Some(session) = find_mut(&mut self.sessions, id) {
            session.background = 0;
        }
        self.effects.push(Effect::ReadStatus {
            session_id: id.clone(),
        });
    }

    fn permission_requested(&mut self, event: &HookEvent, at: Millis) {
        let id = &event.session_id;
        if let Some(request_id) = &event.request_id
            && self.waits_apart(event)
        {
            self.hold_apart(id, held_request(event, request_id, at), at);
            return;
        }
        let mut parts = Vec::new();
        if let Some(tool) = present(event.tool.as_deref()) {
            parts.push(exact_name(tool));
        }
        if !event.tool_detail.is_empty() {
            parts.push(event.tool_detail.clone());
        }
        let detail = parts.join(&self.format.detail);
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        let again = session.state == SessionState::Permission
            && (at - session.since > REQUEST_GAP
                || (!detail.is_empty() && !session.detail.is_empty() && detail != session.detail));
        let confirmed = again && session.wait_confirmed;
        let held = session.request.as_ref().map(|request| &request.id);
        let another_waits = session.another_waits
            || held.is_some_and(|held| Some(held) != event.request_id.as_ref());
        if again {
            session.state = SessionState::Busy;
        }
        self.set_state(
            id,
            SessionState::Permission,
            at,
            Change {
                detail,
                confirmed,
                ..Change::because("permission request")
            },
        );
        if let Some(session) = find_mut(&mut self.sessions, id) {
            session.another_waits = another_waits;
        }
        if let Some(request_id) = &event.request_id {
            self.hold(event, request_id, at);
        }
    }

    fn notification(&mut self, event: &HookEvent, at: Millis) {
        let id = &event.session_id;
        let kind = event.notification_type.as_deref().unwrap_or_default();
        let detail = one_line(&visible(event.message.as_deref().unwrap_or_default()));
        if kind == "permission_prompt" {
            self.set_state(
                id,
                SessionState::Permission,
                at,
                Change {
                    detail,
                    ..Change::because("notification")
                },
            );
        } else if kind == "agent_needs_input"
            || kind.starts_with("elicitation_dialog")
            || kind == "elicitation_url_dialog"
        {
            self.set_state(
                id,
                SessionState::Question,
                at,
                Change {
                    detail,
                    ..Change::because("notification")
                },
            );
        } else if kind == "idle_prompt"
            && find(&self.sessions, id).is_some_and(|session| session.state == SessionState::Busy)
        {
            self.set_state(
                id,
                SessionState::Done,
                at,
                Change::because("idle notification"),
            );
        }
    }

    fn turn_ended(&mut self, event: &HookEvent, at: Millis) {
        let id = &event.session_id;
        let message = event.last_message.as_deref().unwrap_or_default();
        let question = final_question(message);
        let agents = if event.partial {
            0
        } else {
            event.background_agents
        };
        if agents > 0 && question.is_empty() {
            self.set_state(
                id,
                SessionState::Busy,
                at,
                Change::because("end of turn, agents still running"),
            );
            if let Some(session) = find_mut(&mut self.sessions, id) {
                session.background = agents;
            }
        } else {
            if !event.partial
                && let Some(session) = find_mut(&mut self.sessions, id)
            {
                session.background = event.background_tasks;
            }
            let (state, detail) = if question.is_empty() {
                (SessionState::Done, last_sentence(message))
            } else {
                (SessionState::Question, question)
            };
            let detail = visible(&button_text(&detail));
            self.set_state(
                id,
                state,
                at,
                Change {
                    detail,
                    ..Change::because("end of turn")
                },
            );
        }
        self.effects.push(Effect::ReadStatus {
            session_id: id.clone(),
        });
    }

    fn stopped_on_error(&mut self, event: &HookEvent, at: Millis) {
        let id = &event.session_id;
        let detail = self
            .phrases
            .reason(event.error.as_deref().unwrap_or("null"))
            .or(self.phrases.reason("unknown"))
            .unwrap_or("error")
            .to_owned();
        self.set_state(
            id,
            SessionState::Failed,
            at,
            Change {
                detail,
                ..Change::because("stopped on an error")
            },
        );
        if event.error.as_deref() == Some("rate_limit") {
            self.quota_back_wanted = true;
            self.schedule_quota_back(at);
        }
        self.effects.push(Effect::ReadStatus {
            session_id: id.clone(),
        });
    }

    fn first_status(
        &mut self,
        id: &SessionId,
        status: &str,
        waiting_as: SessionState,
        stamp: Millis,
        at: Millis,
    ) {
        match status {
            "busy" => self.set_state(id, SessionState::Busy, stamp, Change::because("registry")),
            "waiting" => self.set_state(
                id,
                waiting_as,
                stamp,
                Change {
                    confirmed: true,
                    announce_at: Some(at),
                    ..Change::because("registry")
                },
            ),
            _ => {
                if let Some(session) = find_mut(&mut self.sessions, id) {
                    session.since = stamp;
                }
            }
        }
    }

    fn next_status(
        &mut self,
        id: &SessionId,
        status: &str,
        waiting_as: SessionState,
        stamp: Millis,
        at: Millis,
    ) {
        let Some(session) = find(&self.sessions, id) else {
            return;
        };
        let (state, since) = (session.state, session.since);
        let ends_turn = self.idle_ends_turn(session, stamp);
        if status == "waiting" {
            if state == SessionState::Permission
                || (state == SessionState::Question && waiting_as == SessionState::Question)
            {
                if stamp >= since - REGISTRY_SLACK {
                    self.confirm_wait(id, at);
                }
            } else if stamp > since {
                self.set_state(
                    id,
                    waiting_as,
                    stamp,
                    Change {
                        confirmed: true,
                        announce_at: Some(at),
                        ..Change::because("registry")
                    },
                );
            }
        } else if stamp > since {
            if status == "busy" && state != SessionState::Busy {
                self.set_state(id, SessionState::Busy, stamp, Change::because("registry"));
            } else if status == "idle" && ends_turn {
                self.set_state(
                    id,
                    SessionState::Done,
                    stamp,
                    Change {
                        announce_at: Some(at),
                        ..Change::because("registry")
                    },
                );
            }
        }
    }

    fn confirm_wait(&mut self, id: &SessionId, at: Millis) {
        let settle = self.settings.settle_ms;
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.wait_confirmed = true;
        if session.uncertain {
            session.uncertain = false;
            if self.replaying {
                put(&mut self.replay_changed, id.clone(), |id| id);
            } else if !session.seen
                && let Some(kind) = announced(session.state)
            {
                let data = NoticeData {
                    session_id: Some(id.clone()),
                    stage: session.shown,
                    ..NoticeData::default()
                };
                self.add_notice(attention_key(id), kind, at + settle, at, data);
            }
        }
    }

    pub(super) fn set_state(
        &mut self,
        id: &SessionId,
        state: SessionState,
        at: Millis,
        change: Change,
    ) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if session.state == state {
            if session.detail.is_empty() && !change.detail.is_empty() {
                session.detail = change.detail;
            }
            if change.confirmed {
                session.wait_confirmed = true;
            }
            return;
        }
        self.release(id);
        self.drop_notice(&attention_key(id));
        self.hide_key(&attention_key(id), at);
        if self.another_waits(id) {
            self.hide_key(&decided_key(id), at);
        }
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.state = state;
        session.since = at;
        session.seen = false;
        session.another_waits = false;
        session.uncertain = false;
        session.wait_confirmed = change.confirmed;
        session.detail = change.detail;
        session.shown = 0;
        session.forgotten_announced = false;
        if state == SessionState::Busy {
            session.background = 0;
        }
        self.log(Entry::State {
            at,
            session: id.clone(),
            state: state.into(),
            why: change.why,
        });
        let announce_at = change.announce_at.unwrap_or(at);
        if let Some(kind) = announced(state) {
            if self.replaying {
                put(&mut self.replay_changed, id.clone(), |id| id);
            } else {
                let data = NoticeData {
                    session_id: Some(id.clone()),
                    ..NoticeData::default()
                };
                self.add_notice(
                    attention_key(id),
                    kind,
                    announce_at + self.settings.settle_ms,
                    announce_at,
                    data,
                );
            }
        }
        self.count_attention();
    }

    fn count_attention(&mut self) {
        let count = self
            .sessions
            .iter()
            .filter(|session| waits(session.state))
            .count();
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        if count > self.attention_peak {
            self.attention_peak = count;
        }
        if count == 0 {
            self.attention_peak = 0;
        }
    }

    fn idle_ends_turn(&self, session: &Session, stamp: Millis) -> bool {
        match session.state {
            SessionState::Busy | SessionState::Permission => true,
            SessionState::Question => {
                session.wait_confirmed
                    || !session.tracked
                    || (self.replaying && stamp > session.since + REGISTRY_SLACK)
            }
            SessionState::Done | SessionState::Idle | SessionState::Failed => false,
        }
    }
}

fn mentions_permission(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("permission") || lower.contains("sandbox")
}
