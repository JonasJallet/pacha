mod lifetime;
mod memory;
mod modes;
mod reminders;
mod showing;

use crate::engine::{record, stamp};
use pacha_core::reader::RegistryEntry;
use pacha_core::time::Millis;

pub(super) fn busy(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some("busy".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(session_id, pid)
    }
}

pub(super) fn waiting(session_id: &str, pid: u64, at: Millis) -> RegistryEntry {
    RegistryEntry {
        status: Some("waiting".to_owned()),
        waiting_for: Some("dialog open".to_owned()),
        status_updated_at: Some(stamp(at)),
        ..record(session_id, pid)
    }
}
