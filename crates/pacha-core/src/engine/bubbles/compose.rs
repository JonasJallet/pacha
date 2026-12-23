use super::phrases::{mood_of, reminders};
use crate::engine::{
    BubbleKind, Choice, DecisionCard, Engine, Entry, Mood, Notice, NoticeKind, SessionState,
    announced, attention_mood, find, is_agent_key,
};
use crate::ids::SessionId;
use crate::time::{Millis, format_duration};

pub(in crate::engine) struct Content {
    pub(super) kind: BubbleKind,
    pub(super) stage: u32,
    pub(super) session_id: Option<SessionId>,
    pub(super) lines: Vec<String>,
    pub(super) mood: Mood,
    pub(super) sticky: bool,
    pub(super) actions: bool,
    pub(super) choices: Option<Vec<Choice>>,
    pub(super) merged: Option<Vec<String>>,
    pub(super) decision: Option<DecisionCard>,
    pub(super) until: Option<Millis>,
    pub(super) duration: Option<Millis>,
}

pub(super) fn named_session(id: Option<&SessionId>) -> Option<&SessionId> {
    id.filter(|id| !id.as_str().is_empty())
}

impl Content {
    fn new(
        kind: BubbleKind,
        session_id: Option<&SessionId>,
        lines: Vec<String>,
        mood: Mood,
    ) -> Content {
        Content {
            kind,
            stage: 0,
            session_id: session_id.cloned(),
            lines,
            mood,
            sticky: false,
            actions: false,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: None,
        }
    }

    pub(in crate::engine) fn decided(
        id: &SessionId,
        lines: Vec<String>,
        mood: Mood,
        duration: Millis,
    ) -> Content {
        Content {
            duration: Some(duration),
            ..Content::new(BubbleKind::Decided, Some(id), lines, mood)
        }
    }
}

impl Engine {
    pub(super) fn compose(&mut self, notice: &Notice, at: Millis) -> Option<Content> {
        let id = named_session(notice.session_id.as_ref());
        if let Some(id) = id
            && find(&self.sessions, id).is_none()
        {
            return None;
        }
        match notice.kind {
            NoticeKind::Permission => self.compose_wait(notice, id?, BubbleKind::Permission, at),
            NoticeKind::Question => self.compose_wait(notice, id?, BubbleKind::Question, at),
            NoticeKind::Failed => self.compose_wait(notice, id?, BubbleKind::Failed, at),
            NoticeKind::Done => self.compose_done(id?),
            NoticeKind::Suspended => self.compose_suspended(id?),
            NoticeKind::Forgotten => self.compose_forgotten(at),
            NoticeKind::Hookup
            | NoticeKind::Say
            | NoticeKind::Test
            | NoticeKind::Hello
            | NoticeKind::Quota
            | NoticeKind::QuotaHigh
            | NoticeKind::Context
            | NoticeKind::ContextHigh
            | NoticeKind::QuotaBack => self.compose_said(notice, id),
        }
    }

    fn compose_wait(
        &mut self,
        notice: &Notice,
        id: &SessionId,
        kind: BubbleKind,
        at: Millis,
    ) -> Option<Content> {
        let session = find(&self.sessions, id)?;
        let of_agent = is_agent_key(&notice.key);
        if !of_agent && (announced(session.state) != Some(notice.kind) || session.seen) {
            return None;
        }
        let requested = session.held_under(&notice.key).map(|request| request.since);
        if notice.kind == NoticeKind::Permission && notice.stage >= 1 && !session.wait_confirmed {
            self.log(Entry::Skipped {
                at,
                kind: Some(notice.kind),
                session: id.clone(),
                why: "unconfirmed wait",
            });
            return None;
        }
        if notice.kind == NoticeKind::Permission
            && let Some(since) = requested
            && let Some((line, decision)) = self.decision(id, &notice.key)
        {
            return Some(Content {
                stage: notice.stage,
                actions: true,
                decision: Some(decision),
                until: Some(since + self.settings.request_wait_ms),
                ..Content::new(
                    BubbleKind::Permission,
                    Some(id),
                    vec![line],
                    attention_mood(notice.stage.saturating_add(1)),
                )
            });
        }
        let session = find(&self.sessions, id)?;
        let stages = reminders(&self.settings.remind, notice.kind).len();
        let stage = usize::try_from(notice.stage).map_or(stages, |stage| stage.min(stages));
        let name = self.name(session);
        let duration = format_duration(at - session.since, &self.format);
        let detail = session.detail.clone();
        let failed = notice.kind == NoticeKind::Failed;
        let mut lines = vec![self.phrase(
            &format!("{}.{stage}", kind.name()),
            &[
                ("name", &name),
                ("duration", &duration),
                ("reason", &detail),
            ],
        )];
        if !failed {
            lines.extend(self.quote(&detail));
        }
        Some(Content {
            stage: notice.stage,
            sticky: notice.stage >= 1 && !failed,
            actions: true,
            ..Content::new(
                kind,
                Some(id),
                lines,
                if failed {
                    Mood::Error
                } else {
                    attention_mood(notice.stage.saturating_add(1))
                },
            )
        })
    }

