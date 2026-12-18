use pacha_core::conductor::{Deadlines, Serial, Timer};
use pacha_core::time::Millis;

struct Clock {
    now: Millis,
    serial: Serial,
    deadlines: Deadlines,
}

fn setup() -> Clock {
    Clock {
        now: Millis(1000),
        serial: Serial::default(),
        deadlines: Deadlines::default(),
    }
}

impl Clock {
    fn set(&mut self, timer: Timer, at: i64) {
        self.deadlines
            .set(timer, Millis(at), self.now, &mut self.serial);
    }

    fn clear(&mut self, timer: &Timer) {
        self.deadlines.clear(timer, self.now, &mut self.serial);
    }

    fn delay(&self) -> Option<Millis> {
        self.deadlines.armed().map(|(at, _)| at - self.now)
    }

    #[expect(
        clippy::expect_used,
        reason = "ringing with no alarm armed is a broken test, as with the fake clock of scheduler.test.js"
    )]
    fn ring(&mut self, act: impl FnMut(&mut Clock, &Timer)) {
        let (at, _) = self.deadlines.armed().expect("an armed alarm");
        self.now = self.now.max(at);
        self.fire(act);
    }

    fn fire(&mut self, mut act: impl FnMut(&mut Clock, &Timer)) {
        let now = self.now;
        for (timer, generation) in self.deadlines.ring() {
            if self.deadlines.take_if_current(&timer, generation, now) {
                act(self, &timer);
            }
        }
        self.deadlines.end_round(now, &mut self.serial);
    }
}

#[test]
fn a_task_arms_a_single_alarm_at_its_deadline() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 1500);
    assert_eq!(clock.deadlines.armed(), Some((Millis(1500), 1)));
    assert_eq!(clock.delay(), Some(Millis(500)));
    assert!(clock.deadlines.has(&Timer::Engine));
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Engine]);
    assert!(!clock.deadlines.has(&Timer::Engine));
    assert_eq!(clock.deadlines.wakeups(), 1);
    assert_eq!(
        clock.deadlines.armed(),
        None,
        "with no deadline left, nothing stays armed"
    );
}

#[test]
fn several_tasks_a_single_alarm_rearmed_for_the_next_one() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Registry, 5000);
    clock.set(Timer::Marker, 2000);
    assert_eq!(clock.deadlines.armed(), Some((Millis(2000), 2)));
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Marker]);
    assert_eq!(clock.deadlines.armed(), Some((Millis(5000), 3)));
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Marker, Timer::Registry]);
    assert_eq!(clock.deadlines.wakeups(), 2);
}

#[test]
fn a_later_task_leaves_the_armed_alarm_alone() {
    let mut clock = setup();
    clock.set(Timer::Marker, 2000);
    clock.set(Timer::Registry, 9000);
    assert_eq!(clock.deadlines.armed(), Some((Millis(2000), 1)));
    assert_eq!(clock.deadlines.arms(), 1, "no alarm rearmed for nothing");
    assert_eq!(clock.deadlines.disarms(), 0);
}

#[test]
fn rescheduling_a_task_replaces_its_deadline() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 2000);
    clock.set(Timer::Engine, 3000);
    assert_eq!(clock.deadlines.armed(), Some((Millis(3000), 2)));
    clock.ring(|clock, timer| calls.push((timer.clone(), clock.now)));
    assert_eq!(calls, [(Timer::Engine, Millis(3000))]);
}

#[test]
fn clearing_the_last_task_disarms_the_alarm() {
    let mut clock = setup();
    clock.set(Timer::Engine, 2000);
    clock.clear(&Timer::Engine);
    assert_eq!(clock.deadlines.armed(), None);
    assert_eq!(clock.deadlines.disarms(), 1);
    assert!(!clock.deadlines.has(&Timer::Engine));
    clock.clear(&Timer::Status("unknown".to_owned()));
    assert_eq!(clock.deadlines.armed(), None);
    assert_eq!(clock.deadlines.arms(), 1);
    assert_eq!(clock.deadlines.disarms(), 1);
}

#[test]
fn a_failing_task_is_reported_the_others_still_run() {
    let mut clock = setup();
    let mut errors = Vec::new();
    let mut calls = Vec::new();
    clock.set(Timer::Config, 1500);
    clock.set(Timer::Retry, 1500);
    clock.ring(|_, timer| match timer {
        Timer::Config => errors.push("boom"),
        other => calls.push(other.clone()),
    });
    assert_eq!(errors, ["boom"]);
    assert_eq!(calls, [Timer::Retry]);
}

