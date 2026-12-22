use std::time::{SystemTime, UNIX_EPOCH};

use pacha_core::time::Millis;

pub fn now() -> Millis {
    epoch_millis(SystemTime::now())
}

pub(crate) fn epoch_millis(time: SystemTime) -> Millis {
    time.duration_since(UNIX_EPOCH)
        .map_or(Millis(0), |elapsed| {
            Millis(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        })
}

pub fn utc_offset(at: Millis) -> i32 {
    crate::platform::utc_offset(at)
}
