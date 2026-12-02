//! La voix du chat : un son à la fois par le lecteur du système (`pw-play`, `paplay`,
//! `afplay`), un processus par son ; sous Windows, par `PlaySound`, en mémoire. Le ronron
//! est fait de respirations enchaînées tant que dure la caresse : il s'arrête à la fin de
//! la respiration en cours, sans claquement. Rien ne reste ouvert au repos : ni carte son,
//! ni fil, ni processus.
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pacha_lib::sound::{self, Reader};
use pacha_lib::startup::hidden;

/// Tant qu'un son joue, on regarde à ce rythme s'il a fini.
const CHECK: Duration = Duration::from_millis(100);
/// Un lecteur qui joue plus longtemps est bloqué : il est arrêté.
const LIMIT: Duration = Duration::from_secs(5);
/// Une respiration finie plus vite que ça n'a pas été jouée : on n'en relance pas.
const SHORTEST: Duration = Duration::from_millis(200);

/// Comment le chat se fait entendre.
enum Mouth {
    /// Un processus du lecteur par son.
    Reader(Reader),
    /// Le son joué en mémoire, d'une durée connue (`PlaySound` sous Windows ; ailleurs,
    /// seulement dans les essais, sans rien jouer).
    Memory,
}

/// Un son en cours.
struct Playing {
    started: Instant,
    how: How,
}

enum How {
    Process(Child),
    Until(Instant),
}

