use super::{
    Badge, BadgeTone, Engine, Mood, Pose, QuotaLine, QuotaReading, QuotaView, Session, SessionLine,
    SessionState, View, attention_mood, waits,
};
use crate::js::round_half_up;
use crate::text::{fill, folder_of};
use crate::time::{Millis, format_duration};

impl Engine {
    pub fn next_deadline(&self) -> Option<Millis> {
        let settings = &self.settings;
        let mut next: Option<Millis> = None;
        let mut consider = |time: Millis| {
            if next.is_none_or(|current| time < current) {
                next = Some(time);
            }
        };
        if let Some(shown) = &self.shown
            && let Some(hide_at) = shown.hide_at
        {
            consider(hide_at);
        }
        if !self.replaying {
            for notice in &self.notices {
                if self.env.quiet && notice.muted {
                    continue;
                }
                if notice.due_at > self.now {
                    consider(notice.due_at);
                } else if self.env.quiet {
                    consider(self.now + Millis(1));
                } else {
                    match &self.shown {
                        Some(shown) => {
                            if let Some(hide_at) = shown.hide_at {
                                consider(hide_at);
                            }
                        }
                        None => consider(
                            self.hidden_at
                                .map_or(self.now, |hidden_at| hidden_at + settings.gap_ms),
                        ),
                    }
                }
            }
        }
        for session in &self.sessions {
            if session.state == SessionState::Done {
                consider(session.since + settings.done_rest_ms);
            }
            if session.state == SessionState::Permission
                && !session.uncertain
                && !session.wait_confirmed
            {
                consider(session.since + settings.stale_ms);
            }
            if let Some(request) = &session.request {
                consider(request.since + settings.request_wait_ms);
            }
            if session.state == SessionState::Idle
                && !session.forgotten_announced
                && session.since + settings.forgotten_ms > self.now
            {
                consider(session.since + settings.forgotten_ms);
            }
        }
        if let Some(back_at) = self.quota_back_at {
            consider(back_at);
        }
        next.map(|time| time.max(self.now + Millis(1)))
    }

    pub fn view(&self, at: Millis) -> View {
        let mut lines = Vec::with_capacity(self.sessions.len());
        let mut urgent: usize = 0;
        let mut info: usize = 0;
        let mut shown_max = 0;
        let mut failed_only = true;
        for session in &self.sessions {
            let attention = waits(session.state) && !session.seen && !session.uncertain;
            let finished = session.state == SessionState::Done && !session.seen;
            if attention {
                urgent += 1;
                shown_max = shown_max.max(session.shown);
                if session.state != SessionState::Failed {
                    failed_only = false;
                }
            } else if finished {
                info += 1;
            }
            let rank = if attention {
                0
            } else if finished {
                1
            } else if session.state == SessionState::Busy {
                2
            } else {
                3
            };
            lines.push(self.line(session, rank, at));
        }
        lines.sort_by(|a, b| {
            a.rank.cmp(&b.rank).then_with(|| {
                if a.rank < 2 {
                    a.since.cmp(&b.since)
                } else {
                    b.since.cmp(&a.since)
                }
            })
        });
        let mood = if self.env.sick {
            Mood::Sick
        } else if urgent > 0 {
            if failed_only {
                Mood::Error
            } else {
                attention_mood(shown_max)
            }
        } else if info > 0 {
            Mood::Happy
        } else {
            Mood::Calm
        };
        let total = urgent + info;
        View {
            sessions: lines,
            badge: (total > 0).then_some(Badge {
                count: total,
                tone: if urgent > 0 {
                    BadgeTone::Urgent
                } else {
                    BadgeTone::Info
                },
            }),
            pose: if self.env.sick || total > 0 {
                Pose::Peek
            } else {
                Pose::Hidden
            },
            mood,
            quota: QuotaView {
                five_hour: self.quota.five_hour.map(|reading| quota_line(reading, at)),
                seven_day: self.quota.seven_day.map(|reading| quota_line(reading, at)),
            },
            quiet: self.env.quiet,
            discreet: self.env.discreet,
            sick: self.env.sick,
        }
    }

    fn line(&self, session: &Session, rank: u8, at: Millis) -> SessionLine {
        SessionLine {
            id: session.id.clone(),
            pid: session.pid,
            name: self.name(session),
            nickname: if self.env.discreet {
                None
            } else {
                self.nicknames.get(&session.id).cloned()
            },
            folder: folder_of(session.cwd.as_deref().unwrap_or_default()),
            state: session.state,
            label: self.label(session),
            since: session.since,
            since_text: format_duration(at - session.since, &self.format),
            seen: session.seen,
            tracked: session.tracked,
            suspended: session.suspended,
            uncertain: session.uncertain,
            detail: if self.env.discreet {
                String::new()
            } else {
                session.detail.clone()
            },
            background: session.background,
            context_pct: session.context_pct.map(round_half_up),
            rank,
        }
    }

    fn label(&self, session: &Session) -> String {
        let state = state_name(session.state);
        let mut label = self.phrases.label(state).unwrap_or(state).to_owned();
        if session.state == SessionState::Busy
            && session.background > 0
            && let Some(template) = self.phrases.label("busyBackground")
        {
            label = fill(template, &[("n", &session.background.to_string())]);
        }
        if session.uncertain {
            label = self.phrases.label("uncertain").map_or(label, str::to_owned);
        }
        if session.suspended {
            self.phrases
                .label("suspended")
                .unwrap_or("suspended")
                .clone_into(&mut label);
        }
        if !session.tracked {
            let untracked = self.phrases.label("untracked").unwrap_or("not tracked");
            label = format!("{label} ({untracked})");
        }
        label
    }
}

fn quota_line(reading: QuotaReading, at: Millis) -> QuotaLine {
    QuotaLine {
        pct: round_half_up(reading.pct),
        resets_at: reading.resets_at,
        stale: reading.resets_at.is_some_and(|resets_at| at > resets_at),
        at: reading.at,
    }
}

fn state_name(state: SessionState) -> &'static str {
    match state {
        SessionState::Busy => "busy",
        SessionState::Permission => "permission",
        SessionState::Question => "question",
        SessionState::Done => "done",
        SessionState::Idle => "idle",
        SessionState::Failed => "failed",
    }
}
