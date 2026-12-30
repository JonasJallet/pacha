mod compose;
mod phrases;

pub(super) use compose::Content;
pub(super) use phrases::attention;

use super::{
    Bubble, BubbleClose, BubbleKind, Command, Effect, Engine, Entry, EnvironmentChange, Notice,
    NoticeData, NoticeKind, Shown, announced, attention_key, find, find_mut, is_agent_key,
    is_attention_key, is_decided_key, waits,
};
use crate::basics::utf16_len;
use crate::ids::SessionId;
use crate::text::visible_again;
use crate::time::Millis;
use compose::named_session;
use phrases::reminders;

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
            let vars = if kind == NoticeKind::Say {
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
            self.release_all();
        }
        if was_discreet != self.env.discreet
            && let Some((key, id)) = self.shown_card()
        {
            self.hide(at);
            self.requeue_card(key, &id, at);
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

    pub(super) fn shown_or_queued(&self, key: &str) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.key == key)
            || self.notices.iter().any(|notice| notice.key == key)
    }

    pub(super) fn shown_card(&self) -> Option<(String, SessionId)> {
        let shown = self.shown.as_ref().filter(|shown| shown.decision)?;
        Some((shown.key.clone(), shown.session_id.clone()?))
    }

    pub(super) fn shows_without_card(&self, id: &SessionId) -> bool {
        self.shown.as_ref().is_some_and(|shown| {
            shown.session_id.as_ref() == Some(id) && is_attention_key(&shown.key) && !shown.decision
        })
    }

    pub(super) fn requeue_card(&mut self, key: String, id: &SessionId, at: Millis) {
        let held = find(&self.sessions, id).and_then(|session| session.held_under(&key));
        if held.is_some() {
            self.add_card(key, id, at, at);
        }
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
            is_attention_key(&notice.key)
                || is_agent_key(&notice.key)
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

    pub(super) fn bubble_closed(&mut self, id: u64, at: Millis) {
        if self.shown.as_ref().is_some_and(|shown| shown.id == id) {
            self.shown = None;
            self.hidden_at = Some(at);
        }
    }

    pub(super) fn pet(&mut self, at: Millis) {
        let Some(shown) = self.shown.as_ref().filter(|shown| !shown.decision) else {
            return;
        };
        if is_attention_key(&shown.key)
            && let Some(id) = shown.session_id.clone()
        {
            self.see(&id, at);
        }
    }

    pub(super) fn hover(&mut self, on: bool, at: Millis) {
        if let Some(shown) = &mut self.shown
            && !is_decided_key(&shown.key)
        {
            shown.hovered = on;
            shown.hide_at = if on {
                None
            } else {
                shown.until.or(shown.duration.map(|duration| at + duration))
            };
        }
    }

    pub(super) fn make_room(&mut self, at: Millis) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let hook_behind = self.notices.iter().any(|notice| {
            notice.due_at <= at
                && notice.key != shown.key
                && notice.priority <= shown.priority
                && notice
                    .session_id
                    .as_ref()
                    .and_then(|id| find(&self.sessions, id))
                    .is_some_and(|session| session.held_under(&notice.key).is_some())
        });
        if hook_behind {
            shown.hovered = false;
            shown.hide_at = shown.closes_at;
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

    pub(super) fn hide_session(&mut self, id: &SessionId, at: Millis) {
        let session = find(&self.sessions, id);
        if self.shown.as_ref().is_some_and(|shown| {
            shown.session_id.as_ref() == Some(id)
                && !(is_agent_key(&shown.key)
                    && session.is_some_and(|session| session.held_under(&shown.key).is_some()))
        }) {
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
            if !is_attention_key(&notice.key) || notice.kind == NoticeKind::Done {
                self.drop_notice(&notice.key);
            }
        }
    }

    pub(super) fn show(&mut self, key: &str, priority: u8, mut content: Content, at: Millis) {
        for line in &mut content.lines {
            *line = visible_again(line);
        }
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
            closes_at: hide_at,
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
            .any(|notice| notice.key == key && attention(notice.kind) && !is_agent_key(key))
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
            .as_ref()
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
                && let Some(session) = named_session(merged.session_id.as_ref())
                    .and_then(|id| find_mut(&mut self.sessions, id))
            {
                session.shown = 1;
            }
            self.drop_notice(&key);
        }
    }
}
