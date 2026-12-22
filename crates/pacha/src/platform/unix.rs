use std::path::Path;
use std::process::Command;

pub(crate) fn leave_session(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: between fork and exec the closure only calls setsid and reads errno,
    // both async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

pub(crate) struct Mapped {
    pointer: *const u8,
    length: usize,
}

// SAFETY: the mapping is read-only, owned by this value and unmapped only on drop,
// so any thread may read it.
unsafe impl Send for Mapped {}
// SAFETY: nothing writes through the mapping, so shared reads from several threads cannot race.
unsafe impl Sync for Mapped {}

impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: pointer and length come from a successful mmap that stays mapped until drop,
        // which cannot run while self is borrowed. The bytes stay put as long as the file is
        // replaced rather than rewritten in place. map_file cannot check it and relies on its only
        // caller, fonts::map, which gives font files, and packages update those by replacing them.
        unsafe { std::slice::from_raw_parts(self.pointer, self.length) }
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: pointer and length are the ones mmap returned,
        // and this is the only place that unmaps them.
        unsafe {
            libc::munmap(self.pointer as *mut libc::c_void, self.length);
        }
    }
}

pub(crate) fn map_file(path: &Path) -> Option<Mapped> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(path).ok()?;
    let length = usize::try_from(file.metadata().ok()?.len())
        .ok()
        .filter(|length| *length > 0)?;
    // SAFETY: a read-only private mapping of an open file, with a non-zero length and no fixed
    // address, its result checked against MAP_FAILED below.
    let pointer = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        )
    };
    if pointer == libc::MAP_FAILED {
        return None;
    }
    Some(Mapped {
        pointer: pointer as *const u8,
        length,
    })
}
