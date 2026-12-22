use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use pacha_desk::desk::Desk;
use pacha_desk::paths::Paths;

static SERIAL: AtomicUsize = AtomicUsize::new(0);
static WATCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn alone() -> std::sync::MutexGuard<'static, ()> {
    WATCHING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new() -> Scratch {
        let folder = std::env::temp_dir().join(format!(
            "pacha-test-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        Scratch(folder)
    }

    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn layout(scratch: &Scratch) -> Paths {
    Paths {
        runtime: scratch.0.join("run"),
        config: scratch.0.join("config"),
        state: scratch.0.join("state"),
        registry: scratch.0.join("claude/sessions"),
        volatile: true,
    }
}

pub(crate) fn quiet_desk() -> Desk {
    let mut desk = Desk::new(|| {});
    desk.verbose = false;
    desk
}

#[cfg(unix)]
pub(crate) fn mode(path: impl AsRef<std::path::Path>) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
pub(crate) fn set_mode(path: impl AsRef<std::path::Path>, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
