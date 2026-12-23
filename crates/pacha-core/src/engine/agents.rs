use super::{Engine, HeldRequest, NoticeData, NoticeKind, Session, agent_key, find, find_mut, put};
use crate::ids::{RequestId, SessionId};
use crate::reader::{HookEvent, RequestKind};
use crate::time::Millis;

impl Engine {
    pub(super) fn waits_apart(&self, event: &HookEvent) -> bool {
        event.from_agent
            && !self.env.quiet
            && event.request.as_ref().is_none_or(|request| {
                !matches!(request.kind, RequestKind::Question | RequestKind::Plan)
            })
    }

    pub(super) fn hold_apart(&mut self, id: &SessionId, request: HeldRequest, at: Millis) {
        let key = agent_key(&request.id);
        let since = request.since;
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        put(&mut session.of_agents, request, |request| &request.id);
        let due_at = at + self.settings.settle_ms;
        self.add_card(key, id, due_at, since);
    }

    pub(super) fn add_card(&mut self, key: String, id: &SessionId, due_at: Millis, since: Millis) {
        let data = NoticeData {
            session_id: Some(id.clone()),
            ..NoticeData::default()
        };
        self.add_notice(key, NoticeKind::Permission, due_at, since, data);
    }

    pub(super) fn leave_agent(
        &mut self,
        id: &SessionId,
        request_id: &RequestId,
    ) -> Option<HeldRequest> {
        let session = find_mut(&mut self.sessions, id)?;
        let place = of_agent(session, request_id)?;
        let request = session.of_agents.remove(place);
        self.drop_notice(&agent_key(request_id));
        Some(request)
    }

    pub(super) fn release_agents(&mut self, id: &SessionId) -> bool {
        let held = find(&self.sessions, id).map_or_else(Vec::new, requests_of_agents);
        for request_id in &held {
            self.leave_agent(id, request_id);
            self.hand_back(request_id);
        }
        !held.is_empty()
    }

    pub(super) fn close_late_agents(&mut self, id: &SessionId, at: Millis) {
        let wait = self.settings.request_wait_ms;
        let late: Vec<String> = find(&self.sessions, id).map_or_else(Vec::new, |session| {
            let requests = session.of_agents.iter();
            requests
                .filter(|request| at >= request.since + wait)
                .map(|request| agent_key(&request.id))
                .collect()
        });
        for key in late {
            self.drop_notice(&key);
            self.hide_key(&key, at);
        }
    }

    pub(super) fn release_unshown_agents(&mut self, id: &SessionId) {
        let held = find(&self.sessions, id).map_or_else(Vec::new, requests_of_agents);
        for request_id in held {
            if !self.shown_or_queued(&agent_key(&request_id)) {
                self.leave_agent(id, &request_id);
                self.hand_back(&request_id);
            }
        }
    }

    pub(crate) fn held_for_agents(&self) -> Vec<(SessionId, RequestId)> {
        let sessions = self.sessions.iter();
        let held = sessions.flat_map(|session| {
            let requests = session.of_agents.iter();
            requests.map(|request| (session.id.clone(), request.id.clone()))
        });
        held.collect()
    }

    pub(crate) fn ask_again(&mut self, at: Millis) -> bool {
        let Some((id, request)) = self.answered.take() else {
            return false;
        };
        let Some(session) = find_mut(&mut self.sessions, &id) else {
            return false;
        };
        let key = agent_key(&request.id);
        let since = request.since;
        session.of_agents.push(request);
        session.of_agents.sort_by_key(|request| request.since);
        self.add_card(key, &id, at, since);
        true
    }
}

fn of_agent(session: &Session, request_id: &RequestId) -> Option<usize> {
    session
        .of_agents
        .iter()
        .position(|request| request.id == *request_id)
}

fn requests_of_agents(session: &Session) -> Vec<RequestId> {
    let requests = session.of_agents.iter();
    requests.map(|request| request.id.clone()).collect()
}
