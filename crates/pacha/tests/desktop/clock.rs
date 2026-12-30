use std::thread::sleep;
use std::time::{Duration, Instant};

pub(crate) fn pause(milliseconds: u64) {
    sleep(Duration::from_millis(milliseconds));
}

pub(crate) fn wait(milliseconds: u64, mut is_done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_millis(milliseconds);
    loop {
        if is_done() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        pause(30);
    }
}

pub(crate) fn need(milliseconds: u64, what: &str, is_done: impl FnMut() -> bool) {
    assert!(wait(milliseconds, is_done), "timed out: {what}");
}
