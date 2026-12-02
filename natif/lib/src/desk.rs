//! Le bureau du chat : tout ce que le cerveau demande au système. Fichiers, alarmes,
//! surveillance des dossiers, état des processus ; et la corbeille de ce que le
//! cerveau veut montrer (état, bulles, poses), que la fenêtre vient vider.
//!
//! Rien ici ne dessine : ce module se teste seul, sur de vrais dossiers.
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use notify::event::{AccessKind, AccessMode, ModifyKind, RenameMode};
use notify::{Config, EventKind, EventKindMask, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{Value, json};

use crate::brain::Host;
use crate::setup::{self, Wiring};
use crate::startup::Startup;

/// Nom que le cerveau donne au dossier des données livrées : elles sont dans l'exécutable.
const EMBEDDED: &str = "embedded:";
const DATA: &[(&str, &str)] = &[("settings.json", include_str!("../../../data/settings.json"))];
/// Hors de Linux, rien ne dit qu'un fichier est fini d'écrire : on attend ce calme.
const SETTLE_MS: f64 = 40.0;
/// Rythme de la surveillance de repli, quand le système refuse d'en poser une vraie.
const POLL: Duration = Duration::from_secs(2);
/// Vrai là où les variables XDG sont celles du système : Linux et les autres Unix libres.
pub const XDG: bool = cfg!(all(unix, not(target_os = "macos")));
/// Dans le dossier de réglages du chat : le dossier de Claude Code vu à l'installation.
const CLAUDE_MEMO: &str = "claude-dir";
/// Le nom du programme, celui de ses dossiers ; et celui qu'il portait jusqu'au 01/12/2026.
pub const NAME: &str = "pacha";
pub const OLD_NAME: &str = "chat-meme";
/// Le verrou que le chat tient tant qu'il tourne, dans son dossier d'état ; et celui que
/// tenait le programme sous son ancien nom.
pub const LOCK: &str = "pacha.lock";
pub const OLD_LOCK: &str = "chat-meme.lock";

/// Heure du monde, en millisecondes : celle des fichiers et des événements de session.
/// Les alarmes, elles, suivent l'horloge du bureau (`Desk::clock`), qui ne recule jamais.
pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

/// Les dossiers du chat. (L'ancienne extension GNOME et ses scripts d'événement gardent
/// ceux de l'ancien nom, `chat-meme`.)
#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    /// Fichiers volatils : événements en attente, état sauvegardé.
    pub runtime: PathBuf,
    /// Réglages de Jonas.
    pub config: PathBuf,
    /// Témoin de démarrage.
    pub state: PathBuf,
    /// Registre des sessions de Claude Code.
    pub registry: PathBuf,
    /// Vrai si le dossier d'exécution est celui du système, vidé à la fermeture de
    /// session : ce qui y reste a forcément été déposé pendant cette session.
    pub volatile: bool,
}

impl Paths {
    /// Les dossiers du chat sur cette machine. `home` : le dossier personnel. Le dossier
    /// de Claude Code est celui que dit l'environnement ; à défaut, celui retenu à
    /// l'installation (le chat lancé à l'ouverture de session ne voit pas les variables
    /// d'un terminal) ; à défaut, `~/.claude`.
    pub fn from_env(home: &Path, variable: impl Fn(&str) -> Option<String>) -> Paths {
        let declared = variable("CLAUDE_CONFIG_DIR").is_some_and(|value| !value.is_empty());
        let mut paths = Paths::locate(home, &variable, XDG);
        if !declared {
            if let Some(folder) = paths.remembered_claude() {
                paths.registry = folder.join("sessions");
            }
        }
        paths
    }

    /// Les dossiers d'après l'environnement seul, sans rien lire. `xdg` : les variables
    /// XDG font foi (voir `XDG`). Ailleurs elles sont ignorées : un terminal peut les
    /// définir, pas le programme lancé à l'ouverture de session, et le chat doit pourtant
    /// tomber sur les mêmes dossiers que son script d'événement.
    pub fn locate(home: &Path, variable: impl Fn(&str) -> Option<String>, xdg: bool) -> Paths {
        Paths::locate_named(home, variable, xdg, NAME)
    }

