use super::{
    BubbleKind, Engine, NoticeData, NoticeKind, QuotaReading, QuotaReadings, context_key, find_mut,
};
use crate::basics::{number_to_string, present, round_half_up};
use crate::ids::SessionId;
use crate::reader::{Limit, Status};
use crate::settings::QuotaSteps;
use crate::text::one_line;
use crate::time::{Millis, format_clock};

const SAME_WINDOW: Millis = Millis(600_000);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    FiveHour,
    SevenDay,
}

impl Window {
    fn parts<'a>(
        self,
        steps: &'a QuotaSteps,
        readings: &'a mut QuotaReadings,
    ) -> (&'static str, &'a [f64], &'a mut Option<QuotaReading>) {
        match self {
            Window::FiveHour => ("quota:fiveHour", &steps.five_hour, &mut readings.five_hour),
            Window::SevenDay => ("quota:sevenDay", &steps.seven_day, &mut readings.seven_day),
        }
    }
}

impl Engine {
    pub fn status_info(
        &mut self,
        info: Option<&Status>,
        utc_offset: &dyn Fn(Millis) -> i32,
        at: Millis,
    ) {
        let Some(info) = info else {
            return;
        };
        let id = &info.session_id;
        if let Some(session) = find_mut(&mut self.sessions, id) {
            if let Some(name) = present(info.session_name.as_deref()) {
                session.title = Some(one_line(name));
            }
            if let Some(cost) = info.cost {
                session.cost = Some(cost);
            }
            if let Some(pct) = info.context_pct {
                self.context(id, pct, at);
            }
        }
        self.merge_quota(Window::FiveHour, info.five_hour.as_ref(), utc_offset, at);
        self.merge_quota(Window::SevenDay, info.seven_day.as_ref(), utc_offset, at);
        self.evaluate(at);
    }

    pub(super) fn schedule_quota_back(&mut self, at: Millis) {
        let Some(resets_at) = self.quota.five_hour.and_then(|reading| reading.resets_at) else {
            return;
        };
        if resets_at <= at || self.quota_back_done_for == Some(resets_at) {
            return;
        }
        self.quota_back_at = Some(resets_at);
        self.quota_back_wanted = false;
    }

    pub(super) fn quota_back(&mut self, at: Millis) {
        let Some(back_at) = self.quota_back_at else {
            return;
        };
        if at < back_at {
            return;
        }
        self.quota_back_done_for = Some(back_at);
        self.quota_back_at = None;
        let blocked = self.quota.seven_day.is_some_and(|week| {
            week.pct >= 100.0 && week.resets_at.is_some_and(|resets_at| resets_at > at)
        });
        if !blocked {
            let data = NoticeData {
                phrase: Some(BubbleKind::QuotaBack),
                ..NoticeData::default()
            };
            self.add_notice("quotaBack".to_owned(), NoticeKind::QuotaBack, at, at, data);
        }
    }

    fn context(&mut self, id: &SessionId, pct: f64, at: Millis) {
        let step = highest_step(&self.settings.context_steps, pct);
        let high = self.settings.context_high;
        let settle = self.settings.settle_ms;
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        let mut crossed = false;
        if session.context_pct.is_none() {
            session.context_step = step;
        } else if step > session.context_step {
            session.context_step = step;
            crossed = true;
        } else if step < session.context_step {
            session.context_step = step;
        }
        session.context_pct = Some(pct);
        if crossed {
            let (kind, phrase) = if pct >= high {
                (NoticeKind::ContextHigh, BubbleKind::ContextHigh)
            } else {
                (NoticeKind::Context, BubbleKind::Context)
            };
            let data = NoticeData {
                session_id: Some(id.clone()),
                phrase: Some(phrase),
                vars: vec![("pct".to_owned(), rounded(pct))],
                ..NoticeData::default()
            };
            self.add_notice(context_key(id), kind, at + settle, at, data);
        }
    }

    fn merge_quota(
        &mut self,
        window: Window,
        reading: Option<&Limit>,
        utc_offset: &dyn Fn(Millis) -> i32,
        at: Millis,
    ) {
        let Some(reading) = reading else {
            return;
        };
        let (key, steps, slot) = window.parts(&self.settings.quota_steps, &mut self.quota);
        let step = highest_step(steps, reading.pct);
        let resets_at = reading.resets_at.map(Millis::from_f64);
        let fresh = QuotaReading {
            pct: reading.pct,
            resets_at,
            at,
            step,
        };
        let Some(current) = slot else {
            *slot = Some(fresh);
            self.after_merge(window, at);
            return;
        };
        match (resets_at, current.resets_at) {
            (Some(new), Some(old)) if new > old + SAME_WINDOW => *current = fresh,
            (Some(new), Some(old)) if new < old - SAME_WINDOW => return,
            _ if reading.pct > current.pct => {
                current.pct = reading.pct;
                current.at = at;
                if current.resets_at.is_none() {
                    current.resets_at = resets_at;
                }
                if step > current.step {
                    current.step = step;
                    let time = current.resets_at.map_or_else(
                        || "?".to_owned(),
                        |back| format_clock(back, utc_offset(back)),
                    );
                    self.announce_quota(window, key, reading.pct, time, at);
                }
            }
            _ => {}
        }
        self.after_merge(window, at);
    }

    fn announce_quota(&mut self, window: Window, key: &str, pct: f64, time: String, at: Millis) {
        let high = pct >= self.settings.quota_high;
        let phrase = match (window, high) {
            (Window::FiveHour, false) => BubbleKind::Quota5h,
            (Window::FiveHour, true) => BubbleKind::Quota5hHigh,
            (Window::SevenDay, false) => BubbleKind::Quota7d,
            (Window::SevenDay, true) => BubbleKind::Quota7dHigh,
        };
        let kind = if high {
            NoticeKind::QuotaHigh
        } else {
            NoticeKind::Quota
        };
        let data = NoticeData {
            phrase: Some(phrase),
            vars: vec![("pct".to_owned(), rounded(pct)), ("time".to_owned(), time)],
            ..NoticeData::default()
        };
        self.add_notice(key.to_owned(), kind, at + self.settings.settle_ms, at, data);
    }

    fn after_merge(&mut self, window: Window, at: Millis) {
        let high = self
            .quota
            .five_hour
            .is_some_and(|reading| reading.pct >= self.settings.quota_high);
        if window == Window::FiveHour && (high || self.quota_back_wanted) {
            self.schedule_quota_back(at);
        }
    }
}

fn highest_step(steps: &[f64], pct: f64) -> f64 {
    let mut reached = 0.0;
    for &step in steps {
        if pct >= step && step > reached {
            reached = step;
        }
    }
    reached
}

fn rounded(pct: f64) -> String {
    number_to_string(round_half_up(pct))
}
