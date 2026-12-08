use super::bubbles::Content;
use super::{
    BubbleKind, DecisionCard, Effect, Engine, HeldRequest, Mood, NoticeData, NoticeKind, ReplyBody,
    Verdict, attention_key, find, find_mut,
};
use crate::reader::{HookEvent, Request, RequestKind};
use crate::time::Millis;

impl Engine {
    pub(super) fn hold(&mut self, event: &HookEvent, request_id: &str, at: Millis) {
        let id = event.session_id.as_str();
        if find(&self.sessions, id)
            .and_then(|session| session.request.as_ref())
            .is_some_and(|request| request.id != request_id)
        {
            self.release(id);
        }
        if self.env.quiet {
            self.effects.push(Effect::Reply {
                request_id: request_id.to_owned(),
                body: ReplyBody::Gone,
            });
            return;
        }
        let request = event.request.clone().unwrap_or(Request {
            kind: RequestKind::Other,
            lines: Vec::new(),
            questions: Vec::new(),
            truncated: false,
        });
        let settle = self.settings.settle_ms;
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        session.request = Some(HeldRequest {
            id: request_id.to_owned(),
            kind: request.kind,
            tool: event.tool.clone().unwrap_or_default(),
            lines: request.lines,
            questions: request.questions,
            truncated: request.truncated,
            since: at,
        });
        session.seen = false;
        self.hide_session(id, at);
        let data = NoticeData {
            session_id: Some(id.to_owned()),
            ..NoticeData::default()
        };
        self.add_notice(
            attention_key(id),
            NoticeKind::Permission,
            at + settle,
            at,
            data,
        );
    }

    pub(super) fn end(&mut self, id: &str, request_id: Option<&str>, at: Millis) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if session
            .request
            .as_ref()
            .is_none_or(|request| Some(request.id.as_str()) != request_id)
        {
            return;
        }
        session.request = None;
        self.drop_notice(&attention_key(id));
        self.hide_session(id, at);
    }

    pub(super) fn decide(&mut self, request_id: &str, value: Verdict, at: Millis) {
        let Some((id, request)) = self.holder(request_id) else {
            return;
        };
        if matches!(request.kind, RequestKind::Question | RequestKind::Plan) {
            return;
        }
        let (body, phrase, mood) = match value {
            Verdict::Allow => (ReplyBody::Allow, "decided.allow", Mood::Happy),
            Verdict::Deny => (ReplyBody::Deny, "decided.deny", Mood::Calm),
        };
        self.conclude(&id, body, phrase, &[], mood, at);
    }

    pub(super) fn answer(&mut self, request_id: &str, label: &str, at: Millis) {
        let Some((id, request)) = self.holder(request_id) else {
            return;
        };
        let offered = request.kind == RequestKind::Question
            && request
                .questions
                .first()
                .is_some_and(|first| first.labels.iter().any(|offered| offered == label));
        if !offered {
            return;
        }
        let body = ReplyBody::Answer {
            label: label.to_owned(),
        };
        self.conclude(&id, body, "answered", &[("answer", label)], Mood::Happy, at);
    }

    pub(super) fn decision(&mut self, id: &str) -> Option<(String, DecisionCard)> {
        let session = find(&self.sessions, id)?;
        let request = session.request.as_ref()?;
        if request.kind == RequestKind::Plan {
            return None;
        }
        let name = self.name(session);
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
                tool: request.tool.clone(),
                name,
                lines: Vec::new(),
                choices: Some(only.labels.clone()),
                masked: false,
                truncated: false,
            };
            return Some((only.question.clone(), card));
        }
        let key = match request.kind {
            RequestKind::Command => "ask.command",
            RequestKind::Edit => "ask.edit",
            RequestKind::Write => "ask.write",
            RequestKind::Question | RequestKind::Plan | RequestKind::Other => "ask.other",
        };
        let card = DecisionCard {
            request_id: request.id.clone(),
            kind: request.kind,
            tool: request.tool.clone(),
            name,
            lines: request.lines.clone(),
            choices: None,
            masked: self.env.discreet,
            truncated: request.truncated,
        };
        let line = self.phrase(key, &[("tool", &card.tool)]);
        Some((line, card))
    }

    fn holder(&self, request_id: &str) -> Option<(String, &HeldRequest)> {
        self.sessions.iter().find_map(|candidate| {
            candidate
                .request
                .as_ref()
                .filter(|request| request.id == request_id)
                .map(|request| (candidate.id.clone(), request))
        })
    }

    fn conclude(
        &mut self,
        id: &str,
        body: ReplyBody,
        phrase: &str,
        vars: &[(&str, &str)],
        mood: Mood,
        at: Millis,
    ) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        let Some(request) = session.request.take() else {
            return;
        };
        session.seen = true;
        self.effects.push(Effect::Reply {
            request_id: request.id,
            body,
        });
        self.drop_notice(&attention_key(id));
        let line = self.phrase(phrase, vars);
        let content = Content {
            kind: BubbleKind::Decided,
            stage: 0,
            session_id: Some(id.to_owned()),
            lines: vec![line],
            mood,
            sticky: false,
            actions: false,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: Some(self.settings.decision_result_ms),
        };
        self.show(
            &format!("decided:{id}"),
            NoticeKind::Permission.priority(),
            content,
            at,
        );
    }
}
