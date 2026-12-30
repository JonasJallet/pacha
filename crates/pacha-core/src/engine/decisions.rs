use super::bubbles::Content;
use super::{
    Bubble, DecisionCard, Effect, Engine, HeldRequest, Mood, NoticeKind, ReplyBody, Verdict,
    agent_key, attention_key, decided_key, find, find_mut, waits,
};
use crate::basics;
use crate::card::{FOLDER_ROOM, QUESTION_ROOM, path_text, unread};
use crate::ids::{RequestId, SessionId};
use crate::reader::{HookEvent, RequestKind, buttons_fit};
use crate::text::{end_of, exact_name, one_line, truncate, visible};
use crate::time::Millis;

const TOOL_MAX: usize = 80;
const LOOK_THERE_MS: Millis = Millis(10_000);

fn folder_shown(cwd: &str) -> String {
    let whole = path_text(cwd);
    let (first, last) = FOLDER_ROOM;
    if basics::utf16_len(&whole) <= first + 1 + last {
        return whole;
    }
    let start = basics::head(&whole, first);
    let end = end_of(&whole, last);
    format!("{start}…{end}")
}

pub fn folder_has_only_the_cut_mark(shown: &str) -> bool {
    let (first, last) = FOLDER_ROOM;
    shown.split_once('…').is_some_and(|(start, end)| {
        !end.contains('…')
            && (first - 1..=first).contains(&basics::utf16_len(start))
            && (last - 2..=last).contains(&basics::utf16_len(end))
    })
}

pub(super) fn held_request(event: &HookEvent, request_id: &RequestId, at: Millis) -> HeldRequest {
    let request = event
        .request
        .clone()
        .unwrap_or_else(|| unread(event.tool.as_deref()));
    HeldRequest {
        id: request_id.clone(),
        kind: request.kind,
        tool: event.tool.clone().unwrap_or_default(),
        cwd: event.cwd.clone(),
        relative_path: event.relative_path,
        lines: request.lines,
        questions: request.questions,
        truncated: request.truncated,
        text_at: request.text_at,
        since: at,
    }
}

impl Engine {
    pub(super) fn hold(&mut self, event: &HookEvent, request_id: &RequestId, at: Millis) {
        let id = &event.session_id;
        if find(&self.sessions, id)
            .and_then(|session| session.request.as_ref())
            .is_some_and(|request| request.id != *request_id)
        {
            self.release(id);
        }
        if self.env.quiet {
            self.hand_back(request_id);
            return;
        }
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.request = Some(held_request(event, request_id, at));
        session.seen = false;
        self.hide_session(id, at);
        self.add_card(attention_key(id), id, at + self.settings.settle_ms, at);
    }

    pub(crate) fn held(&self, id: &SessionId) -> Option<&RequestId> {
        let request = find(&self.sessions, id)?.request.as_ref()?;
        Some(&request.id)
    }

    pub(crate) fn end_unattended(&mut self, id: &SessionId, request_id: &RequestId, at: Millis) {
        self.hand_back(request_id);
        self.end(id, Some(request_id), at);
    }

    pub(super) fn end(&mut self, id: &SessionId, request_id: Option<&RequestId>, at: Millis) {
        if let Some(request_id) = request_id
            && self.leave_agent(id, request_id).is_some()
        {
            self.hide_key(&agent_key(request_id), at);
            return;
        }
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if session
            .request
            .as_ref()
            .is_none_or(|request| Some(&request.id) != request_id)
        {
            return;
        }
        session.request = None;
        self.drop_notice(&attention_key(id));
        self.hide_session(id, at);
    }

    pub(super) fn decide(&mut self, request_id: &RequestId, value: Verdict, at: Millis) {
        let Some((id, request)) = self.holder(request_id) else {
            return;
        };
        if matches!(request.kind, RequestKind::Question | RequestKind::Plan) {
            return;
        }
        let own = find(&self.sessions, &id).is_some_and(|session| session.asked_itself(request_id));
        let (body, phrase, mood) = match value {
            Verdict::Allow if own && self.another_waits(&id) => {
                (ReplyBody::Allow, "decided.allowed", Mood::Happy)
            }
            Verdict::Allow => (ReplyBody::Allow, "decided.allow", Mood::Happy),
            Verdict::Deny => (ReplyBody::Deny, "decided.deny", Mood::Calm),
        };
        let said = self.phrase(phrase, &[]);
        self.conclude(&id, request_id, body, said, mood, at);
    }

    pub(super) fn answer(&mut self, request_id: &RequestId, label: &str, at: Millis) {
        let Some((id, request)) = self.holder(request_id) else {
            return;
        };
        if request.kind != RequestKind::Question {
            return;
        }
        let offered = request
            .questions
            .first()
            .and_then(|first| first.labels.iter().find(|offered| offered.sent == label));
        let Some(label) = offered.cloned() else {
            return;
        };
        let body = ReplyBody::Answer { label: label.sent };
        let said = self.phrase("answered", &[("answer", label.shown.as_str())]);
        self.conclude(&id, request_id, body, said, Mood::Happy, at);
    }

