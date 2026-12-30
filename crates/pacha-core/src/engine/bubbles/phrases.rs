use crate::basics::present;
use crate::engine::{BubbleKind, Choice, ChoiceAction, Engine, Mood, NoticeKind};
use crate::settings::Remind;
use crate::text::{fill, one_line, truncate, visible_again};
use crate::time::Millis;

const DETAIL_MAX: usize = 90;

const HOOKUP_CHOICES: [(&str, &str, ChoiceAction); 2] = [
    ("hookup", "Connect", ChoiceAction::Hookup),
    ("later", "Later", ChoiceAction::HookupLater),
];

const UPDATE_CHOICES: [(&str, &str, ChoiceAction); 2] = [
    ("update", "Update", ChoiceAction::Hookup),
    ("later", "Later", ChoiceAction::HookupLater),
];

impl Engine {
    pub(in crate::engine) fn phrase(&mut self, key: &str, vars: &[(&str, &str)]) -> String {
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

    pub(super) fn quote(&self, detail: &str) -> Vec<String> {
        let clean = one_line(&visible_again(detail));
        if clean.is_empty() || self.env.discreet {
            return Vec::new();
        }
        let (open, close) = &self.format.quote;
        vec![format!("{open}{}{close}", truncate(&clean, DETAIL_MAX))]
    }

    pub(super) fn choices(&self, phrase: BubbleKind) -> Option<Vec<Choice>> {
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

pub(in crate::engine) fn attention(kind: NoticeKind) -> bool {
    matches!(
        kind,
        NoticeKind::Permission | NoticeKind::Question | NoticeKind::Failed
    )
}

pub(super) fn reminders(remind: &Remind, kind: NoticeKind) -> &[Millis] {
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

pub(super) fn mood_of(phrase: BubbleKind) -> Mood {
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