    /// Comme `locate`, pour des dossiers au nom de `name` (l'ancien nom, au passage à Pacha).
    pub fn locate_named(home: &Path, variable: impl Fn(&str) -> Option<String>, xdg: bool, name: &str) -> Paths {
        let set = |name: &str| variable(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let system = |name: &str| if xdg { set(name) } else { None };
        let config = system("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")).join(name);
        let state = system("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local").join("state")).join(name);
        let (runtime, volatile) = match system("XDG_RUNTIME_DIR") {
            Some(folder) => (folder.join(name), true),
            // Sans dossier d'exécution (macOS, Windows) : sous le dossier personnel, que le
            // programme et le script d'événement retrouvent de la même façon.
            None => (home.join(".cache").join(name), false),
        };
        let registry = set("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")).join("sessions");
        Paths { runtime, config, state, registry, volatile }
    }

    /// Le dossier de Claude Code (celui de ses réglages et de son registre des sessions).
    pub fn claude(&self) -> PathBuf {
        self.registry.parent().map(Path::to_path_buf).unwrap_or_else(|| self.registry.clone())
    }

    fn remembered_claude(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.config.join(CLAUDE_MEMO)).ok()?;
        let folder = text.trim();
        (!folder.is_empty()).then(|| PathBuf::from(folder))
    }

    /// Retient le dossier de Claude Code vu à l'installation (`None` : l'oublie, le
    /// dossier habituel suffit).
    pub fn remember_claude(&self, folder: Option<&Path>) -> Result<(), String> {
        let memo = self.config.join(CLAUDE_MEMO);
        match folder {
            Some(folder) => {
                std::fs::create_dir_all(&self.config).map_err(|error| failure(&self.config.to_string_lossy(), error))?;
                write_text(&memo.to_string_lossy(), &format!("{}\n", folder.display()))
            }
            None => match std::fs::remove_file(&memo) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failure(&memo.to_string_lossy(), error)),
                _ => Ok(()),
            },
        }
    }

    /// Vrai si un chat tourne : il tient alors le verrou d'instance unique. Le verrou
    /// n'est que regardé (demande partagée, aussitôt rendue) : deux curieux ne se gênent pas.
    pub fn running(&self) -> bool {
        self.held(LOCK)
    }

    /// Vrai si un programme tient le verrou `lock` du dossier d'état.
    pub fn held(&self, lock: &str) -> bool {
        match std::fs::File::open(self.state.join(lock)) {
            Ok(lock) => matches!(lock.try_lock_shared(), Err(std::fs::TryLockError::WouldBlock)),
            Err(_) => false,
        }
    }

    /// Les chemins tels que le chef d'orchestre les attend.
    pub fn to_json(&self) -> Value {
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        json!({
            "runtime": text(self.runtime.clone()),
            "config": text(self.config.clone()),
            "state": text(self.state.clone()),
            "events": text(self.runtime.join("events")),
            "status": text(self.runtime.join("status")),
            "snapshot": text(self.runtime.join("state.json")),
            "health": text(self.runtime.join("health.json")),
            "overflow": text(self.runtime.join("overflow")),
            "marker": text(self.state.join("starting")),
            "stop": text(self.config.join("stop")),
            "prefs": text(self.config.join("prefs.json")),
            "userSettings": text(self.config.join("settings.json")),
            "portraits": text(self.config.join("portraits")),
            "registry": text(self.registry.clone()),
            "data": EMBEDDED,
        })
    }
}

/// Un changement dans un dossier surveillé, tel que le chef d'orchestre l'attend.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub watch: u32,
    pub name: String,
    /// `written`, `changed`, `deleted` ou `gone`.
    pub kind: &'static str,
}

