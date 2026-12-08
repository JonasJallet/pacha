use super::{
    Bubble, BubbleClose, BubbleKind, Choice, ChoiceAction, Command, DecisionCard, Effect, Engine,
    Entry, EnvironmentChange, Mood, Notice, NoticeData, NoticeKind, SessionState, Shown, announced,
    attention_key, attention_mood, find, find_mut, waits,
};
use crate::js::{present, utf16_len};
use crate::settings::Remind;
use crate::text::{fill, one_line, truncate};
use crate::time::{Millis, format_duration};

const DETAIL_MAX: usize = 90;

const HOOKUP_CHOICES: [(&str, &str, ChoiceAction); 2] = [
    ("hookup", "Connect", ChoiceAction::Hookup),
    ("later", "Later", ChoiceAction::HookupLater),
];

const UPDATE_CHOICES: [(&str, &str, ChoiceAction); 2] = [
    ("update", "Update", ChoiceAction::Hookup),
    ("later", "Later", ChoiceAction::HookupLater),
];

pub(super) struct Content {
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

impl Engine {
    pub fn command(&mut self, command: Command, vars: &[(&str, &str)], at: Millis) {
        if matches!(
            command,
            Command::HookupLater | Command::HookupDone | Command::HookupFailed
        ) {
            self.drop_notice("hookup");
            self.hide_key("hookup", at);
        }
        let settle = self.settings.settle_ms;
        let notice = match command {
            Command::Hookup => Some((
                "hookup",
                NoticeKind::Hookup,
                at + settle,
                BubbleKind::Hookup,
            )),
            Command::HookupUpdate => Some((
                "hookup",
                NoticeKind::Hookup,
                at + settle,
                BubbleKind::HookupUpdate,
            )),
            Command::HookupDone => {
                Some(("say:hookup", NoticeKind::Say, at, BubbleKind::HookupDone))
            }
            Command::HookupFailed => {
                Some(("say:hookup", NoticeKind::Say, at, BubbleKind::HookupFailed))
            }
            Command::Test => Some(("test", NoticeKind::Test, at, BubbleKind::Test)),
            Command::Hello => Some(("hello", NoticeKind::Hello, at + settle, BubbleKind::Hello)),
            Command::Sick => Some(("say:sick", NoticeKind::Say, at, BubbleKind::Sick)),
            Command::HookupLater => None,
        };
        if let Some((key, kind, due_at, phrase)) = notice {
            let vars = if matches!(
                command,
                Command::HookupDone | Command::HookupFailed | Command::Sick
            ) {
                vars.iter()
                    .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                    .collect()
            } else {
                Vec::new()
            };
            let data = NoticeData {
                phrase: Some(phrase),
                vars,
                ..NoticeData::default()
            };
            self.add_notice(key.to_owned(), kind, due_at, at, data);
        }
        self.evaluate(at);
    }

    pub fn set_environment(&mut self, change: &EnvironmentChange, at: Millis) {
        let was_quiet = self.env.quiet;
        let was_discreet = self.env.discreet;
        if let Some(quiet) = change.quiet {
            self.env.quiet = quiet;
        }
        if let Some(discreet) = change.discreet {
            self.env.discreet = discreet;
        }
        if let Some(sick) = change.sick {
            self.env.sick = sick;
        }
        if let Some(close) = change.close {
            self.env.close = close;
        }
        if !was_quiet && self.env.quiet {
            for id in self.ids() {
                self.release(&id);
            }
        }
        if was_discreet != self.env.discreet
            && let Some(shown) = self.shown.as_ref().filter(|shown| shown.decision)
        {
            let id = shown.session_id.clone();
            self.hide(at);
            if let Some(id) = id
                && find(&self.sessions, &id).is_some_and(|session| session.request.is_some())
            {
                let data = NoticeData {
                    session_id: Some(id.clone()),
                    ..NoticeData::default()
                };
                self.add_notice(attention_key(&id), NoticeKind::Permission, at, at, data);
            }
        }
        if was_quiet && !self.env.quiet {
            for notice in &mut self.notices {
                notice.muted = false;
            }
        }
        if (!was_quiet && self.env.quiet) || (!was_discreet && self.env.discreet) {
            self.hide(at);
        }
        self.evaluate(at);
    }

