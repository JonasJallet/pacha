use std::io;
use std::path::PathBuf;

use pacha_core::ids::RequestId;

#[derive(Debug, thiserror::Error)]
pub enum DeskError {
    #[error("{}: {source}", .path.display())]
    File { path: PathBuf, source: io::Error },
    #[error(
        "{}: {source} (stop the cat with \"pacha stop\", then try again)",
        .path.display()
    )]
    Busy { path: PathBuf, source: io::Error },
    #[error("copying {}: {source}", .path.display())]
    Copy { path: PathBuf, source: io::Error },
    #[error("{}: not a folder of this user", .path.display())]
    NotOurFolder { path: PathBuf },
    #[error(
        "{}: anyone can replace what is in this folder, close it or set its sticky bit",
        .path.display()
    )]
    OpenFolder { path: PathBuf },
    #[error(
        "the program is no longer there ({}): restart the cat, then try again",
        .path.display()
    )]
    ProgramGone { path: PathBuf },
    #[error("the cat is already running (only one at a time)")]
    AlreadyRunning,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("invalid request id: {:?}", .0.as_str())]
    RequestId(RequestId),
    #[error("unexpected settings (not a JSON object): nothing was changed.")]
    NotAnObject,
    #[error("unreadable settings ({0}): nothing was changed.")]
    Unreadable(serde_json::Error),
    #[error(
        "unexpected settings ({0} does not have the shape Claude Code expects): \
         nothing was changed."
    )]
    Shape(String),
    #[error(
        "the settings changed during the operation: nothing was written, run the command again."
    )]
    Moved,
    #[error("no Claude Code folder ({0})")]
    NoClaude(String),
    #[error("the Claude Code settings did not keep the cat's scripts")]
    NotKept,
    #[error("installation folder not found")]
    NoInstallFolder,
    #[error("folder not found")]
    NoFolder,
    #[error("the registry refused the startup entry")]
    StartupRefused,
    #[error("unknown sound: {0}")]
    UnknownSound(String),
    #[error("cannot watch {folder}: {detail}")]
    Watch { folder: String, detail: String },
    #[error("no system watcher")]
    NoSystemWatcher,
    #[error("no polling watcher")]
    NoPollingWatcher,
    #[error(transparent)]
    Notify(#[from] notify::Error),
}

impl DeskError {
    pub(crate) fn file(path: impl Into<PathBuf>, source: io::Error) -> DeskError {
        DeskError::File {
            path: path.into(),
            source,
        }
    }
}