struct Watch {
    folder: PathBuf,
    /// Vrai si rien ne signale la fin d'une écriture (hors de Linux, ou surveillance de
    /// repli) : un fichier touché est alors déclaré écrit après un court calme.
    settles: bool,
    polled: bool,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct Desk {
    origin: Instant,
    alarms: BTreeMap<u32, f64>,
    watches: HashMap<u32, Watch>,
    next_watch: u32,
    /// Une seule surveillance du système pour tous les dossiers, posée au premier besoin ;
    /// et une de repli, par interrogation régulière, si le système refuse la première.
    native: Option<RecommendedWatcher>,
    poller: Option<PollWatcher>,
    sender: Sender<notify::Result<notify::Event>>,
    receiver: Receiver<notify::Result<notify::Event>>,
    settling: HashMap<(u32, String), f64>,
    waker: Waker,
    /// Essais : passer d'office par la surveillance de repli.
    pub force_polling: bool,
    /// Ce que le cerveau veut montrer : (méthode de la vue, données), dans l'ordre.
    pub views: Vec<(String, Value)>,
    /// Les commandes du metteur en scène : poses et mouvements.
    pub cat: Vec<Value>,
    /// Vrai une fois que le cerveau s'est arrêté, de lui-même ou sur demande.
    pub stopped: bool,
    /// Faux : rien n'est écrit sur la sortie d'erreur (essais).
    pub verbose: bool,
}

impl Desk {
    /// `waker` est appelé, depuis un autre fil, quand un dossier surveillé change : la
    /// fenêtre s'en sert pour se réveiller.
    pub fn new(waker: impl Fn() + Send + Sync + 'static) -> Desk {
        let (sender, receiver) = channel();
        Desk {
            origin: Instant::now(),
            alarms: BTreeMap::new(),
            watches: HashMap::new(),
            next_watch: 0,
            native: None,
            poller: None,
            sender,
            receiver,
            settling: HashMap::new(),
            waker: Arc::new(waker),
            force_polling: false,
            views: Vec::new(),
            cat: Vec::new(),
            stopped: false,
            verbose: true,
        }
    }

    /// L'horloge du bureau : millisecondes écoulées depuis sa création. Elle ne recule
    /// jamais, même si l'heure du système est corrigée : les alarmes et les attentes la suivent.
    pub fn clock(&self) -> f64 {
        self.origin.elapsed().as_secs_f64() * 1000.0
    }

    /// Les alarmes dues à l'instant `now` de l'horloge du bureau, de la plus ancienne à
    /// la plus récente ; elles sont retirées.
    pub fn due_alarms(&mut self, now: f64) -> Vec<u32> {
        let mut due: Vec<(u32, f64)> = self.alarms.iter().filter(|(_, at)| **at <= now).map(|(id, at)| (*id, *at)).collect();
        due.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (id, _) in &due {
            self.alarms.remove(id);
        }
        due.into_iter().map(|(id, _)| id).collect()
    }

    /// Instant (horloge du bureau) du prochain réveil nécessaire : une alarme, ou un
    /// fichier qui se stabilise.
    pub fn next_wake(&self) -> Option<f64> {
        self.alarms.values().chain(self.settling.values()).copied().min_by(f64::total_cmp)
    }

