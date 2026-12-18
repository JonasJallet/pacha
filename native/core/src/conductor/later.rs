use std::collections::VecDeque;

pub(crate) const QUEUED_FIRST: u32 = 1;
pub(crate) const QUEUED_SECOND: u32 = 5;
pub(crate) const UNAWAITED_ERROR: u32 = 1;
pub(crate) const BOOT_BACKLOG_LISTED: u32 = 1;
pub(crate) const BOOT_REGISTRY_SCAN: u32 = 3;
pub(crate) const BOOT_REGISTRY_LISTED: u32 = 4;
pub(crate) const BOOT_REGISTRY_DONE: u32 = 5;
pub(crate) const BOOT_END: u32 = 6;
pub(crate) const BOOT_END_WITHOUT_REGISTRY: u32 = 5;
pub(crate) const BOOT_FATAL_SYNC: u32 = 1;
pub(crate) const BOOT_FATAL_AWAITED: u32 = 3;

const _: () = assert!(
    BOOT_REGISTRY_SCAN
        + (BOOT_REGISTRY_DONE - BOOT_REGISTRY_LISTED)
        + (BOOT_END - BOOT_REGISTRY_DONE)
        == BOOT_END_WITHOUT_REGISTRY
);

#[expect(dead_code, reason = "used by the _checkProcess continuation, Task 7")]
pub(crate) const CHECK_PROCESS_CALL: u32 = 1;
#[expect(dead_code, reason = "used by the _checkProcess continuation, Task 7")]
pub(crate) const CHECK_PROCESS_RESULT: u32 = 4;
#[expect(dead_code, reason = "used by the _checkProcess continuation, Task 7")]
pub(crate) const CHECK_PROCESS_ERROR: u32 = 5;
#[expect(dead_code, reason = "used by the reply continuation of _apply, Task 7")]
pub(crate) const REPLY_CALL: u32 = 1;
#[expect(dead_code, reason = "used by the reply continuation of _apply, Task 7")]
pub(crate) const REPLY_ERROR: u32 = 4;
#[expect(dead_code, reason = "used by the _readStatus continuation, Task 7")]
pub(crate) const STATUS_RESULT: u32 = 1;
#[expect(dead_code, reason = "used by the _readStatus continuation, Task 7")]
pub(crate) const STATUS_ERROR: u32 = 2;
#[expect(dead_code, reason = "used by the _consume chain, Task 7")]
pub(crate) const CONSUME_READ: u32 = 1;
#[expect(dead_code, reason = "used by the _consume chain, Task 7")]
pub(crate) const CONSUME_PLAY: u32 = 2;
#[expect(dead_code, reason = "used by the _consume chain, Task 7")]
pub(crate) const CONSUME_REMOVE_ERROR: u32 = 3;
#[expect(dead_code, reason = "used by the _consume chain, Task 7")]
pub(crate) const CONSUME_READ_ERROR: u32 = 4;
#[expect(dead_code, reason = "used by the _consume chain, Task 7")]
pub(crate) const CONSUME_NEXT_READ: u32 = 5;
#[expect(
    dead_code,
    reason = "used by the _consume retry after Timer::Retry, Task 7"
)]
pub(crate) const RETRY_READ: u32 = 1;
#[expect(
    dead_code,
    reason = "used by the _consume retry after Timer::Retry, Task 7"
)]
pub(crate) const RETRY_PLAY: u32 = 2;
#[expect(
    dead_code,
    reason = "used by _readBacklog then _scanRegistry in _boot, Task 7"
)]
pub(crate) const BOOT_SCAN_AFTER_BACKLOG: u32 = 4;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_RECORD: u32 = 1;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_SECOND_READ: u32 = 3;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_SECOND_RECORD: u32 = 4;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_PUMP: u32 = 6;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_PROCESS_CALL: u32 = 7;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_PROCESS_RESULT: u32 = 10;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_GONE: u32 = 1;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_ERROR: u32 = 3;
#[expect(dead_code, reason = "used by the _flushRegistry continuation, Task 7")]
pub(crate) const FLUSH_NEXT_READ_WITHOUT_TITLE: u32 = 2;
#[expect(dead_code, reason = "used by _readTitle in _flushRegistry, Task 7")]
pub(crate) const FLUSH_TITLE_WARNING: u32 = 2;
#[expect(dead_code, reason = "used by the _scanRegistry continuation, Task 7")]
pub(crate) const SCAN_FIRST_READ: u32 = 1;
#[expect(dead_code, reason = "used by the _scanRegistry continuation, Task 7")]
pub(crate) const SCAN_RECORD: u32 = 2;
#[expect(dead_code, reason = "used by the _scanRegistry continuation, Task 7")]
pub(crate) const SCAN_AFTER_TITLE: u32 = 4;
#[expect(dead_code, reason = "used by the _scanRegistry continuation, Task 7")]
pub(crate) const SCAN_AFTER_RECORD: u32 = 3;
#[expect(dead_code, reason = "used by _readTitle in _scanRegistry, Task 7")]
pub(crate) const SCAN_TITLE_WARNING: u32 = 3;
#[expect(
    dead_code,
    reason = "used by the stop file check of _reloadConfig, Task 8"
)]
pub(crate) const RELOAD_KIND_ERROR: u32 = 2;
#[expect(
    dead_code,
    reason = "used by the stop file check of _reloadConfig, Task 8"
)]
pub(crate) const RELOAD_STOP: u32 = 1;
#[expect(dead_code, reason = "used by _reloadConfig, Task 9")]
pub(crate) const RELOAD_READS: u32 = 1;
#[expect(dead_code, reason = "used by _reloadConfig, Task 9")]
pub(crate) const RELOAD_APPLY: u32 = 6;
#[expect(dead_code, reason = "used by _reloadConfig, Task 9")]
pub(crate) const RELOAD_SETTINGS_ERROR: u32 = 5;
#[expect(dead_code, reason = "used by _reloadConfig, Task 9")]
pub(crate) const RELOAD_LANGUAGE_ERROR: u32 = 7;
#[expect(dead_code, reason = "used by _switchLanguage, Task 12")]
pub(crate) const SWITCH_LANGUAGE_APPLY: u32 = 4;
#[expect(dead_code, reason = "used by _switchLanguage, Task 12")]
pub(crate) const SWITCH_LANGUAGE_ERROR: u32 = 5;
#[expect(dead_code, reason = "used by _hookup, Task 11")]
pub(crate) const HOOKUP_RESULT: u32 = 1;
#[expect(dead_code, reason = "used by _askHookup, Task 11")]
pub(crate) const ASK_HOOKUP_RESULT: u32 = 1;
#[expect(dead_code, reason = "used by _askHookup, Task 11")]
pub(crate) const ASK_HOOKUP_ERROR: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MarkerOperation {
    Write(String),
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    Failed(String),
    Queued(MarkerOperation),
    QueueFree,
    Fatal(String),
    BacklogListed { pruned: bool },
    RegistryScan { pruned: bool },
    RegistryListed { pruned: bool },
    RegistryDone { pruned: bool },
    BootEnd { pruned: bool },
}

