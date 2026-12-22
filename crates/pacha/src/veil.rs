pub(crate) const SETTLE: u32 = 1;
pub(crate) const LIMIT: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Veil {
    pub size: (f32, f32),
    settled: u32,
    since: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    Hidden,
    Lifted,
    Gave,
}

impl Veil {
    pub(crate) fn new(size: (f32, f32), at: f64) -> Veil {
        Veil {
            size,
            settled: 0,
            since: at,
        }
    }

    pub(crate) fn retarget(&mut self, size: (f32, f32)) -> bool {
        if size == self.size {
            return false;
        }
        self.size = size;
        self.settled = 0;
        true
    }

    pub(crate) fn after(&mut self, in_place: bool, at: f64) -> After {
        if in_place && at > self.since {
            if self.settled >= SETTLE {
                return After::Lifted;
            }
            self.settled += 1;
        } else {
            self.settled = 0;
        }
        if at - self.since >= LIMIT {
            return After::Gave;
        }
        After::Hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG: (f32, f32) = (2304.0, 768.0);
    const SMALL: (f32, f32) = (167.0, 173.0);

    #[test]
    fn the_cat_comes_back_one_frame_after_the_window_is_in_place() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(false, 0.016), After::Hidden, "not in place yet");
        assert_eq!(
            veil.after(true, 0.033),
            After::Hidden,
            "in place: one more empty frame"
        );
        assert_eq!(veil.after(true, 0.050), After::Lifted);
    }

    #[test]
    fn the_frame_where_the_veil_drops_is_already_empty() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(true, 0.0), After::Hidden);
    }

    #[test]
    fn a_window_still_moving_restarts_the_wait() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        assert_eq!(veil.after(true, 0.016), After::Hidden);
        assert_eq!(veil.after(false, 0.033), After::Hidden, "it moved again");
        assert_eq!(veil.after(true, 0.050), After::Hidden);
        assert_eq!(veil.after(true, 0.066), After::Lifted);
    }

    #[test]
    fn another_size_under_the_veil_restarts_the_wait() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        veil.after(true, 0.016);
        assert!(veil.retarget(SMALL), "another size: to be sent");
        assert_eq!(
            veil.after(true, 0.033),
            After::Hidden,
            "in place: an empty frame again"
        );
        assert_eq!(veil.after(true, 0.050), After::Lifted);
        assert_eq!(veil.size, SMALL);
    }

    #[test]
    fn the_same_size_asked_again_changes_nothing() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        assert!(!veil.retarget(BIG));
    }

    #[test]
    fn the_veil_lifts_after_the_delay_if_the_system_does_not_follow() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(false, LIMIT - 0.01), After::Hidden);
        assert_eq!(veil.after(false, LIMIT), After::Gave);
    }
}
