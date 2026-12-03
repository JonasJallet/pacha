use std::io::Read;

use pacha_lib::desk::{Paths, write_text};

const MAX_CHARS: usize = 250_000;
const MAX_PENDING: usize = 300;

pub fn run(paths: &Paths) {
    let events = paths.runtime.join("events");
    if !events.is_dir() {
        return;
    }
    if !paths.volatile && !paths.running() {
        return;
    }
    let pending = std::fs::read_dir(&events)
        .map(|entries| entries.flatten().filter(|entry| entry.file_name().to_string_lossy().ends_with(".json")).count())
        .unwrap_or(0);
    if pending >= MAX_PENDING {
        let _ = std::fs::File::create(paths.runtime.join("overflow"));
        return;
    }
    let mut bytes = Vec::new();
    if std::io::stdin().take(4 * MAX_CHARS as u64).read_to_end(&mut bytes).is_err() || bytes.is_empty() {
        return;
    }
    let text = String::from_utf8_lossy(&bytes);
    let payload: String = text.chars().take(MAX_CHARS).collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let name = events.join(format!("{}-{stamp}.json", std::process::id()));
    let _ = write_text(&name.to_string_lossy(), &payload);
}