    /// Les changements survenus dans les dossiers surveillés depuis le dernier appel
    /// (`now` : l'horloge du bureau).
    pub fn changes(&mut self, now: f64) -> Vec<Change> {
        let mut changes = Vec::new();
        while let Ok(result) = self.receiver.try_recv() {
            let event = match result {
                Ok(event) => event,
                Err(error) => {
                    self.log("warn", &format!("surveillance : {error}"));
                    continue;
                }
            };
            for path in &event.paths {
                // Le dossier surveillé lui-même a disparu : la surveillance est finie.
                let gone: Vec<u32> = self.watches.iter().filter(|(_, watch)| watch.folder == *path).map(|(id, _)| *id).collect();
                for id in gone {
                    if matches!(event.kind, EventKind::Remove(_)) || !path.exists() {
                        self.forget(id);
                        changes.push(Change { watch: id, name: String::new(), kind: "gone" });
                    }
                }
                let Some(name) = path.file_name().map(|name| name.to_string_lossy().into_owned()) else { continue };
                let inside: Vec<(u32, bool)> = self
                    .watches
                    .iter()
                    .filter(|(_, watch)| path.parent() == Some(watch.folder.as_path()))
                    .map(|(id, watch)| (*id, watch.settles))
                    .collect();
                for (id, settles) in inside {
                    match classify(&event.kind) {
                        Seen::Written => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(Change { watch: id, name: name.clone(), kind: "written" });
                        }
                        Seen::Touched => {
                            changes.push(Change { watch: id, name: name.clone(), kind: "changed" });
                            if settles {
                                self.settling.insert((id, name.clone()), now + SETTLE_MS);
                            }
                        }
                        Seen::Deleted => {
                            self.settling.remove(&(id, name.clone()));
                            changes.push(Change { watch: id, name: name.clone(), kind: "deleted" });
                        }
                        Seen::Nothing => {}
                    }
                }
            }
        }
        let settled: Vec<(u32, String)> = self.settling.iter().filter(|(_, at)| **at <= now).map(|(key, _)| key.clone()).collect();
        for key in settled {
            self.settling.remove(&key);
            changes.push(Change { watch: key.0, name: key.1, kind: "written" });
        }
        changes
    }

    fn log(&self, level: &str, text: &str) {
        if self.verbose {
            // Jamais `eprintln!` : il arrête le programme si la sortie d'erreur est fermée
            // (terminal quitté après un lancement en arrière-plan).
            let _ = writeln!(std::io::stderr(), "[pacha] {level} : {text}");
        }
    }

    /// Surveille un dossier. Essaie la surveillance du système, puis, si elle est refusée
    /// (limite du système atteinte), une interrogation régulière. Échoue si rien ne marche :
    /// un chat qui ne voit rien arriver ne doit pas faire semblant.
    fn watch(&mut self, folder: &str) -> Result<u32, String> {
        let path = PathBuf::from(folder);
        let mut reason = String::new();
        let mut polled = self.force_polling;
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
                let first = if reason.is_empty() { String::new() } else { format!("{reason} ; ") };
                return Err(format!("surveillance impossible de {folder} : {first}{error}"));
            }
            if !reason.is_empty() {
                self.log("warn", &format!("surveillance du système refusée pour {folder} ({reason}) : interrogation toutes les {} s", POLL.as_secs()));
            }
        }
        self.next_watch += 1;
        self.watches.insert(self.next_watch, Watch { folder: path, settles: polled || !cfg!(target_os = "linux"), polled });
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
            // Pas d'événement à chaque ouverture de fichier : seuls comptent les
            // créations, écritures, fermetures après écriture et suppressions.
            let config = Config::default().with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE);
            self.native = Some(RecommendedWatcher::new(self.handler(), config).map_err(|error| error.to_string())?);
        }
        let watcher = self.native.as_mut().expect("surveillance créée");
        watcher.watch(path, RecursiveMode::NonRecursive).map_err(|error| error.to_string())
    }

    fn poll_watch(&mut self, path: &Path) -> Result<(), String> {
        if self.poller.is_none() {
            let config = Config::default().with_poll_interval(POLL);
            self.poller = Some(PollWatcher::new(self.handler(), config).map_err(|error| error.to_string())?);
        }
        let watcher = self.poller.as_mut().expect("surveillance créée");
        watcher.watch(path, RecursiveMode::NonRecursive).map_err(|error| error.to_string())
    }

    /// Retire une surveillance (le dossier peut déjà avoir disparu).
    fn forget(&mut self, id: u32) {
        let Some(watch) = self.watches.remove(&id) else { return };
        self.settling.retain(|(owner, _), _| *owner != id);
        // Un même dossier peut être surveillé deux fois : on ne le lâche que la dernière.
        if self.watches.values().any(|other| other.folder == watch.folder && other.polled == watch.polled) {
            return;
        }
        if watch.polled {
            if let Some(watcher) = self.poller.as_mut() {
                let _ = watcher.unwatch(&watch.folder);
            }
        } else if let Some(watcher) = self.native.as_mut() {
            let _ = watcher.unwatch(&watch.folder);
        }
        // Plus rien à surveiller : on rend au système ce qu'on lui a pris.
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

    pub fn alarm_count(&self) -> usize {
        self.alarms.len()
    }
}