    pub fn begin_replay(&mut self) {
        self.replaying = true;
        self.replay_changed.clear();
    }

    pub fn end_replay(&mut self, at: Millis) {
        self.replaying = false;
        let settle = self.settings.settle_ms;
        for id in std::mem::take(&mut self.replay_changed) {
            if let Some(session) = find(&self.sessions, &id)
                && !session.seen
                && !session.uncertain
                && waits(session.state)
                && session.shown == 0
                && let Some(kind) = announced(session.state)
            {
                let data = NoticeData {
                    session_id: Some(id.clone()),
                    ..NoticeData::default()
                };
                self.add_notice(attention_key(&id), kind, at + settle, at, data);
            }
        }
        self.notices.retain(|notice| {
            notice.key.starts_with("attn:")
                || notice.created_at > at
                || matches!(
                    notice.kind,
                    NoticeKind::Test | NoticeKind::QuotaBack | NoticeKind::Say
                )
        });
        self.evaluate(at);
    }

    pub fn bubble_shown(&self) -> bool {
        self.shown.is_some()
    }

    pub(super) fn bubble_closed(&mut self, at: Millis) {
        if self.shown.take().is_some() {
            self.hidden_at = Some(at);
        }
    }

    pub(super) fn pet(&mut self, at: Millis) {
        let Some(shown) = &self.shown else {
            return;
        };
        if shown.key.starts_with("attn:")
            && let Some(id) = shown.session_id.clone()
        {
            self.mark_seen(&id, at);
        }
    }

    pub(super) fn hover(&mut self, on: bool, at: Millis) {
        if let Some(shown) = &mut self.shown {
            shown.hovered = on;
            shown.hide_at = if on {
                None
            } else {
                shown.until.or(shown.duration.map(|duration| at + duration))
            };
        }
    }

    pub(super) fn hide(&mut self, at: Millis) {
        if let Some(shown) = self.shown.take() {
            self.effects.push(Effect::HideBubble { id: shown.id });
            self.hidden_at = Some(at);
        }
    }

    pub(super) fn hide_key(&mut self, key: &str, at: Millis) {
        if self.shown.as_ref().is_some_and(|shown| shown.key == key) {
            self.hide(at);
        }
    }

    pub(super) fn hide_session(&mut self, id: &str, at: Millis) {
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.session_id.as_deref() == Some(id))
        {
            self.hide(at);
        }
    }

