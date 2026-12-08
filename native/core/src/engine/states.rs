use super::{
    Effect, Engine, Entry, LoggedState, NoticeData, NoticeKind, ReplyBody, Session, SessionState,
    announced, attention_key, find, find_mut, put, waits,
};
use crate::js::present;
use crate::reader::{HookEvent, ProcStat, ProcState, RegistryEntry};
use crate::text::{final_question, folder_of, last_sentence, one_line, truncate};
use crate::time::Millis;

const ENDED_KEPT: Millis = Millis(60_000);
const ENDED_MAX: usize = 100;
const REQUEST_GAP: Millis = Millis(5000);
const REGISTRY_SLACK: Millis = Millis(5000);
const NAME_MAX: usize = 32;

struct Change {
    why: &'static str,
    detail: String,
    confirmed: bool,
    announce_at: Option<Millis>,
}

impl Change {
    fn because(why: &'static str) -> Change {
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
        let id = event.session_id.as_str();
        if event.event == "RequestEnd" {
            if find(&self.sessions, id).is_some() {
                self.end(id, event.request_id.as_deref(), at);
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
                self.log(Entry::Skipped {
                    at,
                    kind: None,
                    session: id.to_owned(),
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
        let id = record.session_id.as_str();
        for other in self.ids() {
            if other != id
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
                    format!("suspended:{id}"),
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
            self.drop_notice(&format!("suspended:{id}"));
        }
        self.evaluate(at);
    }

    pub(super) fn create(&mut self, id: &str, at: Millis) {
        let session = Session {
            id: id.to_owned(),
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
        };
        put(&mut self.sessions, session, |session| session.id.as_str());
    }

    fn remove(&mut self, id: &str, at: Millis, why: &'static str) {
        self.release(id);
        self.sessions.retain(|session| session.id != id);
        for key in [
            attention_key(id),
            format!("suspended:{id}"),
            format!("context:{id}"),
        ] {
            self.drop_notice(&key);
        }
        self.hide_session(id, at);
        self.effects.push(Effect::Forget {
            session_id: id.to_owned(),
        });
        self.log(Entry::State {
            at,
            session: id.to_owned(),
            state: LoggedState::Gone,
            why,
        });
        self.count_attention();
    }

    pub(super) fn release(&mut self, id: &str) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if let Some(request) = session.request.take() {
            self.effects.push(Effect::Reply {
                request_id: request.id,
                body: ReplyBody::Gone,
            });
        }
    }

    pub(super) fn name(&self, session: &Session) -> String {
        let own = folder_of(session.cwd.as_deref().unwrap_or_default());
        let folder = if own.is_empty() {
            "session".to_owned()
        } else {
            own
        };
        let twin = self.sessions.iter().any(|other| {
            other.id != session.id && folder_of(other.cwd.as_deref().unwrap_or_default()) == folder
        });
        let number = session
            .derived_name
            .as_deref()
            .and_then(|name| name.rsplit_once('-'))
            .map(|(_, digits)| digits)
            .filter(|digits| {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
            });
        let plain = match number {
            Some(number) if twin => format!("{folder} {number}"),
            _ => folder,
        };
        if self.env.discreet {
            return truncate(&plain, NAME_MAX);
        }
        self.nicknames.get(&session.id).cloned().unwrap_or_else(|| {
            let shown = session
                .given_name
                .as_deref()
                .or(session.title.as_deref())
                .or(session.ai_title.as_deref())
                .unwrap_or(&plain);
            truncate(shown, NAME_MAX)
        })
    }

    pub fn set_nickname(&mut self, session_id: &str, name: &str) {
        if name.is_empty() {
            self.nicknames.remove(session_id);
        } else {
            self.nicknames
                .insert(session_id.to_owned(), name.to_owned());
        }
    }

    pub fn session_title(&mut self, session_id: &str, title: &str, at: Millis) {
        let Some(session) = find_mut(&mut self.sessions, session_id) else {
            return;
        };
        let clean = one_line(title);
        if !clean.is_empty() && session.ai_title.as_deref() != Some(clean.as_str()) {
            session.ai_title = Some(clean);
            self.evaluate(at);
        }
    }

    pub(super) fn mark_seen(&mut self, id: &str, at: Millis) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if !waits(session.state) && session.state != SessionState::Done {
            return;
        }
        session.seen = true;
        self.drop_notice(&attention_key(id));
        self.hide_session(id, at);
        if let Some(session) = find_mut(&mut self.sessions, id)
            && session.state == SessionState::Done
        {
            session.state = SessionState::Idle;
        }
        self.log(Entry::Seen {
            at,
            session: id.to_owned(),
        });
    }

    fn remember_ended(&mut self, id: &str, at: Millis) {
        put(&mut self.ended, (id.to_owned(), at), |(ended, _)| {
            ended.as_str()
        });
        let mut index = 0;
        while let Some(&(_, ended_at)) = self.ended.get(index) {
            if at - ended_at > ENDED_KEPT || self.ended.len() > ENDED_MAX {
                self.ended.remove(index);
            } else {
                index += 1;
            }
        }
    }

    fn prompt_submitted(&mut self, id: &str, at: Millis) {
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
            session_id: id.to_owned(),
        });
    }