enum Seen {
    Written,
    Touched,
    Deleted,
    Nothing,
}

fn classify(kind: &EventKind) -> Seen {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => Seen::Written,
        // Un fichier amené dans le dossier d'un seul geste (écriture à côté, puis renommage) est complet.
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => Seen::Written,
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => Seen::Deleted,
        EventKind::Remove(_) => Seen::Deleted,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any => Seen::Touched,
        _ => Seen::Nothing,
    }
}

fn text(args: &[Value], index: usize) -> Result<&str, String> {
    args.get(index).and_then(Value::as_str).ok_or_else(|| format!("argument {index} : texte attendu"))
}

fn number(args: &[Value], index: usize) -> Result<f64, String> {
    args.get(index).and_then(Value::as_f64).ok_or_else(|| format!("argument {index} : nombre attendu"))
}

fn failure(path: &str, error: std::io::Error) -> String {
    format!("{path} : {error}")
}

/// Lit au plus `max` octets d'un fichier ; `None` s'il n'existe pas.
/// Les `max` derniers octets d'un fichier (le journal d'une session peut peser des dizaines
/// de mégaoctets : seule sa fin compte) ; rien s'il n'existe pas.
fn read_tail(path: &str, max: u64) -> Result<Option<String>, String> {
    use std::io::{Seek, SeekFrom};
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, error)),
    };
    let length = file.metadata().map_err(|error| failure(path, error))?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(max))).map_err(|error| failure(path, error))?;
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, error)),
    }
}

/// La langue du système, comme la lisent les programmes Unix : `LC_ALL`, puis `LC_MESSAGES`,
/// puis `LANG` (« fr_FR.UTF-8 ») ; rien si aucune n'est donnée.
pub fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

fn read_bounded(path: &str, max: u64) -> Result<Option<String>, String> {
    if let Some(name) = path.strip_prefix(EMBEDDED) {
        let name = name.trim_start_matches('/');
        // Les langues : celles de la fenêtre (crate::builtin::LANGUAGES), embarquées une seule fois.
        if let Some(code) = name.strip_prefix("langues/").and_then(|file| file.strip_suffix(".json")) {
            return Ok(crate::builtin::LANGUAGES.iter().find(|(known, _)| *known == code).map(|(_, content)| content.to_string()));
        }
        return Ok(DATA.iter().find(|(known, _)| *known == name).map(|(_, content)| content.to_string()));
    }
    let file = match retrying(cfg!(windows), || std::fs::File::open(path)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failure(path, error)),
    };
    let mut bytes = Vec::new();
    match file.take(max).read_to_end(&mut bytes) {
        Ok(_) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        // Un dossier à la place d'un fichier, par exemple : comme s'il n'y avait rien à lire.
        Err(error) if error.kind() == std::io::ErrorKind::IsADirectory => Ok(None),
        Err(error) => Err(failure(path, error)),
    }
}

/// Refait un geste sur un fichier quand celui-ci se refuse un instant. `patient` : vrai
/// sous Windows, où un fichier qu'un autre programme tient ouvert (un lecteur, un
/// antivirus) ne se laisse ni ouvrir, ni remplacer, ni effacer ; ailleurs, un refus
/// est un refus.
pub fn retrying<T>(patient: bool, mut act: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    // ERROR_SHARING_VIOLATION et ERROR_LOCK_VIOLATION, que Rust ne range pas sous « refusé ».
    let busy = |error: &std::io::Error| error.kind() == std::io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(32 | 33));
    let mut tries = 0u64;
    loop {
        match act() {
            Err(error) if patient && tries < 5 && busy(&error) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(15 * tries));
            }
            other => return other,
        }
    }
}

