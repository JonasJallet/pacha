use std::fs::{File, TryLockError};
use std::time::{Duration, SystemTime};

use crate::error::DeskError;
use crate::paths::Paths;

pub const LOCK: &str = "pacha.lock";
const LOCK_TRIES: usize = 10;
const LOCK_PAUSE: Duration = Duration::from_millis(30);
const COARSEST_TICK: Duration = Duration::from_secs(2);

pub fn told_apart(before: SystemTime, after: SystemTime) -> Option<SystemTime> {
    if before != after {
        return None;
    }
    after.checked_add(COARSEST_TICK)
}

impl Paths {
    pub fn running(&self) -> bool {
        self.cat().is_some()
    }

    pub fn cat(&self) -> Option<SystemTime> {
        let lock = File::open(self.state.join(LOCK)).ok()?;
        match lock.try_lock_shared() {
            Err(TryLockError::WouldBlock) => lock.metadata().ok()?.modified().ok(),
            _ => None,
        }
    }

    pub fn take(&self) -> Result<File, DeskError> {
        std::fs::create_dir_all(&self.state)
            .map_err(|error| DeskError::file(&self.state, error))?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.state.join(LOCK))?;
        let mut tries = 0;
        while lock.try_lock().is_err() {
            if tries == LOCK_TRIES {
                return Err(DeskError::AlreadyRunning);
            }
            tries += 1;
            std::thread::sleep(LOCK_PAUSE);
        }
        let date = || lock.metadata().and_then(|lock| lock.modified());
        let before = date();
        let _ = lock.set_modified(SystemTime::now());
        if let (Ok(before), Ok(after)) = (before, date())
            && let Some(later) = told_apart(before, after)
        {
            let _ = lock.set_modified(later);
        }
        Ok(lock)
    }
}
