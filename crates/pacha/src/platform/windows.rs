pub(crate) fn attach_console() {
    // SAFETY: AttachConsole takes a plain process id and has no memory precondition,
    // a failure only leaves the program without a console.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

pub(crate) fn settle(window: &winit::window::Window) {
    use winit::platform::windows::WindowExtWindows;
    window.set_undecorated_shadow(false);
    window.set_skip_taskbar(true);
}

pub(crate) fn work_area() -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut work = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: work is a live RECT that the call fills, as SPI_GETWORKAREA expects.
    let known =
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } != 0;
    known.then_some((work.left, work.top, work.right, work.bottom))
}

#[derive(Default)]
pub(crate) struct Speaker {
    buffer: Option<Vec<u8>>,
}

impl Speaker {
    pub(crate) fn play(&mut self, wav: Vec<u8>) -> bool {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        self.stop();
        let buffer = self.buffer.insert(wav);
        // SAFETY: PlaySoundW is given no length, so the bytes must be a complete WAV file. play
        // does not check it and relies on its only caller, Voice::play_memory, which gives one of
        // the program's own WAV files, copied whole by sound::scaled with only its samples
        // changed. They live in self.buffer, private to this module, which is only replaced or
        // dropped after stop has stopped the sound that reads them.
        let done = unsafe {
            PlaySoundW(
                buffer.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        done != 0
    }

    pub(crate) fn stop(&mut self) {
        use windows_sys::Win32::Media::Audio::PlaySoundW;
        // SAFETY: a null sound with no flags only stops the sound playing, it reads no memory.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
        self.buffer = None;
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        if self.buffer.is_some() {
            self.stop();
        }
    }
}