    pub fn undelivered(&mut self, bubble: Bubble, asked_again: bool, at: Millis) -> Bubble {
        let hide_at = Some(at + LOOK_THERE_MS);
        if let Some(shown) = &mut self.shown
            && shown.id == bubble.id
        {
            shown.hide_at = hide_at;
            shown.closes_at = hide_at;
        }
        if let Some(session) = bubble
            .session_id
            .as_ref()
            .and_then(|id| find_mut(&mut self.sessions, id))
            && waits(session.state)
        {
            session.seen = false;
        }
        let said = if asked_again {
            "decided.unsent"
        } else {
            "decided.lost"
        };
        Bubble {
            lines: vec![visible(&self.phrase(said, &[]))],
            mood: Mood::Error,
            hide_at,
            ..bubble
        }
    }

    pub(super) fn decision(&mut self, id: &SessionId, key: &str) -> Option<(String, DecisionCard)> {
        let session = find(&self.sessions, id)?;
        let request = session.held_under(key)?;
        if request.kind == RequestKind::Plan {
            return None;
        }
        let name = self.name(session);
        let tool = truncate(&one_line(&exact_name(&request.tool)), TOOL_MAX);
        if request.kind == RequestKind::Question {
            let [only] = request.questions.as_slice() else {
                return None;
            };
            if only.multi_select || !(2..=3).contains(&only.labels.len()) || self.env.discreet {
                return None;
            }
            let card = DecisionCard {
                request_id: request.id.clone(),
                kind: request.kind,
                tool,
                name,
                folder: None,
                lines: request.lines.clone(),
                choices: buttons_fit(&only.labels).then(|| only.labels.clone()),
                masked: false,
                truncated: request.truncated,
                text_at: request.text_at.clone(),
            };
            return Some((truncate(&only.question, QUESTION_ROOM), card));
        }
        let key = match request.kind {
            RequestKind::Command => "ask.command",
            RequestKind::Edit => "ask.edit",
            RequestKind::Write => "ask.write",
            RequestKind::Question | RequestKind::Plan | RequestKind::Other => "ask.other",
        };
        let runs_somewhere = request.relative_path
            || matches!(request.kind, RequestKind::Command | RequestKind::Other);
        let bare = request.lines.is_empty();
        let folder = basics::present(request.cwd.as_deref())
            .filter(|_| runs_somewhere && !(self.env.discreet && bare))
            .map(folder_shown);
        let card = DecisionCard {
            request_id: request.id.clone(),
            kind: request.kind,
            tool,
            name,
            folder,
            lines: request.lines.clone(),
            choices: None,
            masked: self.env.discreet && !bare,
            truncated: request.truncated,
            text_at: request.text_at.clone(),
        };
        let line = self.phrase(key, &[("tool", &card.tool)]);
        Some((line, card))
    }

    fn holder(&self, request_id: &RequestId) -> Option<(SessionId, &HeldRequest)> {
        self.sessions.iter().find_map(|candidate| {
            candidate
                .held()
                .find(|request| request.id == *request_id)
                .map(|request| (candidate.id.clone(), request))
        })
    }

    pub(super) fn another_waits(&self, id: &SessionId) -> bool {
        find(&self.sessions, id).is_some_and(|session| session.another_waits)
    }

    fn conclude(
        &mut self,
        id: &SessionId,
        request_id: &RequestId,
        body: ReplyBody,
        said: String,
        mood: Mood,
        at: Millis,
    ) {
        let mut another_waits = false;
        self.answered = self
            .leave_agent(id, request_id)
            .map(|request| (id.clone(), request));
        if self.answered.is_none() {
            let Some(session) = find_mut(&mut self.sessions, id) else {
                return;
            };
            session.request = None;
            another_waits = session.another_waits;
            session.seen = !another_waits;
            self.drop_notice(&attention_key(id));
        }
        self.effects.push(Effect::Reply {
            request_id: request_id.clone(),
            body,
        });
        let mut lines = vec![said];
        let content = if another_waits {
            lines.push(self.phrase("decided.another", &[]));
            Content::decided(id, lines, Mood::Waiting, LOOK_THERE_MS)
        } else {
            let duration = self.settings.decision_result_ms.max(Millis(1));
            Content::decided(id, lines, mood, duration)
        };
        if let Some((covered, other)) = self.shown_card() {
            self.requeue_card(covered, &other, at);
        }
        self.show(
            &decided_key(id),
            NoticeKind::Permission.priority(),
            content,
            at,
        );
    }
}