#[test]
fn a_task_can_schedule_another_one_while_it_runs() {
    let mut clock = setup();
    let mut calls = Vec::new();
    let mut armed_while_it_runs = None;
    clock.set(Timer::Engine, 1500);
    clock.ring(|clock, timer| {
        calls.push(timer.clone());
        clock.set(Timer::Save, 1800);
        armed_while_it_runs = clock.deadlines.armed();
    });
    assert_eq!(calls, [Timer::Engine]);
    assert_eq!(armed_while_it_runs, Some((Millis(1800), 2)));
    assert_eq!(clock.deadlines.armed(), Some((Millis(1800), 2)));
    assert_eq!(clock.deadlines.arms(), 2);
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Engine, Timer::Save]);
}

#[test]
fn an_alarm_that_rings_too_early_runs_nothing_and_rearms() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 5000);
    clock.now = Millis(4000);
    clock.fire(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, Vec::<Timer>::new());
    assert_eq!(clock.deadlines.wakeups(), 1);
    assert!(clock.deadlines.has(&Timer::Engine));
    assert_eq!(clock.deadlines.armed(), Some((Millis(5000), 2)));
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Engine]);
}

#[test]
fn a_deadline_already_past_is_armed_without_a_negative_delay() {
    let mut clock = setup();
    clock.set(Timer::Engine, 10);
    assert_eq!(clock.delay(), Some(Millis(0)));
    assert_eq!(clock.deadlines.armed(), Some((Millis(1000), 1)));
}

#[test]
fn once_destroyed_it_disarms_everything_and_runs_nothing_more() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 2000);
    clock.deadlines.clear_all();
    assert_eq!(clock.deadlines.armed(), None);
    assert_eq!(clock.deadlines.disarms(), 1);
    assert!(!clock.deadlines.has(&Timer::Engine));
    clock.now = Millis(2000);
    clock.fire(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, Vec::<Timer>::new());
    assert_eq!(clock.deadlines.wakeups(), 1);
    assert_eq!(clock.deadlines.armed(), None);
}

#[test]
fn a_task_cleared_during_the_round_does_not_run() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 1500);
    clock.set(Timer::Save, 1500);
    clock.ring(|clock, timer| {
        calls.push(timer.clone());
        clock.clear(&Timer::Status("unknown".to_owned()));
        clock.clear(&Timer::Save);
    });
    assert_eq!(calls, [Timer::Engine]);
    assert!(!clock.deadlines.has(&Timer::Save));
    assert_eq!(clock.deadlines.armed(), None);
    assert_eq!(clock.deadlines.arms(), 1);
    assert_eq!(clock.deadlines.disarms(), 0);
}

#[test]
fn a_task_set_again_during_the_round_waits_for_the_next_one() {
    let mut clock = setup();
    let mut calls = Vec::new();
    clock.set(Timer::Engine, 1500);
    clock.set(Timer::Save, 1500);
    clock.ring(|clock, timer| {
        calls.push(timer.clone());
        if *timer == Timer::Engine {
            clock.set(Timer::Save, 1500);
        }
    });
    assert_eq!(calls, [Timer::Engine]);
    assert!(clock.deadlines.has(&Timer::Save));
    assert_eq!(clock.deadlines.armed(), Some((Millis(1500), 2)));
    clock.ring(|_, timer| calls.push(timer.clone()));
    assert_eq!(calls, [Timer::Engine, Timer::Save]);
    assert_eq!(clock.deadlines.wakeups(), 2);
}

#[test]
fn the_save_due_with_the_engine_is_not_scheduled_twice() {
    let mut clock = setup();
    let mut calls = Vec::new();
    let mut save_pending = Vec::new();
    clock.set(Timer::Engine, 1500);
    clock.set(Timer::Save, 1500);
    clock.set(Timer::Engine, 1500);
    clock.ring(|clock, timer| {
        calls.push(timer.clone());
        if *timer == Timer::Engine {
            save_pending.push(clock.deadlines.has(&Timer::Save));
            if !clock.deadlines.has(&Timer::Save) {
                clock.set(Timer::Save, clock.now.0 + 2000);
            }
        }
    });
    assert_eq!(save_pending, [true]);
    assert_eq!(calls, [Timer::Engine, Timer::Save]);
    assert!(!clock.deadlines.has(&Timer::Save));
    assert_eq!(clock.deadlines.armed(), None);
    assert_eq!(clock.deadlines.arms(), 1);
}
