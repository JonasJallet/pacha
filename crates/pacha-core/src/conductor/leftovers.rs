use super::registry::is_number;
use super::{Conductor, JSON, exchange};
use crate::host::Host;
use crate::time::Millis;

const LEFTOVER_MS: Millis = Millis(10_000);
const TEMPORARY: &str = ".tmp";

fn is_request(id: &str) -> bool {
    id.strip_prefix('r')
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(pid, unique)| {
            is_number(pid)
                && !unique.is_empty()
                && unique
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
}

fn is_ours(name: &str, answers: bool) -> bool {
    let temporary = name
        .strip_suffix(TEMPORARY)
        .and_then(|rest| rest.rsplit_once('.'))
        .filter(|(_, pid)| is_number(pid))
        .map(|(written, _)| written);
    if answers {
        temporary
            .unwrap_or(name)
            .strip_suffix(JSON)
            .is_some_and(is_request)
    } else {
        temporary
            .and_then(|written| written.strip_suffix(JSON))
            .is_some_and(|stem| !stem.is_empty())
    }
}

impl<H: Host> Conductor<H> {
    pub(super) fn sweep(&mut self, now: Millis) {
        self.host.remove(&self.paths.health).ok();
        let [runtime, events, requests, status] = exchange(&self.paths);
        for (folder, answers) in [
            (requests, true),
            (runtime, false),
            (events, false),
            (status, false),
        ] {
            for entry in self.host.list(&folder).unwrap_or_default() {
                let age = (now - entry.mtime).0.saturating_abs();
                if is_ours(&entry.name, answers) && (answers || age >= LEFTOVER_MS.0) {
                    self.host.remove(&format!("{folder}/{}", entry.name)).ok();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_the_cat_or_its_hook_writes_is_ours() {
        for (name, answer, temporary) in [
            ("r1-1.json", true, false),
            ("r4242-1764806400123456789.json", true, false),
            ("r4242-00ab34cd56ef7890.json", true, false),
            ("r4242-00ab34cd56ef7890.json.9.tmp", true, true),
            ("state.json.9.tmp", false, true),
            ("4242-1764806400123456789.json.4242.tmp", false, true),
            ("letter.json.9.tmp", false, true),
            ("letter.json", false, false),
            ("letter.odt", false, false),
            ("mine.tmp", false, false),
            ("", false, false),
            (".json", false, false),
            (".json.9.tmp", false, false),
            ("state.json", false, false),
            ("state.json.tmp", false, false),
            ("state.json..tmp", false, false),
            ("state.json.x9.tmp", false, false),
            ("state.json.9.bak", false, false),
            ("overflow.9.tmp", false, false),
            ("r1-1", false, false),
            ("r1-1.odt", false, false),
            ("r1-1.json.tmp", false, false),
            ("r1-1.json.x.tmp", false, false),
            ("r1-1.json.9", false, false),
            ("1-1.json", false, false),
            ("r1.json", false, false),
            ("r1-.json", false, false),
            ("r-1.json", false, false),
            ("rx-1.json", false, false),
            ("r1-letter.json", false, false),
            ("r1-AB.json", false, false),
            ("R1-1.json", false, false),
            ("my r1-1.json", false, false),
        ] {
            assert_eq!(is_ours(name, true), answer, "an answer: {name:?}");
            assert_eq!(is_ours(name, false), temporary, "a temporary: {name:?}");
        }
    }
}
