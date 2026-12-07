use crate::text::{Format, fill};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Millis(pub i64);

pub fn format_duration(duration: Millis, format: &Format) -> String {
    let minutes = duration.0.max(0) / 60_000;
    if minutes < 1 {
        return format.now.clone();
    }
    if minutes < 60 {
        return fill(&format.minutes, &[("m", &minutes.to_string())]);
    }
    let hours = minutes / 60;
    if hours < 24 {
        let mm = format!("{:02}", minutes % 60);
        return fill(&format.hours, &[("h", &hours.to_string()), ("mm", &mm)]);
    }
    let days = hours / 24;
    if days < 2 {
        return fill(
            &format.day_hours,
            &[("d", &days.to_string()), ("h", &(hours % 24).to_string())],
        );
    }
    fill(&format.days, &[("d", &days.to_string())])
}

pub fn format_clock(at: Millis, offset_minutes: i32) -> String {
    let local =
        at.0.saturating_add(i64::from(offset_minutes).saturating_mul(60_000));
    let minute_of_day = local.div_euclid(60_000).rem_euclid(1440);
    format!("{:02}:{:02}", minute_of_day / 60, minute_of_day % 60)
}