impl Playing {
    /// Rien s'il joue encore ; sinon, s'il s'est bien passé.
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

pub struct Voice {
    folder: PathBuf,
    mouth: Option<Mouth>,
    on: bool,
    volume: u8,
    /// Les sons en cours (miaous), rangés quand ils ont fini.
    playing: Vec<Playing>,
    /// La respiration de ronron en cours.
    breath: Option<Playing>,
    /// La caresse dure : une respiration en suit une autre.
    purring: bool,
    limit: Duration,
    /// Sous Windows : le son que `PlaySound` lit en mémoire, gardé en vie pendant ce temps.
    #[cfg(windows)]
    buffer: Option<Vec<u8>>,
    /// Dans les essais : les sons joués en mémoire.
    #[cfg(test)]
    heard: Vec<String>,
}

impl Voice {
    /// `folder` : où copier les sons pour le lecteur ; `reader` : le lecteur du système.
    /// Sans lecteur, le chat se tait, sauf sous Windows où il joue lui-même.
    pub fn new(folder: PathBuf, reader: Option<Reader>) -> Voice {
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

    /// Sons coupés ou non, et leur volume (0 à 100). Coupés : le ronron finit sa respiration.
    pub fn set(&mut self, on: bool, volume: u8) {
        self.on = on;
        self.volume = volume.min(100);
        if !on {
            self.hush();
        }
    }

    /// Joue un son, sans attendre qu'il finisse.
    pub fn play(&mut self, name: &str) -> Result<(), String> {
        if !self.on {
            return Ok(());
        }
        self.reap();
        let playing = self.start(name)?;
        self.playing.push(playing);
        Ok(())
    }

    /// La caresse commence : il ronronne, une respiration après l'autre.
    pub fn purr(&mut self) {
        if !self.on {
            return;
        }
        self.purring = true;
        if self.breath.is_none() {
            self.breathe();
        }
    }

    /// La caresse est finie : la respiration en cours s'achève, sans suite.
    pub fn hush(&mut self) {
        self.purring = false;
    }

    /// Range les sons finis, arrête les lecteurs bloqués, enchaîne les respirations. Rend
    /// dans combien de temps revenir, ou rien si plus rien ne joue.
    pub fn tick(&mut self) -> Option<Duration> {
        self.reap();
        if let Some(breath) = self.breath.as_mut() {
            match breath.finished() {
                // Un lecteur en échec, ou qui n'a rien joué, n'est pas relancé.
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

    /// Pour le journal de mise au point : sons en cours, respiration en cours, caresse.
    pub fn status(&self) -> (usize, bool, bool) {
        (self.playing.len(), self.breath.is_some(), self.purring)
    }

    /// À la sortie : plus aucun son, plus aucun processus.
    pub fn stop_all(&mut self) {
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
        match self.start("ronron") {
            Ok(playing) => self.breath = Some(playing),
            Err(_) => self.purring = false,
        }
    }

    fn start(&mut self, name: &str) -> Result<Playing, String> {
        match &self.mouth {
            None => Err("aucun lecteur de sons".into()),
            Some(Mouth::Reader(reader)) => {
                let file = sound::ensure(&self.folder, name).map_err(|error| error.to_string())?;
                let (program, args) = sound::command(reader, &file, self.volume);
                let child = hidden(Command::new(program).args(args))
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|error| format!("{} : {error}", reader.name()))?;
                Ok(Playing { started: Instant::now(), how: How::Process(child) })
            }
            Some(Mouth::Memory) => self.from_memory(name),
        }
    }

    /// Joue un son en mémoire ; il dure ce que dit son en-tête. Un seul à la fois : le
    /// précédent s'arrête.
    fn from_memory(&mut self, name: &str) -> Result<Playing, String> {
        let (_, bytes) = pacha_lib::builtin::SOUNDS.iter().find(|(known, _)| *known == name).ok_or("son inconnu")?;
        let length = sound::duration(bytes).ok_or("son illisible")?;
        #[cfg(windows)]
        {
            use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
            // Le son d'avant s'arrête avant que sa mémoire ne soit rendue.
            self.memory_stop();
            let buffer = self.buffer.insert(sound::scaled(bytes, self.volume));
            // SAFETY : `buffer` vit dans `self` jusqu'à l'arrêt suivant (`memory_stop`).
            let done = unsafe { PlaySoundW(buffer.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
            if done == 0 {
                return Err("PlaySound a refusé le son".into());
            }
        }
        #[cfg(test)]
        self.heard.push(name.to_string());
        let now = Instant::now();
        Ok(Playing { started: now, how: How::Until(now + length) })
    }

    #[cfg(windows)]
    fn memory_stop(&mut self) {
        use windows_sys::Win32::Media::Audio::PlaySoundW;
        // SAFETY : un pointeur nul arrête le son en cours.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
        self.buffer = None;
    }

    /// Pour les essais : une voix qui joue en mémoire, comme sous Windows, sans rien jouer.
    #[cfg(test)]
    pub fn in_memory(folder: PathBuf) -> Voice {
        let mut voice = Voice::new(folder, None);
        voice.mouth = Some(Mouth::Memory);
        voice
    }

    #[cfg(test)]
    pub fn heard(&self) -> &[String] {
        &self.heard
    }

    #[cfg(test)]
    pub fn set_limit(&mut self, limit: Duration) {
        self.limit = limit;
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::Voice;
    use pacha_lib::sound::Reader;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// Un lecteur d'essai qui note « fichier volume » dans `log`, joue 0,3 s, puis s'arrête.
    fn reader(folder: &Path) -> (Reader, PathBuf) {
        let log = folder.join("sons.log");
        let script = folder.join("lecteur.sh");
        std::fs::write(&script, format!("#!/bin/sh\necho \"$(basename \"$1\") $2\" >> '{}'\nsleep 0.3\n", log.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Reader::Custom(script), log)
    }

    /// Les essais de la voix passent l'un après l'autre : un script en cours d'écriture
    /// dans l'un serait hérité par un processus lancé par un autre, et ne pourrait plus
    /// être exécuté (« Text file busy »).
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// La durée d'une respiration de ronron, celle du son embarqué.
    fn breath() -> Duration {
        let (_, bytes) = pacha_lib::builtin::SOUNDS.iter().find(|(name, _)| *name == "ronron").unwrap();
        pacha_lib::sound::duration(bytes).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("pacha-voix-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn lines(log: &Path) -> Vec<String> {
        std::fs::read_to_string(log).unwrap_or_default().lines().map(String::from).collect()
    }

    /// Fait tourner la voix jusqu'à ce que `done` soit vrai (au plus 3 s).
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
    fn un_son_appelle_le_lecteur_avec_le_volume() {
        let _serial = serial();
        let folder = scratch("volume");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sons"), Some(reader));
        voice.set(true, 30);
        voice.play("miaou").expect("joué");
        assert!(until(&mut voice, || !lines(&log).is_empty()));
        assert_eq!(lines(&log), ["miaou.wav 0.30"]);
        voice.stop_all();
    }

    #[test]
    fn sons_coupes_rien_ne_part() {
        let _serial = serial();
        let folder = scratch("coupes");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sons"), Some(reader));
        voice.set(false, 50);
        voice.play("miaou").expect("rien à jouer n'est pas une erreur");
        voice.purr();
        std::thread::sleep(Duration::from_millis(300));
        voice.tick();
        assert!(lines(&log).is_empty(), "{:?}", lines(&log));
        assert_eq!(voice.tick(), None, "rien ne tourne");
    }

    #[test]
    fn le_ronron_se_relance_puis_s_arrete() {
        let _serial = serial();
        let folder = scratch("ronron");
        let (reader, log) = reader(&folder);
        let mut voice = Voice::new(folder.join("sons"), Some(reader));
        voice.set(true, 50);
        voice.purr();
        assert!(until(&mut voice, || lines(&log).len() >= 2), "deux respirations : {:?}", lines(&log));
        assert!(lines(&log).iter().all(|line| line == "ronron.wav 0.50"));
        voice.hush();
        // La respiration en cours finit seule, puis plus rien ne tourne.
        let start = Instant::now();
        while voice.tick().is_some() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let after = lines(&log).len();
        std::thread::sleep(Duration::from_millis(300));
        voice.tick();
        assert_eq!(lines(&log).len(), after, "plus de respiration après le silence");
        assert_eq!(voice.tick(), None, "plus rien ne tourne");
    }

    #[test]
    fn lecteur_absent_aucune_panique() {
        let _serial = serial();
        let folder = scratch("absent");
        let mut voice = Voice::new(folder.join("sons"), Some(Reader::Custom(PathBuf::from("/nonexistent/lecteur"))));
        voice.set(true, 50);
        assert!(voice.play("miaou").is_err());
        voice.purr();
        assert_eq!(voice.tick(), None, "le ronron ne se relance pas en boucle");
        voice.stop_all();
    }

    /// Un lecteur d'essai qui note sa ligne, puis sort en erreur.
    fn failing(folder: &Path) -> (Reader, PathBuf) {
        let log = folder.join("sons.log");
        let script = folder.join("echec.sh");
        std::fs::write(&script, format!("#!/bin/sh\necho \"$(basename \"$1\")\" >> '{}'\nexit 1\n", log.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (Reader::Custom(script), log)
    }

    #[test]
    fn un_lecteur_en_erreur_n_est_pas_relance() {
        let _serial = serial();
        let folder = scratch("erreur");
        let (reader, log) = failing(&folder);
        let mut voice = Voice::new(folder.join("sons"), Some(reader));
        voice.purr();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(800) {
            voice.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(lines(&log).len(), 1, "une seule respiration tentée : {:?}", lines(&log));
        assert_eq!(voice.tick(), None);
    }

    #[test]
    fn un_lecteur_bloque_est_arrete() {
        let _serial = serial();
        let folder = scratch("bloque");
        let script = folder.join("bloque.sh");
        let pid_file = folder.join("pid");
        std::fs::write(&script, format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n", pid_file.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut voice = Voice::new(folder.join("sons"), Some(Reader::Custom(script)));
        voice.set_limit(Duration::from_millis(300));
        voice.play("miaou").unwrap();
        assert!(until(&mut voice, || pid_file.exists()));
        let pid = std::fs::read_to_string(&pid_file).unwrap().trim().to_string();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(voice.tick(), None, "le lecteur bloqué n'est plus suivi");
        assert!(!Path::new(&format!("/proc/{pid}")).exists(), "et il est arrêté");
    }

    #[test]
    fn en_memoire_le_ronron_finit_sa_respiration_puis_se_tait() {
        let _serial = serial();
        let folder = scratch("memoire");
        let mut voice = Voice::in_memory(folder.join("sons"));
        voice.purr();
        voice.tick();
        assert_eq!(voice.heard(), ["ronron"], "une respiration, pas une boucle");
        voice.hush();
        assert!(voice.tick().is_some(), "la respiration en cours continue");
        std::thread::sleep(breath() + Duration::from_millis(100));
        assert_eq!(voice.tick(), None, "puis plus rien");
        assert_eq!(voice.heard(), ["ronron"]);
    }

    #[test]
    fn en_memoire_les_respirations_s_enchainent_tant_que_dure_la_caresse() {
        let _serial = serial();
        let folder = scratch("memoire-suite");
        let mut voice = Voice::in_memory(folder.join("sons"));
        voice.purr();
        let start = Instant::now();
        while start.elapsed() < breath() + Duration::from_millis(200) {
            voice.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(voice.heard(), ["ronron", "ronron"]);
        voice.set(false, 50);
        std::thread::sleep(breath() + Duration::from_millis(100));
        assert_eq!(voice.tick(), None, "sons coupés : le ronron s'arrête à la fin de sa respiration");
    }

    #[test]
    fn sans_lecteur_le_chat_se_tait() {
        let _serial = serial();
        let folder = scratch("sans");
        let mut voice = Voice::new(folder.join("sons"), None);
        voice.set(true, 50);
        assert!(voice.play("miaou").is_err());
        voice.purr();
        assert_eq!(voice.tick(), None);
    }
}
