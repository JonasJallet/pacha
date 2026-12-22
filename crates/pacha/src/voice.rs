use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pacha_desk::startup::hidden;
use pacha_puppet::sound::{self, Reader};

const CHECK: Duration = Duration::from_millis(100);
const LIMIT: Duration = Duration::from_secs(5);
const SHORTEST: Duration = Duration::from_millis(200);

enum Mouth {
    Reader(Reader),
    Memory,
}

struct Playing {
    started: Instant,
    how: How,
}

enum How {
    Process(Child),
    Until(Instant),
}

impl Playing {
    fn finished(&mut self) -> Option<bool> {
        match &mut self.how {
            How::Process(child) => match child.try_wait() {
                Ok(None) => None,
                Ok(Some(status)) => Some(status.success()),
                Err(_) => Some(false),
            },
            How::Until(end) => (Instant::now() >= *end).then_some(true),
        }
    }

    fn stop(&mut self) {
        if let How::Process(child) = &mut self.how {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub(crate) struct Voice {
    folder: PathBuf,
    mouth: Option<Mouth>,
    on: bool,
    volume: u8,
    playing: Vec<Playing>,
    breath: Option<Playing>,
    purring: bool,
    limit: Duration,
    #[cfg(windows)]
    buffer: Option<Vec<u8>>,
    #[cfg(test)]
    heard: Vec<String>,
}

impl Voice {
    pub(crate) fn new(folder: PathBuf, reader: Option<Reader>) -> Voice {
        let mouth = match reader {
            Some(reader) => Some(Mouth::Reader(reader)),
            None if cfg!(windows) => Some(Mouth::Memory),
            None => None,
        };
        Voice {
            folder,
            mouth,
            on: true,
            volume: 50,
            playing: Vec::new(),
            breath: None,
            purring: false,
            limit: LIMIT,
            #[cfg(windows)]
            buffer: None,
            #[cfg(test)]
            heard: Vec::new(),
        }
    }

    pub(crate) fn set(&mut self, on: bool, volume: u8) {
        self.on = on;
        self.volume = volume.min(100);
        if !on {
            self.hush();
        }
    }

    pub(crate) fn play(&mut self, name: &str) -> Result<(), String> {
        if !self.on {
            return Ok(());
        }
        self.reap();
        let playing = self.start(name)?;
        self.playing.push(playing);
        Ok(())
    }

    pub(crate) fn purr(&mut self) {
        if !self.on {
            return;
        }
        self.purring = true;
        if self.breath.is_none() {
            self.breathe();
        }
    }

    pub(crate) fn hush(&mut self) {
        self.purring = false;
    }

    pub(crate) fn tick(&mut self) -> Option<Duration> {
        self.reap();
        if let Some(breath) = self.breath.as_mut() {
            match breath.finished() {
                Some(done) => {
                    if !done || breath.started.elapsed() < SHORTEST {
                        self.purring = false;
                    }
                    self.breath = None;
                }
                None if breath.started.elapsed() > self.limit => {
                    breath.stop();
                    self.breath = None;
                    self.purring = false;
                }
                None => {}
            }
        }
        if self.purring && self.breath.is_none() {
            self.breathe();
        }
        (self.breath.is_some() || !self.playing.is_empty()).then_some(CHECK)
    }

    pub(crate) fn status(&self) -> (usize, bool, bool) {
        (self.playing.len(), self.breath.is_some(), self.purring)
    }

    pub(crate) fn stop_all(&mut self) {
        self.purring = false;
        for mut playing in self.playing.drain(..).chain(self.breath.take()) {
            playing.stop();
        }
        #[cfg(windows)]
        self.memory_stop();
    }

    fn reap(&mut self) {
        let limit = self.limit;
        self.playing.retain_mut(|playing| match playing.finished() {
            Some(_) => false,
            None if playing.started.elapsed() > limit => {
                playing.stop();
                false
            }
            None => true,
        });
    }

    fn breathe(&mut self) {
        match self.start("purr") {
            Ok(playing) => self.breath = Some(playing),
            Err(_) => self.purring = false,
        }
    }

    fn start(&mut self, name: &str) -> Result<Playing, String> {
        match &self.mouth {
            None => Err("no sound player".into()),
            Some(Mouth::Reader(reader)) => {
                let file = sound::ensure(&self.folder, name).map_err(|error| error.to_string())?;
                let (program, args) = sound::command(reader, &file, self.volume);
                let child = hidden(Command::new(program).args(args))
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|error| format!("{}: {error}", reader.name()))?;
                Ok(Playing {
                    started: Instant::now(),
                    how: How::Process(child),
                })
            }
            Some(Mouth::Memory) => self.play_memory(name),
        }
    }

    #[cfg_attr(
        not(any(windows, test)),
        expect(clippy::unused_self, reason = "only Windows plays a sound from memory")
    )]
    #[cfg_attr(
        windows,
        expect(
            unsafe_code,
            reason = "Windows plays a sound from memory through its C interface"
        )
    )]
    fn play_memory(&mut self, name: &str) -> Result<Playing, String> {
        let (_, bytes) = pacha_puppet::builtin::SOUNDS
            .iter()
            .find(|(known, _)| *known == name)
            .ok_or("unknown sound")?;
        let length = sound::duration(bytes).ok_or("unreadable sound")?;
        #[cfg(windows)]
        {
            use windows_sys::Win32::Media::Audio::{
                PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT,
            };
            self.memory_stop();
            let buffer = self.buffer.insert(sound::scaled(bytes, self.volume));
            // SAFETY: the bytes are one of the program's own WAV files, copied whole by
            // sound::scaled with only its samples changed, so PlaySoundW reads a complete
            // file. They live in self.buffer, which is only replaced or dropped after
            // memory_stop has stopped the sound that reads them.
            let done = unsafe {
                PlaySoundW(
                    buffer.as_ptr().cast(),
                    std::ptr::null_mut(),
                    SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
                )
            };
            if done == 0 {
                return Err("PlaySound refused the sound".into());
            }
        }
        #[cfg(test)]
        self.heard.push(name.to_string());
        let now = Instant::now();
        Ok(Playing {
            started: now,
            how: How::Until(now + length),
        })
    }

    #[cfg(windows)]
    #[expect(unsafe_code, reason = "Windows stops a sound through its C interface")]
    fn memory_stop(&mut self) {
        use windows_sys::Win32::Media::Audio::PlaySoundW;
        // SAFETY: a null sound with no flags only stops the sound playing, it reads no memory.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
        self.buffer = None;
    }

    #[cfg(all(test, unix, not(target_os = "macos")))]
    pub(crate) fn in_memory(folder: PathBuf) -> Voice {
        let mut voice = Voice::new(folder, None);
        voice.mouth = Some(Mouth::Memory);
        voice
    }

    #[cfg(all(test, unix, not(target_os = "macos")))]
    pub(crate) fn heard(&self) -> &[String] {
        &self.heard
    }

    #[cfg(test)]
    pub(crate) fn volume(&self) -> u8 {
        self.volume
    }

    #[cfg(all(test, unix, not(target_os = "macos")))]
    pub(crate) fn set_limit(&mut self, limit: Duration) {
        self.limit = limit;
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(test)]
#[cfg(all(unix, not(target_os = "macos")))]
mod tests {
    use super::Voice;
    use pacha_puppet::sound::Reader;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn reader(folder: &Path) -> (Reader, PathBuf) {
        let log = folder.join("sounds.log");
        let script = folder.join("player.sh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$(basename \"$1\") $2\" >> '{}'\nsleep 0.3\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Reader::Custom(script), log)
    }

    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn breath() -> Duration {
        let (_, bytes) = pacha_puppet::builtin::SOUNDS
            .iter()
            .find(|(name, _)| *name == "purr")
            .unwrap();
        pacha_puppet::sound::duration(bytes).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("pacha-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn lines(log: &Path) -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    fn until(voice: &mut Voice, done: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            voice.tick();
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn a_sound_calls_the_player_with_the_volume() {
        let _serial = serial();
        let folder = scratch("volume");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sounds"), Some(reader));
        voice.set(true, 30);
        voice.play("meow").expect("played");
        assert!(until(&mut voice, || !lines(&log).is_empty()));
        assert_eq!(lines(&log), ["meow.wav 0.30"]);
        voice.stop_all();
    }

    #[test]
    fn sounds_off_nothing_plays() {
        let _serial = serial();
        let folder = scratch("muted");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sounds"), Some(reader));
        voice.set(false, 50);
        voice.play("meow").expect("nothing to play is not an error");
        voice.purr();
        std::thread::sleep(Duration::from_millis(300));
        voice.tick();
        assert!(lines(&log).is_empty(), "{:?}", lines(&log));
        assert_eq!(voice.tick(), None, "nothing running");
    }

    #[test]
    fn the_purr_restarts_then_stops() {
        let _serial = serial();
        let folder = scratch("purr");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sounds"), Some(reader));
        voice.set(true, 50);
        voice.purr();
        assert!(
            until(&mut voice, || lines(&log).len() >= 2),
            "two breaths: {:?}",
            lines(&log)
        );
        assert!(lines(&log).iter().all(|line| line == "purr.wav 0.50"));
        voice.hush();
        let start = Instant::now();
        while voice.tick().is_some() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let after = lines(&log).len();
        std::thread::sleep(Duration::from_millis(300));
        voice.tick();
        assert_eq!(lines(&log).len(), after, "no more breaths after the hush");
        assert_eq!(voice.tick(), None, "nothing running anymore");
    }

    #[test]
    fn missing_player_no_panic() {
        let _serial = serial();
        let folder = scratch("absent");
        let mut voice = Voice::new(
            folder.join("sounds"),
            Some(Reader::Custom(PathBuf::from("/nonexistent/player"))),
        );
        voice.set(true, 50);
        assert!(voice.play("meow").is_err());
        voice.purr();
        assert_eq!(voice.tick(), None, "the purr does not restart in a loop");
        voice.stop_all();
    }

    fn failing(folder: &Path) -> (Reader, PathBuf) {
        let log = folder.join("sounds.log");
        let script = folder.join("failing.sh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$(basename \"$1\")\" >> '{}'\nexit 1\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Reader::Custom(script), log)
    }

    #[test]
    fn a_failing_player_is_not_restarted() {
        let _serial = serial();
        let folder = scratch("error");
        let (reader, log) = failing(&folder);
        let mut voice = Voice::new(folder.join("sounds"), Some(reader));
        voice.purr();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(800) {
            voice.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            lines(&log).len(),
            1,
            "a single breath tried: {:?}",
            lines(&log)
        );
        assert_eq!(voice.tick(), None);
    }

    #[test]
    fn a_stuck_player_is_stopped() {
        let _serial = serial();
        let folder = scratch("stuck");
        let script = folder.join("stuck.sh");
        let pid_file = folder.join("pid");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n",
                pid_file.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut voice = Voice::new(folder.join("sounds"), Some(Reader::Custom(script)));
        voice.set_limit(Duration::from_millis(300));
        voice.play("meow").unwrap();
        assert!(until(&mut voice, || pid_file.exists()));
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_string();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(voice.tick(), None, "the stuck player is no longer tracked");
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "and it is stopped"
        );
    }

    #[test]
    fn in_memory_the_purr_ends_its_breath_then_stops() {
        let _serial = serial();
        let folder = scratch("memory");
        let mut voice = Voice::in_memory(folder.join("sounds"));
        voice.purr();
        voice.tick();
        assert_eq!(voice.heard(), ["purr"], "one breath, not a loop");
        voice.hush();
        assert!(voice.tick().is_some(), "the current breath goes on");
        std::thread::sleep(breath() + Duration::from_millis(100));
        assert_eq!(voice.tick(), None, "then nothing");
        assert_eq!(voice.heard(), ["purr"]);
    }

    #[test]
    fn in_memory_breaths_follow_one_another_while_the_petting_lasts() {
        let _serial = serial();
        let folder = scratch("memory-chain");
        let mut voice = Voice::in_memory(folder.join("sounds"));
        voice.purr();
        let start = Instant::now();
        while start.elapsed() < breath() + Duration::from_millis(200) {
            voice.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(voice.heard(), ["purr", "purr"]);
        voice.set(false, 50);
        std::thread::sleep(breath() + Duration::from_millis(100));
        assert_eq!(
            voice.tick(),
            None,
            "sounds off: the purr stops at the end of its breath"
        );
    }

    #[test]
    fn without_a_player_the_cat_stays_silent() {
        let _serial = serial();
        let folder = scratch("none");
        let mut voice = Voice::new(folder.join("sounds"), None);
        voice.set(true, 50);
        assert!(voice.play("meow").is_err());
        voice.purr();
        assert_eq!(voice.tick(), None);
    }
}