    fn compose_done(&mut self, id: &SessionId) -> Option<Content> {
        let session = find(&self.sessions, id)?;
        if session.state != SessionState::Done || session.seen {
            return None;
        }
        let mut together: Vec<&Notice> = self
            .notices
            .iter()
            .filter(|other| {
                other.kind == NoticeKind::Done
                    && other
                        .session_id
                        .as_ref()
                        .and_then(|other_id| find(&self.sessions, other_id))
                        .is_some_and(|other_session| other_session.state == SessionState::Done)
            })
            .collect();
        together.sort_by_key(|other| other.sequence);
        if together.len() >= 2 {
            let names: Vec<String> = together
                .iter()
                .filter_map(|other| {
                    other
                        .session_id
                        .as_ref()
                        .and_then(|other_id| find(&self.sessions, other_id))
                })
                .map(|other_session| self.name(other_session))
                .collect();
            let separator = &self.format.list;
            let listed = if names.len() > 3 {
                format!("{}…", names.get(..3).unwrap_or_default().join(separator))
            } else {
                names.join(separator)
            };
            let count = together.len().to_string();
            let merged = together.iter().map(|other| other.key.clone()).collect();
            let line = self.phrase("doneMany", &[("n", &count), ("names", &listed)]);
            return Some(Content {
                merged: Some(merged),
                ..Content::new(BubbleKind::DoneMany, None, vec![line], Mood::Happy)
            });
        }
        let name = self.name(session);
        let background = session.background;
        let detail = session.detail.clone();
        let key = if background > 0 {
            "doneBackground"
        } else {
            "done.0"
        };
        let mut lines = vec![self.phrase(key, &[("name", &name), ("n", &background.to_string())])];
        lines.extend(self.quote(&detail));
        Some(Content {
            actions: true,
            ..Content::new(BubbleKind::Done, Some(id), lines, Mood::Happy)
        })
    }

    fn compose_forgotten(&mut self, at: Millis) -> Option<Content> {
        let mut idle = Vec::new();
        for candidate in &mut self.sessions {
            if candidate
                .forgets_at(&self.settings)
                .is_some_and(|due| at >= due)
            {
                candidate.forgotten_announced = true;
                idle.push(candidate.id.clone());
            }
        }
        if idle.is_empty() {
            return None;
        }
        self.last_forgotten_at = Some(at);
        if let [id] = idle.as_slice() {
            let session = find(&self.sessions, id)?;
            let name = self.name(session);
            let duration = format_duration(at - session.since, &self.format);
            let line = self.phrase("forgotten", &[("name", &name), ("duration", &duration)]);
            return Some(Content::new(
                BubbleKind::Forgotten,
                Some(id),
                vec![line],
                Mood::Calm,
            ));
        }
        let count = idle.len().to_string();
        let duration = format_duration(self.settings.forgotten_ms, &self.format);
        let line = self.phrase("forgottenMany", &[("n", &count), ("duration", &duration)]);
        Some(Content::new(
            BubbleKind::ForgottenMany,
            None,
            vec![line],
            Mood::Calm,
        ))
    }

    fn compose_suspended(&mut self, id: &SessionId) -> Option<Content> {
        let session = find(&self.sessions, id)?;
        if !session.suspended {
            return None;
        }
        let name = self.name(session);
        let line = self.phrase("suspended", &[("name", &name)]);
        Some(Content::new(
            BubbleKind::Suspended,
            Some(id),
            vec![line],
            Mood::Calm,
        ))
    }

    fn compose_said(&mut self, notice: &Notice, id: Option<&SessionId>) -> Option<Content> {
        let phrase = notice.phrase?;
        let name = id
            .and_then(|id| find(&self.sessions, id))
            .map(|session| self.name(session));
        let mut vars: Vec<(&str, &str)> = Vec::with_capacity(notice.vars.len() + 1);
        if let Some(name) = &name {
            vars.push(("name", name));
        }
        vars.extend(
            notice
                .vars
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        );
        let line = self.phrase(phrase.name(), &vars);
        Some(Content {
            choices: self.choices(phrase),
            ..Content::new(phrase, id, vec![line], mood_of(phrase))
        })
    }
}