#[derive(Debug)]
pub(crate) struct Job {
    hops: u32,
    step: Step,
}

#[derive(Debug, Default)]
pub(crate) struct Later {
    jobs: VecDeque<Job>,
}

impl Later {
    pub(crate) fn push(&mut self, hops: u32, step: Step) {
        self.jobs.push_back(Job { hops, step });
    }

    pub(crate) fn pop(&mut self) -> Option<Step> {
        while let Some(job) = self.jobs.pop_front() {
            if job.hops <= 1 {
                return Some(job.step);
            }
            self.jobs.push_back(Job {
                hops: job.hops.saturating_sub(1),
                step: job.step,
            });
        }
        None
    }
}

#[derive(Debug, Default)]
pub(crate) struct MarkerQueue {
    busy: bool,
    waiting: VecDeque<MarkerOperation>,
}

impl MarkerQueue {
    pub(crate) fn queue(&mut self, operation: MarkerOperation, later: &mut Later) {
        if self.busy {
            self.waiting.push_back(operation);
        } else {
            self.busy = true;
            later.push(QUEUED_FIRST, Step::Queued(operation));
        }
    }

    pub(crate) fn ran(later: &mut Later) {
        later.push(QUEUED_SECOND - 2 * QUEUED_FIRST, Step::QueueFree);
    }

    pub(crate) fn free(&mut self, later: &mut Later) {
        match self.waiting.pop_front() {
            Some(operation) => later.push(QUEUED_FIRST, Step::Queued(operation)),
            None => self.busy = false,
        }
    }
}