    fn permission_requested(&mut self, event: &HookEvent, at: Millis) {
        let id = event.session_id.as_str();
        let mut parts = Vec::new();
        if let Some(tool) = present(event.tool.as_deref()) {
            parts.push(tool);
        }
        if !event.tool_detail.is_empty() {
            parts.push(event.tool_detail.as_str());
        }
        let detail = parts.join(&self.format.detail);
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        let again = session.state == SessionState::Permission
            && (at - session.since > REQUEST_GAP
                || (!detail.is_empty() && !session.detail.is_empty() && detail != session.detail));
        let confirmed = again && session.wait_confirmed;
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
        if let Some(request_id) = present(event.request_id.as_deref()) {
            self.hold(event, request_id, at);
        }
    }

    fn notification(&mut self, event: &HookEvent, at: Millis) {
        let id = event.session_id.as_str();
        let kind = event.notification_type.as_deref().unwrap_or_default();
        let detail = one_line(event.message.as_deref().unwrap_or_default());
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
        let id = event.session_id.as_str();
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
            session_id: id.to_owned(),
        });
    }

    fn stopped_on_error(&mut self, event: &HookEvent, at: Millis) {
        let id = event.session_id.as_str();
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
            session_id: id.to_owned(),
        });
    }

    fn first_status(
        &mut self,
        id: &str,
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
        id: &str,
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

    fn confirm_wait(&mut self, id: &str, at: Millis) {
        let settle = self.settings.settle_ms;
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.wait_confirmed = true;
        if session.uncertain {
            session.uncertain = false;
            if self.replaying {
                put(&mut self.replay_changed, id.to_owned(), String::as_str);
            } else if !session.seen
                && let Some(kind) = announced(session.state)
            {
                let data = NoticeData {
                    session_id: Some(id.to_owned()),
                    stage: session.shown,
                    ..NoticeData::default()
                };
                self.add_notice(attention_key(id), kind, at + settle, at, data);
            }
        }
    }

    fn set_state(&mut self, id: &str, state: SessionState, at: Millis, change: Change) {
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
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.state = state;
        session.since = at;
        session.seen = false;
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
            session: id.to_owned(),
            state: logged(state),
            why: change.why,
        });
        let announce_at = change.announce_at.unwrap_or(at);
        if let Some(kind) = announced(state) {
            if self.replaying {
                put(&mut self.replay_changed, id.to_owned(), String::as_str);
            } else {
                let data = NoticeData {
                    session_id: Some(id.to_owned()),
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

fn logged(state: SessionState) -> LoggedState {
    match state {
        SessionState::Busy => LoggedState::Busy,
        SessionState::Permission => LoggedState::Permission,
        SessionState::Question => LoggedState::Question,
        SessionState::Done => LoggedState::Done,
        SessionState::Idle => LoggedState::Idle,
        SessionState::Failed => LoggedState::Failed,
    }
}