/// Remplace un fichier d'un seul geste : un lecteur ne voit jamais un fichier à moitié écrit.
pub fn write_text(path: &str, content: &str) -> Result<(), String> {
    let temporary = format!("{path}.{}.tmp", std::process::id());
    let replace = || retrying(cfg!(windows), || std::fs::rename(&temporary, path));
    std::fs::write(&temporary, content).and_then(|()| replace()).map_err(|error| {
        // Disque plein, dossier disparu… : aucun fichier provisoire ne doit rester.
        let _ = std::fs::remove_file(&temporary);
        failure(path, error)
    })
}

fn list(path: &str) -> Result<Value, String> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(json!([])),
        Err(error) => return Err(failure(path, error)),
    };
    let mut listed = Vec::new();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else { continue };
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|elapsed| (elapsed.as_secs_f64() * 1000.0).floor())
            .unwrap_or(0.0);
        listed.push(json!({"name": entry.file_name().to_string_lossy(), "mtime": mtime, "size": metadata.len()}));
    }
    Ok(Value::Array(listed))
}

/// État d'un processus : en marche, suspendu ou disparu. `Null` : on ne sait pas (le
/// registre des sessions, qui perd sa fiche à la fin d'une session, reste alors la source).
fn process_info(pid: u64) -> Value {
    #[cfg(target_os = "linux")]
    return process_info_by_proc(pid);
    #[cfg(all(unix, not(target_os = "linux")))]
    return process_info_by_ps(pid);
    #[cfg(windows)]
    return process_info_by_handle(pid);
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        Value::Null
    }
}

fn gone() -> Value {
    json!({"state": "missing", "startTime": null, "ppid": null})
}

/// macOS et les BSD n'ont pas de /proc : on demande à `ps`. Pas d'heure de départ
/// comparable à celle que Claude Code note dans son registre : `startTime` reste vide.
#[cfg(unix)]
pub fn process_info_by_ps(pid: u64) -> Value {
    let output = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "ppid=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(output) = output else { return Value::Null };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.split_whitespace();
    // Aucune ligne : `ps` ne connaît pas ce numéro.
    let Some(state) = fields.next() else { return gone() };
    let state = match state.chars().next() {
        Some('T' | 't') => "stopped",
        Some('Z' | 'X' | 'x') => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": null, "ppid": fields.next().and_then(|parent| parent.parse::<u64>().ok())})
}

/// Windows : le processus existe si on peut l'ouvrir et qu'il n'a pas rendu de code de sortie.
#[cfg(windows)]
fn process_info_by_handle(pid: u64) -> Value {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let Ok(pid) = u32::try_from(pid) else { return gone() };
    // SAFETY : appels simples de l'API Windows ; la poignée obtenue est rendue avant de sortir.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            // Numéro inconnu : le processus n'est plus là. Tout autre refus (droits) : on ne sait pas.
            return if GetLastError() == ERROR_INVALID_PARAMETER { gone() } else { Value::Null };
        }
        let mut code = 0u32;
        let known = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        if !known {
            return Value::Null;
        }
        if code == STILL_ACTIVE as u32 { json!({"state": "running", "startTime": null, "ppid": null}) } else { gone() }
    }
}

/// Linux : lu dans /proc, avec l'heure de départ que Claude Code note aussi dans son registre.
#[cfg(target_os = "linux")]
fn process_info_by_proc(pid: u64) -> Value {
    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return gone(),
        Err(_) => return Value::Null,
    };
    // Le nom du programme, entre parenthèses, peut contenir des espaces : on lit après.
    let Some(end) = stat.rfind(')') else { return Value::Null };
    let fields: Vec<&str> = stat[end + 1..].split_whitespace().collect();
    if fields.len() < 20 {
        return Value::Null;
    }
    let state = match fields[0] {
        "T" | "t" => "stopped",
        "Z" | "X" | "x" => "missing",
        _ => "running",
    };
    json!({"state": state, "startTime": fields[19], "ppid": fields[1].parse::<u64>().ok()})
}

