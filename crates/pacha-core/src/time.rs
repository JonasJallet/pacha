use crate::js;
use crate::text::{Format, fill};
use serde::Serialize;
use std::ops::{Add, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Millis(pub i64);

impl Add for Millis {
    type Output = Millis;

    fn add(self, other: Millis) -> Millis {
        Millis(self.0.saturating_add(other.0))
    }
}

impl Sub for Millis {
    type Output = Millis;

    fn sub(self, other: Millis) -> Millis {
        Millis(self.0.saturating_sub(other.0))
    }
}

impl Millis {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the floor is within the bounds of i64 when it is converted"
    )]
    pub fn from_f64(value: f64) -> Millis {
        if value.is_nan() {
            return Millis(0);
        }
        let floor = value.floor();
        if floor >= 9_223_372_036_854_775_807.0 {
            Millis(i64::MAX)
        } else if floor <= -9_223_372_036_854_775_808.0 {
            Millis(i64::MIN)
        } else {
            Millis(floor as i64)
        }
    }

    pub fn to_f64(self) -> f64 {
        js::exact_f64(self.0)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millis_add_and_subtract_without_overflow() {
        assert_eq!(Millis(5) + Millis(7), Millis(12));
        assert_eq!(Millis(5) - Millis(7), Millis(-2));
        assert_eq!(Millis(i64::MAX) + Millis(1), Millis(i64::MAX));
        assert_eq!(Millis(i64::MIN) - Millis(1), Millis(i64::MIN));
    }

    #[test]
    fn millis_from_a_number_floor_and_saturate() {
        assert_eq!(
            Millis::from_f64(1_800_000_000_000.0),
            Millis(1_800_000_000_000)
        );
        assert_eq!(Millis::from_f64(12.9), Millis(12));
        assert_eq!(Millis::from_f64(-0.5), Millis(-1));
        assert_eq!(Millis::from_f64(1e300), Millis(i64::MAX));
        assert_eq!(Millis::from_f64(f64::NEG_INFINITY), Millis(i64::MIN));
        assert_eq!(Millis::from_f64(f64::NAN), Millis(0));
    }

    #[test]
    fn millis_are_written_as_whole_numbers() {
        assert_eq!(
            serde_json::to_string(&Millis(1_800_000_000_000)).unwrap(),
            "1800000000000"
        );
    }
}
