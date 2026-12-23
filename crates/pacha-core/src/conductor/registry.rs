use super::config::SMALL_MAX;
use super::later::{
    AFTER_RECORD, AFTER_TITLE, BOOT_FATAL_AWAITED, BOOT_REGISTRY_DONE, BOOT_REGISTRY_LISTED,
    BOOT_REGISTRY_SCAN, CHECK_PROCESS_CALL, CHECK_PROCESS_ERROR, CHECK_PROCESS_RESULT,
    FLUSH_READ_ERROR, RECORD_RESUME, STATUS_ERROR, STATUS_RESULT, Step, TITLE_RESUME,
};
use super::{Conductor, JSON, Timer};
use crate::brain::Stage;
use crate::host::{Entry, Host, HostError, Level};
use crate::ids::SessionId;
use crate::reader::{ProcStat, RegistryEntry, last_ai_title, parse_registry, parse_status};
use crate::time::Millis;
use std::collections::VecDeque;

const REGISTRY_BATCH: Millis = Millis(120);
const SCAN_MAX: usize = 200;
const TITLE_TAIL: usize = 65_536;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Batch {
    Scan { pruned: bool, pids: Vec<u64> },
    Flush,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Records {
    batch: Batch,
    names: VecDeque<String>,
}

pub(super) fn is_number(digits: &str) -> bool {
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_registry_file(name: &str) -> bool {
    name.strip_suffix(JSON).is_some_and(is_number)
}

fn registry_pid(name: &str) -> Option<u64> {
    name.strip_suffix(JSON)?.parse().ok()
}

fn is_separator(c: char) -> bool {
    c == '/' || c == '\\'
}

pub(super) fn claude_folder(registry: &str) -> &str {
    let trimmed = registry.trim_end_matches(is_separator);
    match trimmed.rfind(is_separator) {
        Some(last) => trimmed
            .get(..last)
            .map_or(registry, |head| head.trim_end_matches(is_separator)),
        None => registry,
    }
}

fn project_folder(cwd: &str) -> String {
    let mut folder = String::with_capacity(cwd.len());
    for c in cwd.chars() {
        if c.is_ascii_alphanumeric() {
            folder.push(c);
        } else {
            folder.extend(std::iter::repeat_n('-', c.len_utf16()));
        }
    }
    folder
}

impl<H: Host> Conductor<H> {
    pub(super) fn on_registry_change(&mut self, stage: &mut Stage, name: String, now: Millis) {
        if !is_registry_file(&name) {
            return;
        }
        if !self.registry_pending.contains(&name) {
            self.registry_pending.push(name);
        }
        self.deadlines.set(
            Timer::Registry,
            now + REGISTRY_BATCH,
            now,
            &mut stage.serial,
        );
    }

    pub(super) fn flush_registry(&mut self, stage: &mut Stage, now: Millis) {
        let names = std::mem::take(&mut self.registry_pending).into();
        let records = Records {
            batch: Batch::Flush,
            names,
        };
        self.next_record(stage, records, now);
    }

    pub(super) fn scan_registry(&mut self, pruned: bool) {
        if !self.alive {
            return;
        }
        if !self.health.registry_found {
            let hops = BOOT_REGISTRY_DONE - BOOT_REGISTRY_LISTED;
            self.later.push(hops, Step::RegistryDone { pruned });
            return;
        }
        match self.host.list(&self.paths.registry) {
            Ok(entries) => {
                let hops = BOOT_REGISTRY_LISTED - BOOT_REGISTRY_SCAN;
                self.later
                    .push(hops, Step::RegistryListed { pruned, entries });
            }
            Err(error) => self.later.push(BOOT_FATAL_AWAITED, Step::Fatal(error)),
        }
    }

    pub(super) fn registry_listed(
        &mut self,
        stage: &mut Stage,
        pruned: bool,
        entries: Vec<Entry>,
        now: Millis,
    ) {
        let names = entries
            .into_iter()
            .take(SCAN_MAX)
            .map(|entry| entry.name)
            .filter(|name| is_registry_file(name))
            .collect();
        let records = Records {
            batch: Batch::Scan {
                pruned,
                pids: Vec::new(),
            },
            names,
        };
        self.next_record(stage, records, now);
    }

    pub(super) fn next_record(&mut self, stage: &mut Stage, mut records: Records, now: Millis) {
        let Some(name) = records.names.pop_front() else {
            self.records_done(stage, records, now);
            return;
        };
        let path = format!("{}/{name}", self.paths.registry);
        match self.host.read_bounded(&path, SMALL_MAX) {
            Ok(text) => self.later.push(
                RECORD_RESUME,
                Step::RecordRead {
                    records,
                    name,
                    text,
                },
            ),
            Err(error) => match records.batch {
                Batch::Scan { .. } => self.later.push(BOOT_FATAL_AWAITED, Step::Fatal(error)),
                Batch::Flush => self.later.push(FLUSH_READ_ERROR, Step::Failed(error)),
            },
        }
    }

    fn records_done(&mut self, stage: &mut Stage, records: Records, now: Millis) {
        match records.batch {
            Batch::Scan { pruned, pids } => {
                if !self.alive {
                    return;
                }
                let Some(engine) = self.engine.as_mut() else {
                    return;
                };
                engine.registry_sync(&pids, now);
                self.health.last_registry_at = Some(now);
                let hops = BOOT_REGISTRY_DONE - BOOT_REGISTRY_LISTED;
                self.later.push(hops, Step::RegistryDone { pruned });
            }
            Batch::Flush => {
                self.end_unattended_agents(now);
                self.pump(stage, now);
            }
        }
    }

    pub(super) fn record_read(
        &mut self,
        stage: &mut Stage,
        mut records: Records,
        name: &str,
        text: Option<String>,
        now: Millis,
    ) {
        if !self.alive {
            return;
        }
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        let flush = records.batch == Batch::Flush;
        if flush {
            self.health.last_registry_at = Some(now);
            self.health.registry = self.health.registry.saturating_add(1);
        }
        let record = if let Some(text) = text {
            parse_registry(&text)
        } else {
            if flush && let Some(pid) = registry_pid(name) {
                engine.registry_gone(pid, now);
            }
            None
        };
        let Some(record) = record else {
            self.next_record(stage, records, now);
            return;
        };
        engine.registry_record(&record, now);
        if let Batch::Scan { pids, .. } = &mut records.batch {
            pids.push(record.pid);
        }
        self.read_title(records, &record);
    }

    fn read_title(&mut self, records: Records, record: &RegistryEntry) {
        let cwd = record.cwd.as_deref().filter(|cwd| !cwd.is_empty());
        let readable = self.engine.is_some() && record.session_id.names_a_file();
        let Some(cwd) = cwd.filter(|_| readable) else {
            self.later.push(AFTER_RECORD, Step::NextRecord(records));
            return;
        };
        let path = format!(
            "{}/projects/{}/{}.jsonl",
            claude_folder(&self.paths.registry),
            project_folder(cwd),
            record.session_id
        );
        let tail = self.host.read_tail(&path, TITLE_TAIL);
        let session_id = record.session_id.clone();
        self.later.push(
            TITLE_RESUME,
            Step::TitleRead {
                records,
                session_id,
                tail,
            },
        );
    }

    pub(super) fn title_read(
        &mut self,
        records: Records,
        session_id: &SessionId,
        tail: Result<Option<String>, HostError>,
        now: Millis,
    ) {
        match tail {
            Ok(tail) => {
                if let Some(title) = tail.as_deref().and_then(last_ai_title)
                    && self.alive
                    && let Some(engine) = self.engine.as_mut()
                {
                    engine.session_title(session_id, &title, now);
                }
            }
            Err(error) => {
                let text = format!("[pacha] unreadable session title: {}", error.0);
                self.host.log(Level::Warn, &text);
            }
        }
        self.later.push(AFTER_TITLE, Step::NextRecord(records));
    }

    pub(super) fn check_process(&mut self, pid: u64) {
        match self.host.process_info(pid) {
            Ok(info) => self.later.push(
                CHECK_PROCESS_RESULT - CHECK_PROCESS_CALL,
                Step::ProcessInfo { pid, info },
            ),
            Err(error) => self.later.push(
                CHECK_PROCESS_ERROR - CHECK_PROCESS_CALL,
                Step::Failed(error),
            ),
        }
    }

    pub(super) fn process_read(
        &mut self,
        stage: &mut Stage,
        pid: u64,
        info: Option<&ProcStat>,
        now: Millis,
    ) {
        if !self.alive {
            return;
        }
        let (Some(engine), Some(info)) = (self.engine.as_mut(), info) else {
            return;
        };
        engine.process_info(pid, Some(info), now);
        self.pump(stage, now);
    }

    pub(super) fn read_status(&mut self, session_id: &SessionId) {
        let path = format!("{}/{session_id}.json", self.paths.status);
        match self.host.read_bounded(&path, SMALL_MAX) {
            Ok(text) => self.later.push(STATUS_RESULT, Step::Status(text)),
            Err(error) => self.later.push(STATUS_ERROR, Step::Failed(error)),
        }
    }

    pub(super) fn status_read(&mut self, stage: &mut Stage, text: Option<&str>, now: Millis) {
        if !self.alive {
            return;
        }
        let (Some(engine), Some(text)) = (self.engine.as_mut(), text) else {
            return;
        };
        let host = &self.host;
        engine.status_info(parse_status(text).as_ref(), &|at| host.utc_offset(at), now);
        self.pump(stage, now);
    }
}
