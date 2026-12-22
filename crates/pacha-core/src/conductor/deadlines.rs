use crate::ids::SessionId;
use crate::time::Millis;

const CLOSE: Millis = Millis(20);
const TOLERATED: u32 = 20;
const SLOWED: Millis = Millis(5000);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Timer {
    Engine,
    Save,
    Marker,
    Registry,
    Config,
    Retry,
    Status(SessionId),
}

#[derive(Debug, Default)]
pub struct Serial(u64);

impl Serial {
    pub(crate) fn fresh(&mut self) -> u64 {
        self.0 = self.0.saturating_add(1);
        self.0
    }
}

#[derive(Debug, Default)]
pub struct Spin(u32);

impl Spin {
    pub fn next(&mut self, next: Millis, time: Millis) -> bool {
        self.0 = if next - time < CLOSE {
            self.0.saturating_add(1)
        } else {
            0
        };
        self.0 == TOLERATED + 1
    }

    pub fn deadline(&self, next: Millis, time: Millis) -> Millis {
        if self.0 > TOLERATED {
            time + SLOWED
        } else {
            next
        }
    }
}

#[derive(Debug)]
struct Task {
    timer: Timer,
    at: Millis,
    generation: u64,
}

#[derive(Debug, Default)]
pub struct Deadlines {
    tasks: Vec<Task>,
    alarm: Option<(Millis, u64)>,
    armed_for: Option<Millis>,
    generations: u64,
    arms: u64,
    disarms: u64,
    wakeups: u64,
}

impl Deadlines {
    pub fn set(&mut self, timer: Timer, at: Millis, now: Millis, serial: &mut Serial) {
        self.generations = self.generations.saturating_add(1);
        let generation = self.generations;
        match self.tasks.iter_mut().find(|task| task.timer == timer) {
            Some(task) => {
                task.at = at;
                task.generation = generation;
            }
            None => self.tasks.push(Task {
                timer,
                at,
                generation,
            }),
        }
        self.arm(now, serial);
    }

    pub fn clear(&mut self, timer: &Timer, now: Millis, serial: &mut Serial) {
        if self.remove(timer) {
            self.arm(now, serial);
        }
    }

    pub fn has(&self, timer: &Timer) -> bool {
        self.tasks.iter().any(|task| task.timer == *timer)
    }

    pub fn armed(&self) -> Option<(Millis, u64)> {
        self.alarm
    }

    pub fn arms(&self) -> u64 {
        self.arms
    }

    pub fn disarms(&self) -> u64 {
        self.disarms
    }

    pub fn wakeups(&self) -> u64 {
        self.wakeups
    }

    pub fn ring(&mut self) -> Vec<(Timer, u64)> {
        self.alarm = None;
        self.armed_for = None;
        self.wakeups = self.wakeups.saturating_add(1);
        self.tasks
            .iter()
            .map(|task| (task.timer.clone(), task.generation))
            .collect()
    }

    pub fn take_if_current(&mut self, timer: &Timer, generation: u64, now: Millis) -> bool {
        let current = self
            .tasks
            .iter()
            .any(|task| task.timer == *timer && task.generation == generation && task.at <= now);
        if current {
            self.remove(timer);
        }
        current
    }

    pub fn end_round(&mut self, now: Millis, serial: &mut Serial) {
        self.arm(now, serial);
    }

    pub fn clear_all(&mut self) {
        self.disarm();
        self.armed_for = None;
        self.tasks.clear();
    }

    fn remove(&mut self, timer: &Timer) -> bool {
        let before = self.tasks.len();
        self.tasks.retain(|task| task.timer != *timer);
        self.tasks.len() != before
    }

    fn disarm(&mut self) {
        if self.alarm.take().is_some() {
            self.disarms = self.disarms.saturating_add(1);
        }
    }

    fn arm(&mut self, now: Millis, serial: &mut Serial) {
        let earliest = self.tasks.iter().map(|task| task.at).min();
        if self.alarm.is_some() && earliest == self.armed_for {
            return;
        }
        self.disarm();
        self.armed_for = earliest;
        if let Some(earliest) = earliest {
            self.alarm = Some((earliest.max(now), serial.fresh()));
            self.arms = self.arms.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: Millis = Millis(1);
    const FIVE_SECONDS: Millis = Millis(5000);

    fn pumped(spin: &mut Spin, next: Millis, time: Millis) -> (Millis, bool) {
        let slowed = spin.next(next, time);
        (spin.deadline(next, time), slowed)
    }

    #[test]
    fn an_engine_that_keeps_asking_to_run_again_is_slowed_down() {
        let mut spin = Spin::default();
        let mut time = Millis(1_800_000_000_000);
        for _ in 0..20 {
            assert_eq!(pumped(&mut spin, time + NEAR, time), (time + NEAR, false));
            assert_eq!(spin.deadline(time + NEAR, time), time + NEAR);
            time = time + NEAR;
        }
        assert_eq!(
            pumped(&mut spin, time + NEAR, time),
            (time + FIVE_SECONDS, true),
            "twenty close wakeups are tolerated"
        );
        assert_eq!(spin.deadline(time + NEAR, time), time + FIVE_SECONDS);
        time = time + FIVE_SECONDS;
        assert_eq!(
            pumped(&mut spin, time + NEAR, time),
            (time + FIVE_SECONDS, false),
            "then the engine is not woken again before five seconds"
        );
        assert_eq!(
            pumped(&mut spin, time + Millis(19), time),
            (time + FIVE_SECONDS, false)
        );
        assert_eq!(
            pumped(&mut spin, time + Millis(20), time),
            (time + Millis(20), false),
            "a deadline twenty ms ahead starts the count again"
        );
        for _ in 0..20 {
            assert_eq!(pumped(&mut spin, time + NEAR, time), (time + NEAR, false));
        }
        assert_eq!(
            pumped(&mut spin, time - Millis(3), time),
            (time + FIVE_SECONDS, true),
            "a deadline already past is close too"
        );
        assert_eq!(
            pumped(&mut spin, time + Millis(100), time),
            (time + Millis(100), false),
            "the pump of a fifth error can start the count again"
        );
        assert_eq!(spin.deadline(time + NEAR, time), time + NEAR);
    }
}
