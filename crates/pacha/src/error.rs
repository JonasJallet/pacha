use std::io;

use pacha_desk::error::DeskError;
use pacha_puppet::error::PuppetError;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(transparent)]
    Desk(#[from] DeskError),
    #[error(transparent)]
    Puppet(#[from] PuppetError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Window(eframe::Error),
    #[error("no sound player")]
    NoPlayer,
    #[error("{name}: {source}")]
    Player { name: String, source: io::Error },
    #[error("unknown sound")]
    UnknownSound,
    #[error("unreadable sound")]
    UnreadableSound,
    #[cfg(windows)]
    #[error("PlaySound refused the sound")]
    SoundRefused,
    #[error("unknown pattern: {0}")]
    UnknownPattern(String),
}
