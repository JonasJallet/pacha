use std::fs::{File, TryLockError};
use std::path::Path;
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

pub fn held(tried: &Result<(), TryLockError>) -> bool {
    matches!(tried, Err(TryLockError::WouldBlock))
}

pub fn insist(
    path: &Path,
    mut attempt: impl FnMut() -> Result<(), TryLockError>,
) -> Result<(), DeskError> {
    let mut tried = attempt();
    for _ in 0..LOCK_TRIES {
        if !held(&tried) {
            break;
        }
        std::thread::sleep(LOCK_PAUSE);
        tried = attempt();
    }
    tried.map_err(|refused| match refused {
        TryLockError::WouldBlock => DeskError::AlreadyRunning,
        TryLockError::Error(error) => DeskError::file(path, error),
    })
}

impl Paths {
    pub fn running(&self) -> bool {
        self.cat().is_some()
    }

    pub fn cat(&self) -> Option<SystemTime> {
        let lock = File::open(self.state.join(LOCK)).ok()?;
        if !held(&lock.try_lock_shared()) {
            return None;
        }
        lock.metadata().ok()?.modified().ok()
    }

    fn lock(&self) -> Result<File, DeskError> {
        let path = self.state.join(LOCK);
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|error| DeskError::file(&path, error))
    }

    pub fn unwritable(&self) -> Option<DeskError> {
        if !self.state.is_dir() {
            return None;
        }
        self.lock().err()
    }

    pub fn take(&self) -> Result<File, DeskError> {
        std::fs::create_dir_all(&self.state)
            .map_err(|error| DeskError::file(&self.state, error))?;
        let lock = self.lock()?;
        insist(&self.state.join(LOCK), || lock.try_lock())?;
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