    pub(super) fn pick(&mut self, at: Millis) {
        if self.replaying {
            return;
        }
        let mut due: Vec<Notice> = self
            .notices
            .iter()
            .filter(|notice| notice.due_at <= at)
            .cloned()
            .collect();
        if due.is_empty() {
            return;
        }
        if self.env.quiet {
            self.mute(&due, at);
            return;
        }
        due.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then(a.created_at.cmp(&b.created_at))
                .then(a.sequence.cmp(&b.sequence))
        });
        if self.shown.as_ref().is_some_and(|shown| shown.decision) {
            return;
        }
        if let Some(shown) = &self.shown {
            let yields = shown.hide_at.is_none() && !shown.hovered;
            let outranked = due
                .first()
                .is_some_and(|best| attention(best.kind) && best.priority > shown.priority);
            if !yields && !outranked {
                return;
            }
            self.hide(at);
        } else if self
            .hidden_at
            .is_some_and(|hidden_at| at < hidden_at + self.settings.gap_ms)
        {
            return;
        }
        for notice in &due {
            if let Some(content) = self.compose(notice, at) {
                self.show(&notice.key, notice.priority, content, at);
                return;
            }
            self.drop_notice(&notice.key);
        }
    }

    fn mute(&mut self, due: &[Notice], at: Millis) {
        for notice in due {
            if !notice.muted {
                if let Some(slot) = self.notices.iter_mut().find(|slot| slot.key == notice.key) {
                    slot.muted = true;
                }
                self.counters.bubbles_muted = self.counters.bubbles_muted.saturating_add(1);
                self.log(Entry::Muted {
                    at,
                    kind: notice.kind,
                    session: notice.session_id.clone(),
                    why: "quiet mode",
                });
            }
            if !notice.key.starts_with("attn:") || notice.kind == NoticeKind::Done {
                self.drop_notice(&notice.key);
            }
        }
    }

    fn compose(&mut self, notice: &Notice, at: Millis) -> Option<Content> {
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
            && let Some((line, decision)) = self.decision(id)
        {
            let since = find(&self.sessions, id)?.request.as_ref()?.since;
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
            &format!("{}.{stage}", phrase_key(kind)),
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
        let forgotten_ms = self.settings.forgotten_ms;
        let mut idle = Vec::new();
        for candidate in &mut self.sessions {
            if candidate.state == SessionState::Idle
                && !candidate.forgotten_announced
                && at >= candidate.since + forgotten_ms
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
        let duration = format_duration(forgotten_ms, &self.format);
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
        let line = self.phrase(phrase_key(phrase), &vars);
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

    pub(super) fn show(&mut self, key: &str, priority: u8, content: Content, at: Millis) {
        let duration = self.duration(&content);
        let hide_at = content.until.or(duration.map(|duration| at + duration));
        let decision = content.decision.is_some();
        self.bubble_id = self.bubble_id.saturating_add(1);
        let id = self.bubble_id;
        self.effects.push(Effect::Bubble(Bubble {
            id,
            kind: content.kind,
            session_id: content.session_id.clone(),
            stage: content.stage,
            lines: content.lines,
            mood: content.mood,
            sticky: content.sticky,
            actions: content.actions,
            hide_at,
            choices: content.choices,
            decision: content.decision,
        }));
        self.shown = Some(Shown {
            id,
            key: key.to_owned(),
            session_id: content.session_id.clone(),
            priority,
            hide_at,
            duration,
            hovered: false,
            decision,
            until: content.until,
        });
        self.counters.bubbles_shown = self.counters.bubbles_shown.saturating_add(1);
        self.log(Entry::Bubble {
            at,
            kind: content.kind,
            session: content.session_id,
            stage: content.stage,
        });
        if self
            .notices
            .iter()
            .any(|notice| notice.key == key && attention(notice.kind))
        {
            self.remind_later(key, at);
        } else {
            self.retire(content.merged.unwrap_or_else(|| vec![key.to_owned()]));
        }
    }

    fn duration(&self, content: &Content) -> Option<Millis> {
        if let Some(duration) = content.duration {
            return Some(duration);
        }
        let settings = &self.settings;
        match self.env.close {
            BubbleClose::Never => None,
            BubbleClose::After(close) => Some(close),
            BubbleClose::Auto if content.sticky => Some(settings.sticky_max_ms),
            BubbleClose::Auto => {
                let length = i64::try_from(utf16_len(&content.lines.join(" "))).unwrap_or(i64::MAX);
                Some(settings.bubble_max_ms.min(
                    settings.bubble_ms
                        + Millis(settings.bubble_ms_per_char.0.saturating_mul(length)),
                ))
            }
        }
    }

    fn remind_later(&mut self, key: &str, at: Millis) {
        let Some(notice) = self.notices.iter_mut().find(|notice| notice.key == key) else {
            return;
        };
        let Some(session) = notice
            .session_id
            .as_deref()
            .and_then(|id| find_mut(&mut self.sessions, id))
        else {
            return;
        };
        session.shown = notice.stage.saturating_add(1);
        let delays = reminders(&self.settings.remind, notice.kind);
        let stage = usize::try_from(notice.stage).ok();
        let Some(&delay) = stage.and_then(|stage| delays.get(stage)) else {
            self.drop_notice(key);
            return;
        };
        let previous = stage
            .and_then(|stage| stage.checked_sub(1))
            .and_then(|before| delays.get(before))
            .copied()
            .unwrap_or_default();
        notice.due_at = (session.since + delay).max(at + (delay - previous));
        notice.stage = notice.stage.saturating_add(1);
        notice.created_at = at;
    }

    fn retire(&mut self, keys: Vec<String>) {
        for key in keys {
            if let Some(merged) = self.notices.iter().find(|notice| notice.key == key)
                && merged.kind == NoticeKind::Done
                && let Some(session) = present(merged.session_id.as_deref())
                    .and_then(|id| find_mut(&mut self.sessions, id))
            {
                session.shown = 1;
            }
            self.drop_notice(&key);
        }
    }

    pub(super) fn phrase(&mut self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut key = key.to_owned();
        let variants = loop {
            let found = self
                .phrases
                .texts(&self.settings.tone, &key)
                .or_else(|| self.phrases.texts("sober", &key));
            if found.is_some() {
                break found;
            }
            match staged(&key) {
                Some((base, stage)) if stage > 0 => key = format!("{base}.{}", stage - 1),
                _ => break None,
            }
        };
        let turns = self.phrase_turns.entry(key.clone()).or_insert(0);
        let turn = *turns;
        *turns = turn.saturating_add(1);
        let template = variants
            .and_then(|texts| {
                turn.checked_rem(texts.len())
                    .and_then(|index| texts.get(index))
            })
            .map_or(key.as_str(), String::as_str);
        fill(template, vars)
    }

    fn quote(&self, detail: &str) -> Vec<String> {
        let clean = one_line(detail);
        if clean.is_empty() || self.env.discreet {
            return Vec::new();
        }
        let (open, close) = &self.format.quote;
        vec![format!("{open}{}{close}", truncate(&clean, DETAIL_MAX))]
    }

    fn choices(&self, phrase: BubbleKind) -> Option<Vec<Choice>> {
        let offered = match phrase {
            BubbleKind::Hookup => HOOKUP_CHOICES,
            BubbleKind::HookupUpdate => UPDATE_CHOICES,
            _ => return None,
        };
        Some(
            offered
                .into_iter()
                .map(|(key, label, action)| Choice {
                    label: present(self.phrases.button(key))
                        .unwrap_or(label)
                        .to_owned(),
                    action,
                })
                .collect(),
        )
    }
}

fn attention(kind: NoticeKind) -> bool {
    matches!(
        kind,
        NoticeKind::Permission | NoticeKind::Question | NoticeKind::Failed
    )
}

fn reminders(remind: &Remind, kind: NoticeKind) -> &[Millis] {
    match kind {
        NoticeKind::Permission => &remind.permission,
        NoticeKind::Question => &remind.question,
        NoticeKind::Failed => &remind.failed,
        _ => &[],
    }
}

fn staged(key: &str) -> Option<(&str, u64)> {
    let (base, digits) = key.rsplit_once('.')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((base, digits.parse().ok()?))
}

fn mood_of(phrase: BubbleKind) -> Mood {
    match phrase {
        BubbleKind::Failed | BubbleKind::HookupFailed => Mood::Error,
        BubbleKind::Done
        | BubbleKind::DoneMany
        | BubbleKind::QuotaBack
        | BubbleKind::Test
        | BubbleKind::HookupDone => Mood::Happy,
        BubbleKind::Quota5h
        | BubbleKind::Quota5hHigh
        | BubbleKind::Quota7d
        | BubbleKind::Quota7dHigh => Mood::Quota,
        BubbleKind::Context | BubbleKind::ContextHigh => Mood::Context,
        BubbleKind::Sick => Mood::Sick,
        BubbleKind::Permission
        | BubbleKind::Question
        | BubbleKind::Forgotten
        | BubbleKind::ForgottenMany
        | BubbleKind::Suspended
        | BubbleKind::Decided
        | BubbleKind::Hookup
        | BubbleKind::HookupUpdate
        | BubbleKind::Hello => Mood::Calm,
    }
}

fn phrase_key(kind: BubbleKind) -> &'static str {
    match kind {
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
