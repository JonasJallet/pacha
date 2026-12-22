use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use notify::event::{AccessKind, AccessMode, ModifyKind, RenameMode};
use notify::{
    Config, EventKind, EventKindMask, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher as _,
};
use pacha_core::host::{Change, ChangeKind, WatchId};

const SETTLE: Duration = Duration::from_millis(40);
const POLL: Duration = Duration::from_secs(2);

fn change(id: u32, name: String, kind: ChangeKind) -> Change {
    Change {
        watch: WatchId(u64::from(id)),
        name,
        kind,
    }
}

struct Watch {
    folder: PathBuf,
    settles: bool,
    polled: bool,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct Watcher {
    watches: HashMap<u32, Watch>,
    next_watch: u32,
    native: Option<RecommendedWatcher>,
    poller: Option<PollWatcher>,
    sender: Sender<notify::Result<notify::Event>>,
    receiver: Receiver<notify::Result<notify::Event>>,
    settling: HashMap<(u32, String), Instant>,
    waker: Waker,
    warnings: Vec<String>,
}

impl Watcher {
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Watcher {
        let (sender, receiver) = channel();
        Watcher {
            watches: HashMap::new(),
            next_watch: 0,
            native: None,
            poller: None,
            sender,
            receiver,
            settling: HashMap::new(),
            waker: Arc::new(waker),
            warnings: Vec::new(),
        }
    }

    pub fn changes(&mut self) -> Vec<Change> {
        let now = Instant::now();
        let mut changes = Vec::new();
        while let Ok(result) = self.receiver.try_recv() {
            let event = match result {
                Ok(event) => event,
                Err(error) => {
                    self.warnings.push(format!("watcher: {error}"));
                    continue;
                }
            };
            for path in &event.paths {
                let gone: Vec<u32> = self
                    .watches
                    .iter()
                    .filter(|(_, watch)| watch.folder == *path)
                    .map(|(id, _)| *id)
                    .collect();
                for id in gone {
                    if matches!(event.kind, EventKind::Remove(_)) || !path.exists() {
                        self.forget(id);
                        changes.push(change(id, String::new(), ChangeKind::Gone));
                    }
                }
                let Some(name) = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                else {
                    continue;
                };
                let inside: Vec<(u32, bool)> = self
                    .watches
                    .iter()
                    .filter(|(_, watch)| path.parent() == Some(watch.folder.as_path()))
                    .map(|(id, watch)| (*id, watch.settles))
                    .collect();
                for (id, settles) in inside {
                    match classify(event.kind) {
                        Seen::Written => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(change(id, name.clone(), ChangeKind::Written));
                        }
                        Seen::Touched => {
                            changes.push(change(id, name.clone(), ChangeKind::Changed));
                            if settles {
                                let due = now.checked_add(SETTLE).unwrap_or(now);
                                self.settling.insert((id, name.clone()), due);
                            }
                        }
                        Seen::Deleted => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(change(id, name.clone(), ChangeKind::Deleted));
                        }
                        Seen::Nothing => {}
                    }
                }
            }
        }
        let settled: Vec<(u32, String)> = self
            .settling
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(key, _)| key.clone())
            .collect();
        for key in settled {
            self.settling.remove(&key);
            let (id, name) = key;
            changes.push(change(id, name, ChangeKind::Written));
        }
        changes
    }

    pub fn watch(&mut self, folder: &str, force_polling: bool) -> Result<u32, String> {
        let path = PathBuf::from(folder);
        let mut reason = String::new();
        let mut polled = force_polling;
        if !polled {
            match self.native_watch(&path) {
                Ok(()) => {}
                Err(error) => {
                    reason = error;
                    polled = true;
                }
            }
        }
        if polled {
            if let Err(error) = self.poll_watch(&path) {
                let first = if reason.is_empty() {
                    String::new()
                } else {
                    format!("{reason}, ")
                };
                return Err(format!("cannot watch {folder}: {first}{error}"));
            }
            if !reason.is_empty() {
                self.warnings.push(format!(
                    "system watcher refused for {folder} ({reason}): polling every {} s",
                    POLL.as_secs()
                ));
            }
        }
        self.next_watch += 1;
        self.watches.insert(
            self.next_watch,
            Watch {
                folder: path,
                settles: polled || !cfg!(target_os = "linux"),
                polled,
            },
        );
        Ok(self.next_watch)
    }

    fn handler(&self) -> impl Fn(notify::Result<notify::Event>) + Send + 'static {
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        move |result| {
            let _ = sender.send(result);
            waker();
        }
    }

    fn native_watch(&mut self, path: &Path) -> Result<(), String> {
        if self.native.is_none() {
            let config = Config::default()
                .with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE);
            self.native = Some(
                RecommendedWatcher::new(self.handler(), config)
                    .map_err(|error| error.to_string())?,
            );
        }
        let Some(watcher) = self.native.as_mut() else {
            return Err(String::from("no system watcher"));
        };
        watcher
            .watch(path, RecursiveMode::NonRecursive)
            .map_err(|error| error.to_string())
    }

    fn poll_watch(&mut self, path: &Path) -> Result<(), String> {
        if self.poller.is_none() {
            let config = Config::default().with_poll_interval(POLL);
            self.poller =
                Some(PollWatcher::new(self.handler(), config).map_err(|error| error.to_string())?);
        }
        let Some(watcher) = self.poller.as_mut() else {
            return Err(String::from("no polling watcher"));
        };
        watcher
            .watch(path, RecursiveMode::NonRecursive)
            .map_err(|error| error.to_string())
    }

    pub fn forget(&mut self, id: u32) {
        let Some(watch) = self.watches.remove(&id) else {
            return;
        };
        self.settling.retain(|(owner, _), _| *owner != id);
        if self
            .watches
            .values()
            .any(|other| other.folder == watch.folder && other.polled == watch.polled)
        {
            return;
        }
        if watch.polled {
            if let Some(watcher) = self.poller.as_mut() {
                let _ = watcher.unwatch(&watch.folder);
            }
        } else if let Some(watcher) = self.native.as_mut() {
            let _ = watcher.unwatch(&watch.folder);
        }
        if !self.watches.values().any(|other| other.polled) {
            self.poller = None;
        }
        if !self.watches.values().any(|other| !other.polled) {
            self.native = None;
        }
    }

    pub fn watch_count(&self) -> usize {
        self.watches.len()
    }

    pub fn settle_wait(&self) -> Option<Duration> {
        let now = Instant::now();
        self.settling
            .values()
            .min()
            .map(|due| due.saturating_duration_since(now))
    }

    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }
}

enum Seen {
    Written,
    Touched,
    Deleted,
    Nothing,
}

fn classify(kind: EventKind) -> Seen {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write))
        | EventKind::Modify(ModifyKind::Name(RenameMode::To)) => Seen::Written,
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) | EventKind::Remove(_) => {
            Seen::Deleted
        }
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any => Seen::Touched,
        _ => Seen::Nothing,
    }
}