impl Host for Desk {
    fn call(&mut self, operation: &str, args: &[Value]) -> Result<Value, String> {
        Ok(match operation {
            "now" => json!(now()),
            "locale" => json!(system_locale()),
            // La langue de départ, tant que rien n'est choisi (le banc d'essai met le français).
            "defaultLanguage" => std::env::var("PACHA_LANGUE").ok().filter(|value| !value.is_empty()).map_or(Value::Null, Value::String),
            "log" => {
                self.log(text(args, 0)?, text(args, 1)?);
                Value::Null
            }
            "kind" => {
                let path = text(args, 0)?;
                if path.starts_with(EMBEDDED) {
                    return Ok(json!("folder"));
                }
                match std::fs::metadata(path) {
                    Ok(metadata) if metadata.is_dir() => json!("folder"),
                    Ok(_) => json!("file"),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Value::Null,
                    Err(error) => return Err(failure(path, error)),
                }
            }
            "ensureFolder" => {
                let path = text(args, 0)?;
                std::fs::create_dir_all(path).map_err(|error| failure(path, error))?;
                Value::Null
            }
            "readBounded" => match read_bounded(text(args, 0)?, number(args, 1)?.max(0.0) as u64)? {
                Some(content) => json!(content),
                None => Value::Null,
            },
            "readTail" => match read_tail(text(args, 0)?, number(args, 1)?.max(0.0) as u64)? {
                Some(content) => json!(content),
                None => Value::Null,
            },
            "writeText" => {
                write_text(text(args, 0)?, text(args, 1)?)?;
                Value::Null
            }
            "remove" => {
                let path = text(args, 0)?;
                match retrying(cfg!(windows), || std::fs::remove_file(path)) {
                    Ok(()) => Value::Null,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Value::Null,
                    Err(error) => return Err(failure(path, error)),
                }
            }
            "list" => list(text(args, 0)?)?,
            "arm" => {
                self.alarms.insert(number(args, 0)? as u32, self.clock() + number(args, 1)?.max(0.0));
                Value::Null
            }
            "disarm" => {
                self.alarms.remove(&(number(args, 0)? as u32));
                Value::Null
            }
            "watch" => json!(self.watch(text(args, 0)?)?),
            "unwatch" => {
                self.forget(number(args, 0)? as u32);
                Value::Null
            }
            "processInfo" => process_info(number(args, 0)? as u64),
            "setupStatus" => json!(match setup::wiring(Path::new(text(args, 0)?)) {
                Wiring::Hooked => "hooked",
                Wiring::Unhooked => "unhooked",
                Wiring::Absent => "absent",
            }),
            // « Brancher » : le programme en marche, copié s'il ne vient pas du paquet.
            "hookup" => {
                let current = std::env::current_exe().map_err(|error| error.to_string())?;
                let installed = Startup::from_env().installed_exe();
                match setup::hookup(&current, &installed, Path::new(text(args, 0)?), Path::new(text(args, 1)?)) {
                    Ok(message) => json!({"ok": true, "message": message}),
                    Err(message) => json!({"ok": false, "message": message}),
                }
            }
            "quiet" => json!(false),
            "history" | "historyClear" | "goTo" => Value::Null,
            "view" => {
                self.views.push((text(args, 0)?.to_string(), args.get(1).cloned().unwrap_or(Value::Null)));
                Value::Null
            }
            "cat" => {
                self.cat.extend(args.first().and_then(Value::as_array).cloned().unwrap_or_default());
                Value::Null
            }
            "stopped" => {
                self.stopped = true;
                Value::Null
            }
            other => return Err(format!("opération inconnue : {other}")),
        })
    }
}
