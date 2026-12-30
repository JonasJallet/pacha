use super::SMOOTH;

const EARLY: f64 = 0.002;

#[derive(Debug, Default)]
pub(super) struct Tempo {
    due: f64,
}

impl Tempo {
    pub(super) fn next(&mut self, at: f64, wait: f64) -> f64 {
        let late = at - self.due;
        self.due = if late < -EARLY {
            self.due.min(at + wait)
        } else {
            self.due + (late.max(0.0) / SMOOTH).floor() * SMOOTH + wait
        };
        self.due
    }
}
