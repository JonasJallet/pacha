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
        // which cannot run while self is borrowed. map_file has checked that root alone can write
        // the file, so the bytes stay put as long as root replaces it rather than rewrites it in
        // place, which is how packages update what they install.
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

fn root_alone_can_write(owner: u32, mode: u32) -> bool {
    owner == 0 && mode & 0o022 == 0
}

pub(crate) fn map_file(path: &Path) -> Option<Mapped> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::MetadataExt;
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !root_alone_can_write(metadata.uid(), metadata.mode()) {
        return None;
    }
    let length = usize::try_from(metadata.len())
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

#[cfg(test)]
mod tests {
    use super::{map_file, root_alone_can_write};
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    #[test]
    fn only_a_file_that_root_alone_can_write_is_mapped() {
        assert!(root_alone_can_write(0, 0o100_644));
        assert!(root_alone_can_write(0, 0o100_555));
        assert!(!root_alone_can_write(1000, 0o100_644), "another owner");
        assert!(!root_alone_can_write(0, 0o100_664), "its group writes");
        assert!(!root_alone_can_write(0, 0o100_646), "anyone writes");

        let shell = Path::new("/bin/sh");
        let metadata = std::fs::metadata(shell).unwrap();
        let mapped = map_file(shell);
        assert_eq!(
            mapped.is_some(),
            root_alone_can_write(metadata.uid(), metadata.mode())
        );
        if let Some(mapped) = mapped {
            assert!(
                mapped.as_ref() == std::fs::read(shell).unwrap(),
                "the whole file, byte for byte"
            );
        }
    }
}
