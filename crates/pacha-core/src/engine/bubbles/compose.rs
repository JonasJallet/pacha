use super::phrases::{mood_of, reminders};
use crate::engine::{
    BubbleKind, Choice, DecisionCard, Engine, Entry, Mood, Notice, NoticeKind, SessionState,
    announced, attention_mood, find,
};
use crate::js::present;
use crate::time::{Millis, format_duration};

pub(in crate::engine) struct Content {
    pub(super) kind: BubbleKind,
    pub(super) stage: u32,
    pub(super) session_id: Option<String>,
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

impl Content {
    pub(in crate::engine) fn decided(
        id: &str,
        line: String,
        mood: Mood,
        duration: Millis,
    ) -> Content {
        Content {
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
            duration: Some(duration),
        }
    }
}

impl Engine {
    pub(super) fn compose(&mut self, notice: &Notice, at: Millis) -> Option<Content> {
        let id = present(notice.session_id.as_deref());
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
        id: &str,
        kind: BubbleKind,
        at: Millis,
    ) -> Option<Content> {
        let session = find(&self.sessions, id)?;
        if announced(session.state) != Some(notice.kind) || session.seen {
            return None;
        }
        let requested = session.request.as_ref().map(|request| request.since);
        if notice.kind == NoticeKind::Permission && notice.stage >= 1 && !session.wait_confirmed {
            self.log(Entry::Skipped {
                at,
                kind: Some(notice.kind),
                session: id.to_owned(),
                why: "unconfirmed wait",
            });
            return None;
        }
        if notice.kind == NoticeKind::Permission
            && let Some(since) = requested
            && let Some((line, decision)) = self.decision(id)
        {
            return Some(Content {
                kind: BubbleKind::Permission,
                stage: notice.stage,
                session_id: Some(id.to_owned()),
                lines: vec![line],
                mood: attention_mood(notice.stage.saturating_add(1)),
                sticky: false,
                actions: true,
                choices: None,
                merged: None,
                decision: Some(decision),
                until: Some(since + self.settings.request_wait_ms),
                duration: None,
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
            kind,
            stage: notice.stage,
            session_id: Some(id.to_owned()),
            lines,
            mood: if failed {
                Mood::Error
            } else {
                attention_mood(notice.stage.saturating_add(1))
            },
            sticky: notice.stage >= 1 && !failed,
            actions: true,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: None,
        })
    }

    fn compose_done(&mut self, id: &str) -> Option<Content> {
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
                        .as_deref()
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
                        .as_deref()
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
                kind: BubbleKind::DoneMany,
                stage: 0,
                session_id: None,
                lines: vec![line],
                mood: Mood::Happy,
                sticky: false,
                actions: false,
                choices: None,
                merged: Some(merged),
                decision: None,
                until: None,
                duration: None,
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
            kind: BubbleKind::Done,
            stage: 0,
            session_id: Some(id.to_owned()),
            lines,
            mood: Mood::Happy,
            sticky: false,
            actions: true,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: None,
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
            return Some(Content {
                kind: BubbleKind::Forgotten,
                stage: 0,
                session_id: Some(id.clone()),
                lines: vec![line],
                mood: Mood::Calm,
                sticky: false,
                actions: false,
                choices: None,
                merged: None,
                decision: None,
                until: None,
                duration: None,
            });
        }
        let count = idle.len().to_string();
        let duration = format_duration(self.settings.forgotten_ms, &self.format);
        let line = self.phrase("forgottenMany", &[("n", &count), ("duration", &duration)]);
        Some(Content {
            kind: BubbleKind::ForgottenMany,
            stage: 0,
            session_id: None,
            lines: vec![line],
            mood: Mood::Calm,
            sticky: false,
            actions: false,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: None,
        })
    }

    fn compose_suspended(&mut self, id: &str) -> Option<Content> {
        let session = find(&self.sessions, id)?;
        if !session.suspended {
            return None;
        }
        let name = self.name(session);
        let line = self.phrase("suspended", &[("name", &name)]);
        Some(Content {
            kind: BubbleKind::Suspended,
            stage: 0,
            session_id: Some(id.to_owned()),
            lines: vec![line],
            mood: Mood::Calm,
            sticky: false,
            actions: false,
            choices: None,
            merged: None,
            decision: None,
            until: None,
            duration: None,
        })
    }

    fn compose_said(&mut self, notice: &Notice, id: Option<&str>) -> Option<Content> {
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
            kind: phrase,
            stage: 0,
            session_id: id.map(str::to_owned),
            lines: vec![line],
            mood: mood_of(phrase),
            sticky: false,
            actions: false,
            choices: self.choices(phrase),
            merged: None,
            decision: None,
            until: None,
            duration: None,
        })
    }
}
